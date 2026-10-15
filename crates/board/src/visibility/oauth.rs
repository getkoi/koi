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
#[derive(Debug, PartialEq)]
enum AuthorizationResponse {
    Code(String),
    Rejected,
}

fn callback(
    url: &Url,
    state: &str,
    issuer: &str,
    require_issuer: bool,
) -> Result<AuthorizationResponse> {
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
        return Ok(AuthorizationResponse::Rejected);
    }
    values
        .get("code")
        .cloned()
        .map(AuthorizationResponse::Code)
        .context("callback has no authorization code")
}

fn scopes(resource: &Value, config: &Value) -> Vec<&'static str> {
    let supported = resource["scopes_supported"]
        .as_array()
        .or_else(|| config["scopes_supported"].as_array());
    let mut scopes: Vec<_> = [
        "read:jira:agent-interface",
        "write:jira:agent-interface",
        "search:jira:agent-interface",
    ]
    .into_iter()
    .filter(|scope| supported.is_none_or(|values| values.iter().any(|v| v == scope)))
    .collect();
    // Atlassian advertises offline_access on the protected resource, while its
    // authorization-server metadata omits scopes_supported entirely.
    if [resource, config].iter().any(|metadata| {
        metadata["scopes_supported"]
            .as_array()
            .is_some_and(|values| values.iter().any(|v| v == "offline_access"))
    }) {
        scopes.push("offline_access");
    }
    scopes
}

fn registration_metadata(resource: &Value, config: &Value, redirect: &str) -> Value {
    let mut metadata = json!({
        "client_name": "Koi board visibility",
        "application_type": "native",
        "redirect_uris": [redirect],
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
    });
    // Register the same permissions that will be presented for consent. Leaving
    // scope absent delegates registration defaults to the authorization server.
    let requested = scopes(resource, config);
    if !requested.is_empty() {
        metadata["scope"] = requested.join(" ").into();
    }
    metadata
}

fn authorization_url(
    config: &Value,
    resource: &Value,
    client_id: &str,
    redirect: &str,
    state: &str,
    challenge: &str,
) -> Result<Url> {
    let mut url = secure_url(required(config, "authorization_endpoint")?)?;
    let scopes = scopes(resource, config);
    {
        let mut query = url.query_pairs_mut();
        query.extend_pairs([
            ("response_type", "code"),
            ("client_id", client_id),
            ("redirect_uri", redirect),
            ("state", state),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
            (
                "resource",
                resource["resource"].as_str().unwrap_or(ENDPOINT),
            ),
        ]);
        if !scopes.is_empty() {
            query.append_pair("scope", &scopes.join(" "));
        }
        if scopes.contains(&"offline_access") {
            query.append_pair("prompt", "consent");
        }
    }
    Ok(url)
}

