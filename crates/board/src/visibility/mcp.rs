//! Streamable HTTP MCP with bounded requests and incremental SSE decoding.
use super::{credentials::Credentials, RemoteError, ENDPOINT, PROTOCOL};
use anyhow::{bail, Context, Result};
use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::{header::HeaderMap, Client, Url};
use serde_json::{json, Value};
use std::{collections::BTreeMap, time::Duration};

const LIMIT: usize = 8 * 1024 * 1024;
#[derive(Clone)]
pub struct Transport {
    client: Client,
}
impl Transport {
    pub fn new() -> Result<Self> {
        Ok(Self {
            client: Client::builder()
                .https_only(true)
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(20))
                .build()?,
        })
    }
    pub async fn get(&self, url: &str) -> Result<Value> {
        Ok(self.send(self.client.get(url), None, false).await?.0)
    }
    pub async fn form(&self, url: &str, fields: &BTreeMap<&str, String>) -> Result<Value> {
        Ok(self
            .send(self.client.post(url).form(fields), None, true)
            .await?
            .0)
    }
    pub async fn post(
        &self,
        url: &str,
        value: &Value,
        headers: HeaderMap,
    ) -> Result<(Value, HeaderMap)> {
        self.send(
            self.client.post(url).headers(headers).json(value),
            value.get("id"),
            true,
        )
        .await
    }
    async fn send(
        &self,
        request: reqwest::RequestBuilder,
        id: Option<&Value>,
        write: bool,
    ) -> Result<(Value, HeaderMap)> {
        let response = request
            .send()
            .await
            .map_err(|_| RemoteError::new("MCP transport unavailable", write))?;
        let status = response.status();
        let headers = response.headers().clone();
        if !status.is_success() {
            let mut err = RemoteError::new(
                format!("MCP HTTP {}", status.as_u16()),
                status.as_u16() == 408 || status.is_server_error(),
            );
            err.resource_metadata = headers
                .get("www-authenticate")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.split_once("resource_metadata=\""))
                .and_then(|(_, s)| s.split_once('"'))
                .map(|(s, _)| s.into());
            return Err(err.into());
        }
        let stream = headers
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|s| s.starts_with("text/event-stream"));
        let mut chunks = response.bytes_stream();
        let mut bytes = Vec::new();
        let mut decoder = Sse::default();
        let mut total = 0;
        while let Some(chunk) = chunks.next().await {
            let chunk = chunk.map_err(|_| RemoteError::new("MCP response interrupted", write))?;
            total += chunk.len();
            if total > LIMIT {
                return Err(RemoteError::new("MCP response exceeds size limit", write).into());
            }
            if stream {
                if let Some(message) = decoder.feed(&chunk, id)? {
                    return Ok((message, headers));
                }
            } else {
                bytes.extend_from_slice(&chunk);
            }
        }
        if stream {
            return Err(RemoteError::new("MCP stream ended without response", write).into());
        }
        let value = if bytes.is_empty() {
            json!({})
        } else {
            serde_json::from_slice(&bytes)
                .map_err(|_| RemoteError::new("MCP returned invalid JSON", write))?
        };
        Ok((value, headers))
    }
}
#[derive(Default)]
struct Sse {
    pending: Vec<u8>,
    data: Vec<String>,
}
impl Sse {
    fn feed(&mut self, chunk: &[u8], id: Option<&Value>) -> Result<Option<Value>> {
        self.pending.extend_from_slice(chunk);
        while let Some(end) = self.pending.iter().position(|b| *b == b'\n') {
            let raw: Vec<_> = self.pending.drain(..=end).collect();
            let line = std::str::from_utf8(&raw)
                .map_err(|_| RemoteError::new("invalid SSE encoding", true))?
                .trim_end_matches(['\r', '\n']);
            if line.is_empty() && !self.data.is_empty() {
                let message: Value = serde_json::from_str(&self.data.join("\n"))
                    .map_err(|_| RemoteError::new("invalid SSE JSON", true))?;
                self.data.clear();
                if id.is_some() && message.get("id") == id {
                    return Ok(Some(message));
                }
            } else if let Some(data) = line.strip_prefix("data:") {
                self.data
                    .push(data.strip_prefix(' ').unwrap_or(data).into());
            }
        }
        Ok(None)
    }
}
#[async_trait]
pub trait ToolClient: Send {
    async fn call(&mut self, name: &str, args: Value) -> Result<Value>;
}
pub struct Mcp {
    pub tools: BTreeMap<String, Value>,
    store: Credentials,
    transport: Transport,
    sequence: u64,
    session: Option<String>,
}
impl Mcp {
    pub fn new(store: Credentials) -> Result<Self> {
        Ok(Self {
            tools: BTreeMap::new(),
            store,
            transport: Transport::new()?,
            sequence: 0,
            session: None,
        })
    }
    async fn token(&self) -> Result<String> {
        let mut value = self.store.get().await?;
        if value["expires_at"].as_f64().unwrap_or(0.0) < (super::now() + 30) as f64 {
            let refresh = value["refresh_token"]
                .as_str()
                .context("Jira sign-in expired; interactive login required")?;
            let fields = BTreeMap::from([
                ("grant_type", "refresh_token".into()),
                ("refresh_token", refresh.into()),
                ("client_id", required(&value, "client_id")?.into()),
                (
                    "resource",
                    value["resource"].as_str().unwrap_or(ENDPOINT).into(),
                ),
            ]);
            let refreshed = self
                .transport
                .form(required(&value, "token_endpoint")?, &fields)
                .await?;
            let expiry = super::now() + refreshed["expires_in"].as_u64().unwrap_or(300);
            value
                .as_object_mut()
                .context("invalid stored credentials")?
                .extend(
                    refreshed
                        .as_object()
                        .context("invalid refresh response")?
                        .clone(),
                );
            value["expires_at"] = expiry.into();
            self.store.put(&value).await?;
        }
        Ok(required(&value, "access_token")?.into())
    }
    pub async fn request(
        &mut self,
        method: &str,
        params: Value,
        notification: bool,
    ) -> Result<Value> {
        self.sequence += 1;
        let mut payload = json!({"jsonrpc":"2.0","method":method,"params":params});
        if !notification {
            payload["id"] = self.sequence.into();
        }
        let mut headers = HeaderMap::new();
        headers.insert(
            "authorization",
            format!("Bearer {}", self.token().await?).parse()?,
        );
        headers.insert("accept", "application/json, text/event-stream".parse()?);
        headers.insert("mcp-protocol-version", PROTOCOL.parse()?);
        if let Some(id) = &self.session {
            headers.insert("mcp-session-id", id.parse()?);
        }
        let (response, incoming) = self
            .transport
            .post(&format!("{ENDPOINT}?tools=all"), &payload, headers)
            .await?;
        if let Some(id) = incoming.get("mcp-session-id") {
            self.session = Some(id.to_str()?.into());
        }
        if let Some(error) = response.get("error") {
            let ambiguous =
                method == "tools/call" && !matches!(error["code"].as_i64(), Some(-32602..=-32600));
            return Err(RemoteError::new(
                format!(
                    "MCP RPC rejected: {}",
                    error["message"].as_str().unwrap_or("unknown error")
                ),
                ambiguous,
            )
            .into());
        }
        if !notification && response.get("id") != payload.get("id") {
            return Err(
                RemoteError::new("MCP response ID mismatch", method == "tools/call").into(),
            );
        }
        Ok(response.get("result").cloned().unwrap_or_else(|| json!({})))
    }
    pub async fn initialize(&mut self) -> Result<()> {
        let result=self.request("initialize",json!({"protocolVersion":PROTOCOL,"capabilities":{},"clientInfo":{"name":"junji-board","version":env!("CARGO_PKG_VERSION")}}),false).await?;
        if result["protocolVersion"] != PROTOCOL {
            bail!("unsupported MCP protocol version");
        }
        self.request("notifications/initialized", json!({}), true)
            .await?;
        let mut cursor = None;
        loop {
            let args = cursor
                .as_ref()
                .map_or_else(|| json!({}), |c| json!({"cursor":c}));
            let page = self.request("tools/list", args, false).await?;
            for tool in page["tools"].as_array().context("invalid tool catalog")? {
                self.tools
                    .insert(required(tool, "name")?.into(), tool.clone());
            }
            let next = page["nextCursor"].as_str().map(str::to_owned);
            if next.is_none() {
                break;
            }
            if next == cursor {
                bail!("MCP tool pagination did not advance");
            }
            cursor = next;
        }
        Ok(())
    }
}
#[async_trait]
impl ToolClient for Mcp {
    async fn call(&mut self, name: &str, args: Value) -> Result<Value> {
        let schema = self
            .tools
            .get(name)
            .with_context(|| format!("required Jira tool unavailable: {name}"))?;
        if let Some(required) = schema["inputSchema"]["required"].as_array() {
            for field in required {
                let field = field.as_str().context("invalid MCP schema")?;
                if args.get(field).is_none() {
                    bail!("{name} requires reviewed argument: {field}");
                }
            }
        }
        let response = self
            .request("tools/call", json!({"name":name,"arguments":args}), false)
            .await?;
        if response["isError"] == true {
            return Err(RemoteError::new(
                format!("Jira tool rejected {name}; inspect permissions/workflow"),
                true,
            )
            .into());
        }
        if let Some(value) = response.get("structuredContent").filter(|v| !v.is_null()) {
            return Ok(value.clone());
        }
        if let Some(content) = response["content"].as_array() {
            for block in content {
                if let Some(text) = block["text"].as_str() {
                    if let Ok(value) = serde_json::from_str(text) {
                        return Ok(value);
                    }
                }
            }
        }
        Err(RemoteError::new(format!("Jira returned unstructured data for {name}"), true).into())
    }
}
pub fn required<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    value[key]
        .as_str()
        .with_context(|| format!("missing {key}"))
}
pub fn objects(value: &Value) -> Vec<&Value> {
    let mut result = Vec::new();
    fn visit<'a>(v: &'a Value, result: &mut Vec<&'a Value>) {
        match v {
            Value::Object(map) => {
                result.push(v);
                for child in map.values() {
                    visit(child, result);
                }
            }
            Value::Array(list) => {
                for child in list {
                    visit(child, result);
                }
            }
            _ => {}
        }
    }
    visit(value, &mut result);
    result
}
pub fn secure_url(url: &str) -> Result<Url> {
    let url = Url::parse(url)?;
    if url.scheme() != "https" {
        bail!("remote endpoints must use HTTPS");
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sse_returns_matching_response_before_stream_close() {
        let mut parser = Sse::default();
        assert!(parser
            .feed(
                b"event: message\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"ping\"}\n\n",
                Some(&json!(7))
            )
            .unwrap()
            .is_none());
        assert!(parser
            .feed(b"data: {\"id\":7,\"res", Some(&json!(7)))
            .unwrap()
            .is_none());
        assert_eq!(
            parser
                .feed(b"ult\":{\"ok\":true}}\n\n", Some(&json!(7)))
                .unwrap(),
            Some(json!({"id":7,"result":{"ok":true}}))
        );
    }
}
