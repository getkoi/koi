//! OAuth discovery, loopback callback and PKCE. Sign-in is always explicit.
use super::{
    credentials::Credentials,
    mcp::{required, secure_url, Transport},
    RemoteError, ENDPOINT, PROTOCOL,
};
use anyhow::{bail, Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::RngCore;
use reqwest::{header::HeaderMap, Url};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

fn random_token() -> String {
    let mut bytes = [0u8; 48];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}
fn open_browser(url: &str) {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(program)
        .arg(url)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}
fn callback(url: &Url, state: &str, issuer: &str, require_issuer: bool) -> Result<String> {
    if url.path() != "/callback" {
        bail!("invalid callback path");
    }
    let values: BTreeMap<_, _> = url.query_pairs().into_owned().collect();
    if values.get("state").map(String::as_str) != Some(state) {
        bail!("OAuth state mismatch");
    }
    let returned = values.get("iss").map(|s| s.trim_end_matches('/'));
    if (require_issuer && returned.is_none()) || returned.is_some_and(|s| s != issuer) {
        bail!("OAuth issuer mismatch");
    }
    if values.contains_key("error") {
        bail!("sign-in rejected");
    }
    values
        .get("code")
        .cloned()
        .context("callback has no authorization code")
}
pub async fn login(store: &Credentials, client_id: Option<&str>, port: u16) -> Result<()> {
    let http = Transport::new()?;
    let mut headers = HeaderMap::new();
    headers.insert("accept", "application/json, text/event-stream".parse()?);
    let probe=http.post(ENDPOINT,&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":PROTOCOL,"capabilities":{},"clientInfo":{"name":"junji-board","version":"1"}}}),headers).await;
    let metadata_url = probe
        .as_ref()
        .err()
        .and_then(|e| e.downcast_ref::<RemoteError>())
        .and_then(|e| e.resource_metadata.as_deref())
        .unwrap_or("https://mcp.atlassian.com/.well-known/oauth-protected-resource/v2/mcp");
    let resource = http.get(metadata_url).await?;
    let issuer = resource["authorization_servers"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        .context("MCP did not advertise an authorization server")?
        .trim_end_matches('/')
        .to_owned();
    let mut issuer_url = secure_url(&issuer)?;
    issuer_url.set_path(&format!(
        "/.well-known/oauth-authorization-server{}",
        issuer_url.path().trim_end_matches('/')
    ));
    let config = http.get(issuer_url.as_str()).await?;
    if required(&config, "issuer")?.trim_end_matches('/') != issuer {
        bail!("OAuth issuer mismatch");
    }
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await?;
    let redirect = format!(
        "http://127.0.0.1:{}/callback",
        listener.local_addr()?.port()
    );
    let client_id = if let Some(id) = client_id {
        id.to_owned()
    } else {
        let registration = required(&config, "registration_endpoint")
            .context("OAuth server requires a registered client: supply --client-id")?;
        let (value,_)=http.post(registration,&json!({"client_name":"Koi board visibility","redirect_uris":[redirect],"grant_types":["authorization_code","refresh_token"],"response_types":["code"],"token_endpoint_auth_method":"none"}),HeaderMap::new()).await?;
        required(&value, "client_id")?.to_owned()
    };
    let verifier = random_token();
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let state = random_token();
    let protected_resource = resource["resource"].as_str().unwrap_or(ENDPOINT);
    let mut url = secure_url(required(&config, "authorization_endpoint")?)?;
    let supported = resource["scopes_supported"].as_array();
    let mut scopes = vec![];
    for scope in [
        "read:jira:agent-interface",
        "write:jira:agent-interface",
        "search:jira:agent-interface",
    ] {
        if supported.is_some_and(|values| values.iter().any(|v| v == scope)) {
            scopes.push(scope);
        }
    }
    if config["scopes_supported"]
        .as_array()
        .is_some_and(|a| a.iter().any(|v| v == "offline_access"))
    {
        scopes.push("offline_access");
    }
    {
        let mut query = url.query_pairs_mut();
        query.extend_pairs([
            ("response_type", "code"),
            ("client_id", &client_id),
            ("redirect_uri", &redirect),
            ("state", &state),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("resource", protected_resource),
        ]);
        if !scopes.is_empty() {
            query.append_pair("scope", &scopes.join(" "));
        }
    }
    println!("Open this sign-in link if the browser does not open:\n{url}");
    open_browser(url.as_str());
    let code=tokio::time::timeout(Duration::from_secs(180),async {
        loop {
            let (mut socket,_)=listener.accept().await?;
            let mut request=vec![0u8;16384];
            let count=match tokio::time::timeout(Duration::from_secs(3),socket.read(&mut request)).await {Ok(Ok(n))=>n,_=>continue};
            let target=std::str::from_utf8(&request[..count]).ok().and_then(|s|s.lines().next()).and_then(|s|s.split_whitespace().nth(1));
            let result=target.and_then(|p|Url::parse(&format!("http://127.0.0.1{p}")).ok()).context("invalid callback").and_then(|url|callback(&url,&state,&issuer,config["authorization_response_iss_parameter_supported"]==true));
            let response=if result.is_ok(){"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nSign-in received. Return to your terminal."}else{"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\nInvalid sign-in callback."};
            let _=socket.write_all(response.as_bytes()).await;
            if let Ok(code)=result {return Ok::<_,anyhow::Error>(code);}
        }
    }).await.context("sign-in cancelled or timed out")??;
    let endpoint = required(&config, "token_endpoint")?;
    let fields = BTreeMap::from([
        ("grant_type", "authorization_code".into()),
        ("code", code),
        ("redirect_uri", redirect),
        ("client_id", client_id.clone()),
        ("code_verifier", verifier),
        ("resource", protected_resource.into()),
    ]);
    let mut token = http.form(endpoint, &fields).await?;
    required(&token, "access_token")?;
    let expiry = super::now() + token["expires_in"].as_u64().unwrap_or(300);
    let object = token.as_object_mut().context("invalid token response")?;
    object.extend(json!({"client_id":client_id,"token_endpoint":endpoint,"issuer":issuer,"resource":protected_resource,"expires_at":expiry}).as_object().context("token metadata")?.clone());
    store.put(&token).await?;
    println!("Jira sign-in saved in the OS credential store.");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn callback_requires_matching_state_and_advertised_issuer() {
        let url = Url::parse(
            "http://127.0.0.1:1234/callback?state=expected&code=abc&iss=https%3A%2F%2Fauth.example",
        )
        .unwrap();
        assert_eq!(
            callback(&url, "expected", "https://auth.example", true).unwrap(),
            "abc"
        );
        assert!(callback(&url, "other", "https://auth.example", true).is_err());
        assert!(callback(&url, "expected", "https://wrong.example", true).is_err());
        assert!(callback(
            &Url::parse("http://127.0.0.1/callback?state=expected&code=abc").unwrap(),
            "expected",
            "https://auth.example",
            true
        )
        .is_err());
    }
}