async fn receive_code(
    listener: &TcpListener,
    state: &str,
    issuer: &str,
    require_issuer: bool,
) -> Result<String> {
    loop {
        let (mut socket, _) = listener.accept().await?;
        let mut request = vec![0u8; 16384];
        let count =
            match tokio::time::timeout(Duration::from_secs(3), socket.read(&mut request)).await {
                Ok(Ok(n)) => n,
                _ => continue,
            };
        let target = std::str::from_utf8(&request[..count])
            .ok()
            .and_then(|s| s.lines().next())
            .and_then(|s| s.split_whitespace().nth(1));
        let result = target
            .and_then(|p| Url::parse(&format!("http://127.0.0.1{p}")).ok())
            .context("invalid callback")
            .and_then(|url| callback(&url, state, issuer, require_issuer));
        let response = match &result {
            Ok(AuthorizationResponse::Code(_)) => "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nSign-in received. Return to your terminal.",
            Ok(AuthorizationResponse::Rejected) => "HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\nSign-in rejected. Return to your terminal and start a fresh login.",
            Err(_) => "HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\nInvalid sign-in callback.",
        };
        let _ = tokio::time::timeout(
            Duration::from_secs(3),
            socket.write_all(response.as_bytes()),
        )
        .await;
        match result {
            Ok(AuthorizationResponse::Code(code)) => return Ok(code),
            Ok(AuthorizationResponse::Rejected) => {
                bail!("Atlassian rejected sign-in; start a fresh visibility login")
            }
            Err(_) => continue,
        }
    }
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
        let (value, _) = http
            .post(
                registration,
                &registration_metadata(&resource, &config, &redirect),
                HeaderMap::new(),
            )
            .await?;
        required(&value, "client_id")?.to_owned()
    };
    let verifier = random_token();
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let state = random_token();
    let protected_resource = resource["resource"].as_str().unwrap_or(ENDPOINT);
    let url = authorization_url(
        &config, &resource, &client_id, &redirect, &state, &challenge,
    )?;
    println!("Open this sign-in link if the browser does not open:\n{url}");
    open_browser(url.as_str());
    let code = tokio::time::timeout(
        Duration::from_secs(180),
        receive_code(
            &listener,
            &state,
            &issuer,
            config["authorization_response_iss_parameter_supported"] == true,
        ),
    )
    .await
    .context("No OAuth callback received within 180 seconds. If Atlassian showed invalid_request after Accept, record its request ID and start a fresh visibility login; no credential was saved")??;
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

    fn resource_metadata() -> Value {
        json!({
            "resource": ENDPOINT,
            "scopes_supported": [
                "read:me", "offline_access", "read:jira:agent-interface",
                "write:jira:agent-interface", "search:jira:agent-interface",
                "delete:jira:agent-interface", "write:confluence:agent-interface"
            ]
        })
    }

    #[test]
    fn resource_scopes_request_refresh_access_without_unrelated_permissions() {
        assert_eq!(
            scopes(&resource_metadata(), &json!({})),
            vec![
                "read:jira:agent-interface",
                "write:jira:agent-interface",
                "search:jira:agent-interface",
                "offline_access",
            ]
        );
    }

    #[test]
    fn missing_resource_scopes_fall_back_to_authorization_server_metadata() {
        assert_eq!(
            scopes(
                &json!({}),
                &json!({"scopes_supported": ["read:jira:agent-interface"]})
            ),
            vec!["read:jira:agent-interface"]
        );
    }

    #[test]
    fn loopback_client_registers_as_public_native_application() {
        let redirect = "http://127.0.0.1:43871/callback";
        let metadata = registration_metadata(&resource_metadata(), &json!({}), redirect);
        assert_eq!(metadata["application_type"], "native");
        assert_eq!(metadata["token_endpoint_auth_method"], "none");
        assert_eq!(metadata["redirect_uris"], json!([redirect]));
    }

    #[test]
    fn registered_scopes_match_consent_even_when_registration_response_omits_scope() {
        let resource = resource_metadata();
        let config = json!({"authorization_endpoint": "https://auth.atlassian.com/authorize"});
        let redirect = "http://127.0.0.1:43871/callback";
        let metadata = registration_metadata(&resource, &config, redirect);
        // Atlassian's DCR response returns the client identity without scope.
        let registration_response = json!({"client_id": "registered-client"});
        let url = authorization_url(
            &config,
            &resource,
            required(&registration_response, "client_id").unwrap(),
            redirect,
            "test-state",
            "test-challenge",
        )
        .unwrap();
        let consent: BTreeMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(
            metadata["scope"].as_str(),
            consent.get("scope").map(String::as_str)
        );
    }

    #[test]
    fn authorization_request_preserves_pkce_callback_and_resource_with_refresh_consent() {
        let url = authorization_url(
            &json!({"authorization_endpoint": "https://auth.atlassian.com/authorize"}),
            &resource_metadata(),
            "test-client",
            "http://127.0.0.1:60492/callback",
            "test-state",
            "test-challenge",
        )
        .unwrap();
        assert_eq!(
            url.query_pairs().into_owned().collect::<BTreeMap<_, _>>(),
            BTreeMap::from([
                ("response_type".into(), "code".into()),
                ("client_id".into(), "test-client".into()),
                ("redirect_uri".into(), "http://127.0.0.1:60492/callback".into()),
                ("state".into(), "test-state".into()),
                ("code_challenge".into(), "test-challenge".into()),
                ("code_challenge_method".into(), "S256".into()),
                ("resource".into(), ENDPOINT.into()),
                ("scope".into(), "read:jira:agent-interface write:jira:agent-interface search:jira:agent-interface offline_access".into()),
                ("prompt".into(), "consent".into()),
            ])
        );
    }

    #[tokio::test]
    async fn trusted_denial_ends_wait_but_wrong_state_does_not() {
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
            .await
            .unwrap();
        let address = listener.local_addr().unwrap();
        let client = async {
            for state in ["wrong", "expected"] {
                let mut socket = tokio::net::TcpStream::connect(address).await.unwrap();
                socket.write_all(format!("GET /callback?state={state}&error=access_denied HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes()).await.unwrap();
                let mut response = Vec::new();
                socket.read_to_end(&mut response).await.unwrap();
            }
        };
        let result = tokio::time::timeout(Duration::from_secs(5), async {
            let (result, ()) = tokio::join!(
                receive_code(&listener, "expected", "https://auth.example", false),
                client
            );
            result
        })
        .await
        .unwrap();
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Atlassian rejected sign-in"));
    }

    #[test]
    fn callback_requires_matching_state_and_advertised_issuer() {
        let url = Url::parse(
            "http://127.0.0.1:1234/callback?state=expected&code=abc&iss=https%3A%2F%2Fauth.example",
        )
        .unwrap();
        assert_eq!(
            callback(&url, "expected", "https://auth.example", true).unwrap(),
            AuthorizationResponse::Code("abc".into())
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
