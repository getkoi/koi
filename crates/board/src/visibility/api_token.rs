//! Personal scoped API tokens use Basic auth against the fixed Jira MCP endpoint.
use super::{
    credentials::Credentials,
    mcp::{required, Mcp, ToolClient},
};
use anyhow::{bail, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::{header::HeaderValue, Url};
use serde_json::{json, Value};

pub fn site(value: &Value) -> Result<Value> {
    let url = Url::parse(required(value, "site_url")?).context("invalid Jira site URL")?;
    if url.scheme() != "https"
        || !url
            .host_str()
            .is_some_and(|host| host.ends_with(".atlassian.net"))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        bail!("use the Jira site root, such as https://example.atlassian.net");
    }
    let cloud = required(value, "cloud_id")?;
    let parts: Vec<_> = cloud.split('-').collect();
    if parts.len() != 5
        || parts
            .iter()
            .zip([8, 4, 4, 4, 12])
            .any(|(part, len)| part.len() != len || !part.bytes().all(|c| c.is_ascii_hexdigit()))
    {
        bail!("Jira cloud ID must be a UUID");
    }
    Ok(json!({"id":cloud,"url":url.as_str().trim_end_matches('/')}))
}

pub fn authorization(value: &Value) -> Result<HeaderValue> {
    let email = required(value, "email")?;
    let token = required(value, "api_token")?;
    if !email.contains('@') || email.contains(':') || email.chars().any(char::is_whitespace) {
        bail!("enter the email address of the API token owner");
    }
    if token.is_empty() || token.chars().any(char::is_whitespace) {
        bail!("API token must be nonempty and contain no whitespace");
    }
    let mut header = HeaderValue::from_str(&format!(
        "Basic {}",
        STANDARD.encode(format!("{email}:{token}"))
    ))?;
    header.set_sensitive(true);
    Ok(header)
}

pub async fn login(
    store: &Credentials,
    site_url: String,
    cloud_id: String,
    email: String,
) -> Result<()> {
    let mut value =
        json!({"auth_method":"api_token", "site_url":site_url,"cloud_id":cloud_id,"email":email});
    let selected = site(&value)?;
    println!("Choose Create API token with scopes for MCP v2, selecting:");
    println!(
        "  read:jira:agent-interface, write:jira:agent-interface, search:jira:agent-interface"
    );
    println!("Your organization must allow API-token authentication for the Rovo MCP server.");
    value["api_token"] = rpassword::prompt_password("API token (hidden): ")?.into();
    authorization(&value)?;
    let mut mcp = Mcp::with_credentials(store.clone(), value.clone())?;
    // Validate without replacing any working credential or creating Jira issues.
    mcp.initialize().await.context("API-token connection failed; check the token, scopes and organization authentication setting")?;
    verify_access(&mut mcp, required(&selected, "id")?).await?;
    store.put(&value).await?;
    println!("Jira API-token sign-in verified and saved in the OS credential store.");
    Ok(())
}

async fn verify_access(client: &mut impl ToolClient, cloud_id: &str) -> Result<()> {
    // Authentication must also work with catalogs that defer board-discovery tools.
    client.call("searchJiraIssuesUsingJql", json!({"cloudId":cloud_id,"jql":"created >= -1d ORDER BY created DESC","maxResults":1,"fields":["summary"]})).await
        .context("API token cannot search Jira for this cloud ID; existing credentials were preserved")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct PrimaryCatalog;
    #[async_trait::async_trait]
    impl ToolClient for PrimaryCatalog {
        async fn call(&mut self, name: &str, args: Value) -> Result<Value> {
            assert_eq!(name, "searchJiraIssuesUsingJql");
            assert_eq!(args["cloudId"], "selected-cloud");
            assert_eq!(args["maxResults"], 1);
            assert!(args["jql"].as_str().unwrap().contains("created >="));
            Ok(json!({"issues":[]}))
        }
    }

    #[tokio::test]
    async fn login_verifies_empty_sites_without_deferred_board_tools() {
        verify_access(&mut PrimaryCatalog, "selected-cloud")
            .await
            .unwrap();
    }

    #[test]
    fn basic_auth_encodes_the_email_and_token_and_redacts_debug() {
        let header =
            authorization(&json!({"email":"test@example.com","api_token":"test-token"})).unwrap();
        assert_eq!(
            header.to_str().unwrap(),
            format!("Basic {}", STANDARD.encode("test@example.com:test-token"))
        );
        assert!(header.is_sensitive());
        assert!(!format!("{header:?}").contains("dGVzd"));
    }

    #[test]
    fn rejects_invalid_credentials_without_echoing_secrets() {
        for (email, token) in [
            ("bad:owner@example.com", "private-token"),
            ("owner@example.com", "private token"),
            ("owner@example.com", ""),
        ] {
            let error = authorization(&json!({"email":email,"api_token":token}))
                .unwrap_err()
                .to_string();
            assert!(!error.contains("private"));
        }
    }

    #[test]
    fn explicit_site_has_a_valid_cloud_id_and_cannot_hide_another_host() {
        let cloud = "e0b2f2e7-2422-47a6-a828-0d5f1ba4121a";
        let valid = json!({"site_url":"https://example.atlassian.net/", "cloud_id":cloud});
        assert_eq!(
            site(&valid).unwrap(),
            json!({"id":cloud,"url":"https://example.atlassian.net"})
        );
        for url in [
            "http://example.atlassian.net",
            "https://example.atlassian.net.evil.com",
            "https://user@example.atlassian.net",
            "https://example.atlassian.net/path",
        ] {
            assert!(site(&json!({"site_url":url,"cloud_id":cloud})).is_err());
        }
        assert!(
            site(&json!({"site_url":"https://example.atlassian.net", "cloud_id":"KAN"})).is_err()
        );
    }
}
