//! Local Composio Platform client. The project key stays in Octelis and is
//! never serialized into a runtime request or returned to presentation.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::Arc;
use std::time::Duration;
use zeroize::Zeroizing;

const API_BASE_URL: &str = "https://backend.composio.dev/api/v3.1";
const PAGE_SIZE: u16 = 100;
const TOOLKIT_PAGE_SIZE: u16 = 1000;

#[derive(Clone)]
pub struct ComposioApi {
    client: reqwest::Client,
    api_key: Arc<Zeroizing<String>>,
    user_id: Arc<str>,
    base_url: Arc<str>,
}

impl fmt::Debug for ComposioApi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComposioApi")
            .field("api_key", &"[REDACTED]")
            .field("user_id", &self.user_id)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ComposioToolkit {
    pub slug: String,
    pub name: String,
    pub publisher: String,
    pub description: String,
    pub logo: Option<String>,
    pub no_auth: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ComposioAccount {
    pub id: String,
    pub toolkit_slug: String,
    pub status: String,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ComposioTool {
    pub slug: String,
    pub description: String,
    pub input_schema: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ComposioConnectionLink {
    pub url: String,
    pub connected_account_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
struct Page<T> {
    #[serde(default)]
    items: Vec<T>,
    #[serde(default)]
    next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ToolkitRaw {
    slug: String,
    name: String,
    #[serde(default)]
    app: Option<String>,
    #[serde(default)]
    no_auth: bool,
    #[serde(default)]
    meta: Option<ToolkitMetadata>,
}

#[derive(Debug, Deserialize)]
struct ToolkitMetadata {
    #[serde(default)]
    description: String,
    #[serde(default)]
    logo: Option<String>,
}

impl ToolkitRaw {
    fn into_public(self) -> ComposioToolkit {
        ComposioToolkit {
            slug: self.slug,
            publisher: self.app.unwrap_or_else(|| self.name.clone()),
            name: self.name,
            description: self
                .meta
                .as_ref()
                .map_or_else(String::new, |meta| meta.description.clone()),
            logo: self.meta.and_then(|meta| meta.logo),
            no_auth: self.no_auth,
        }
    }
}

#[derive(Debug, Deserialize)]
struct ConnectedAccountRaw {
    id: String,
    status: String,
    toolkit: AccountToolkit,
    #[serde(default)]
    alias: Option<String>,
    #[serde(default)]
    word_id: Option<String>,
    #[serde(default)]
    state: Option<AccountState>,
}

#[derive(Debug, Deserialize)]
struct AccountToolkit {
    slug: String,
}

#[derive(Debug, Deserialize)]
struct AccountState {
    #[serde(default)]
    val: Option<serde_json::Value>,
}

impl ConnectedAccountRaw {
    fn into_public(self) -> ComposioAccount {
        let label = self
            .alias
            .filter(|value| !value.trim().is_empty())
            .or_else(|| {
                self.state.and_then(|state| state.val).and_then(|value| {
                    value
                        .get("displayName")
                        .and_then(|v| v.as_str())
                        .map(str::to_owned)
                })
            })
            .or(self.word_id);
        ComposioAccount {
            id: self.id,
            toolkit_slug: self.toolkit.slug,
            status: self.status,
            label,
        }
    }
}

#[derive(Debug, Deserialize)]
struct SessionRaw {
    session_id: String,
}

#[derive(Debug, Deserialize)]
struct AuthConfigRaw {
    id: String,
}

#[derive(Debug, Deserialize)]
struct LinkRaw {
    redirect_url: String,
    connected_account_id: String,
}

#[derive(Debug, Deserialize)]
struct ToolRaw {
    slug: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    input_parameters: serde_json::Value,
}

impl ComposioApi {
    pub fn new(api_key: &str, user_id: String) -> anyhow::Result<Self> {
        Self::with_base_url(api_key, user_id, API_BASE_URL)
    }

    fn with_base_url(api_key: &str, user_id: String, base_url: &str) -> anyhow::Result<Self> {
        let api_key = Zeroizing::new(api_key.to_owned());
        if api_key.trim().is_empty() {
            anyhow::bail!("Composio Platform API key is empty");
        }
        if user_id.trim().is_empty() {
            anyhow::bail!("Composio user id is empty");
        }
        let url = reqwest::Url::parse(base_url)?;
        let local_test_endpoint = url.scheme() == "http" && url.host_str() == Some("127.0.0.1");
        if url.scheme() != "https" && !local_test_endpoint {
            anyhow::bail!("Composio API base URL must use HTTPS");
        }
        Ok(Self {
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(30))
                .build()?,
            api_key: Arc::new(api_key),
            user_id: Arc::from(user_id.trim()),
            base_url: Arc::from(base_url.trim_end_matches('/')),
        })
    }

    pub async fn validate_key(&self) -> anyhow::Result<()> {
        self.get::<Page<ToolkitRaw>>("/toolkits", &[("limit", "1")])
            .await
            .map(|_| ())
    }

    pub async fn search_toolkits(&self, query: &str) -> anyhow::Result<Vec<ComposioToolkit>> {
        let mut cursor: Option<String> = None;
        let mut items = Vec::new();
        for _ in 0..20 {
            let limit = TOOLKIT_PAGE_SIZE.to_string();
            let mut params = vec![("sort_by", "usage"), ("limit", limit.as_str())];
            let query = query.trim();
            if !query.is_empty() {
                params.push(("search", query));
            }
            if let Some(value) = cursor.as_deref() {
                params.push(("cursor", value));
            }
            let page: Page<ToolkitRaw> = self.get("/toolkits", &params).await?;
            items.extend(page.items.into_iter().map(ToolkitRaw::into_public));
            cursor = page.next_cursor;
            if cursor.is_none() {
                return Ok(items);
            }
        }
        anyhow::bail!("Composio toolkit catalog exceeded the pagination limit")
    }

    pub async fn connected_accounts(&self) -> anyhow::Result<Vec<ComposioAccount>> {
        self.connected_accounts_filtered(None).await
    }

    pub async fn connected_account(
        &self,
        account_id: &str,
    ) -> anyhow::Result<Option<ComposioAccount>> {
        validate_account_id(account_id)?;
        Ok(self
            .connected_accounts_filtered(Some(account_id))
            .await?
            .into_iter()
            .next())
    }

    async fn connected_accounts_filtered(
        &self,
        account_id: Option<&str>,
    ) -> anyhow::Result<Vec<ComposioAccount>> {
        let mut cursor: Option<String> = None;
        let mut items = Vec::new();
        for _ in 0..20 {
            let limit = PAGE_SIZE.to_string();
            let mut params = vec![
                ("user_ids", self.user_id.as_ref()),
                ("limit", limit.as_str()),
            ];
            if let Some(account_id) = account_id {
                params.push(("connected_account_ids", account_id));
            }
            if let Some(value) = cursor.as_deref() {
                params.push(("cursor", value));
            }
            let page: Page<ConnectedAccountRaw> = self.get("/connected_accounts", &params).await?;
            items.extend(page.items.into_iter().map(ConnectedAccountRaw::into_public));
            cursor = page.next_cursor;
            if cursor.is_none() {
                return Ok(items);
            }
        }
        anyhow::bail!("Composio connected-account list exceeded the pagination limit")
    }

    pub async fn connect(&self, toolkit_slug: &str) -> anyhow::Result<ComposioConnectionLink> {
        validate_slug(toolkit_slug)?;
        let limit = PAGE_SIZE.to_string();
        let configs: Page<AuthConfigRaw> = self
            .get(
                "/auth_configs",
                &[
                    ("toolkit_slug", toolkit_slug),
                    ("is_composio_managed", "true"),
                    ("limit", limit.as_str()),
                ],
            )
            .await?;
        let mut configs = configs.items.into_iter();
        let auth_config_id = configs.next().map(|config| config.id).ok_or_else(|| {
            anyhow::anyhow!("No Composio-managed auth config is available for this toolkit")
        })?;
        if configs.next().is_some() {
            anyhow::bail!(
                "Multiple Composio-managed auth configs are available; choose one explicitly in Composio first"
            );
        }
        validate_account_id(&auth_config_id)?;
        let response: LinkRaw = self.post(
            "/connected_accounts/link",
            &serde_json::json!({"auth_config_id": auth_config_id, "user_id": self.user_id.as_ref()}),
        ).await?;
        validate_connect_url(&response.redirect_url)?;
        Ok(ComposioConnectionLink {
            url: response.redirect_url,
            connected_account_id: Some(response.connected_account_id),
        })
    }

    pub async fn create_session(&self, toolkit_slug: &str) -> anyhow::Result<String> {
        self.create_session_for(toolkit_slug, None).await
    }

    pub async fn create_session_for(
        &self,
        toolkit_slug: &str,
        account_id: Option<&str>,
    ) -> anyhow::Result<String> {
        validate_slug(toolkit_slug)?;
        let mut body = serde_json::json!({
            "user_id": self.user_id.as_ref(),
            "toolkits": {"enable": [toolkit_slug]},
            "manage_connections": {"enable": false},
            "proxy_execute": {"enable": false},
            "workbench": {"enable": false},
            "preload": {"tools": "all"}
        });
        if let Some(account_id) = account_id {
            validate_account_id(account_id)?;
            body["connected_accounts"] = serde_json::json!({toolkit_slug: [account_id]});
        }
        let response: SessionRaw = self.post("/tool_router/session", &body).await?;
        if response.session_id.trim().is_empty() {
            anyhow::bail!("Composio returned an empty session id");
        }
        Ok(response.session_id)
    }

    pub async fn tools(&self, session_id: &str) -> anyhow::Result<Vec<ComposioTool>> {
        validate_slug(session_id)?;
        let mut cursor: Option<String> = None;
        let mut items = Vec::new();
        for _ in 0..20 {
            let limit = PAGE_SIZE.to_string();
            let mut params = vec![("limit", limit.as_str())];
            if let Some(value) = cursor.as_deref() {
                params.push(("cursor", value));
            }
            let page: Page<ToolRaw> = self
                .get(&format!("/tool_router/session/{session_id}/tools"), &params)
                .await?;
            items.extend(page.items.into_iter().map(|tool| ComposioTool {
                slug: tool.slug,
                description: tool.description,
                input_schema: normalize_input_schema(tool.input_parameters),
            }));
            cursor = page.next_cursor;
            if cursor.is_none() {
                return Ok(items);
            }
        }
        anyhow::bail!("Composio tool list exceeded the pagination limit")
    }

    pub async fn execute(
        &self,
        session_id: &str,
        tool_slug: &str,
        account_id: Option<&str>,
        arguments: serde_json::Value,
    ) -> anyhow::Result<serde_json::Value> {
        validate_slug(session_id)?;
        validate_slug(tool_slug)?;
        if let Some(id) = account_id {
            validate_account_id(id)?;
        }
        let mut body = serde_json::json!({"tool_slug": tool_slug, "arguments": arguments});
        if let Some(id) = account_id {
            body["account"] = serde_json::Value::String(id.to_owned());
        }
        self.post(&format!("/tool_router/session/{session_id}/execute"), &body)
            .await
    }

    pub async fn disconnect(&self, account_id: &str) -> anyhow::Result<()> {
        validate_account_id(account_id)?;
        let response = self
            .client
            .delete(format!(
                "{}{}/{}",
                self.base_url, "/connected_accounts", account_id
            ))
            .query(&[("revoke_on_delete", "true")])
            .header("x-api-key", self.api_key.as_str())
            .send()
            .await?;
        ensure_success(response).await
    }

    async fn get<T: for<'de> Deserialize<'de>>(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> anyhow::Result<T> {
        let response = self
            .client
            .get(format!("{}{path}", self.base_url))
            .header("x-api-key", self.api_key.as_str())
            .query(query)
            .send()
            .await?;
        response_json(response).await
    }

    async fn post<T: for<'de> Deserialize<'de>>(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> anyhow::Result<T> {
        let response = self
            .client
            .post(format!("{}{path}", self.base_url))
            .header("x-api-key", self.api_key.as_str())
            .json(body)
            .send()
            .await?;
        response_json(response).await
    }
}

async fn response_json<T: for<'de> Deserialize<'de>>(
    response: reqwest::Response,
) -> anyhow::Result<T> {
    ensure_success_status(response.status())?;
    Ok(response.json().await?)
}

async fn ensure_success(response: reqwest::Response) -> anyhow::Result<()> {
    ensure_success_status(response.status())
}

fn ensure_success_status(status: reqwest::StatusCode) -> anyhow::Result<()> {
    if !status.is_success() {
        anyhow::bail!("Composio API returned HTTP {status}");
    }
    Ok(())
}

fn normalize_input_schema(schema: serde_json::Value) -> serde_json::Value {
    if schema.get("type").and_then(serde_json::Value::as_str) == Some("object") {
        schema
    } else if schema.is_object() {
        serde_json::json!({"type":"object","properties":schema,"additionalProperties":false})
    } else {
        serde_json::json!({"type":"object","properties":{},"additionalProperties":false})
    }
}

fn validate_slug(value: &str) -> anyhow::Result<()> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        anyhow::bail!("Invalid Composio identifier");
    }
    Ok(())
}

fn validate_account_id(value: &str) -> anyhow::Result<()> {
    validate_slug(value)
}

fn validate_connect_url(raw: &str) -> anyhow::Result<()> {
    let url = reqwest::Url::parse(raw)?;
    if url.scheme() != "https"
        || url.host_str() != Some("connect.composio.dev")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        anyhow::bail!("Composio returned an unexpected authorization URL");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn toolkit_catalog_uses_documented_page_size_and_follows_next_cursor() {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::net::TcpListener;
        use std::sync::mpsc;
        use std::thread;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (tx, rx) = mpsc::channel();
        let server = thread::spawn(move || {
            for response_body in [
                r#"{"items":[{"slug":"gmail","name":"Gmail"}],"next_cursor":"next-page"}"#,
                r#"{"items":[{"slug":"slack","name":"Slack"}],"next_cursor":null}"#,
            ] {
                let (stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream);
                let mut request = String::new();
                let mut content_length = 0usize;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    if let Some((name, value)) = line.split_once(':')
                        && name.eq_ignore_ascii_case("content-length")
                    {
                        content_length = value.trim().parse().unwrap_or(0);
                    }
                    request.push_str(&line);
                }
                let mut body = vec![0; content_length];
                reader.read_exact(&mut body).unwrap();
                tx.send(request).unwrap();
                let mut stream = reader.into_inner();
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", response_body.len(), response_body).unwrap();
            }
        });

        let api = ComposioApi::with_base_url(
            "platform-secret",
            "local-user".to_string(),
            &format!("http://{address}/api/v3.1"),
        )
        .unwrap();
        let catalog = thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(api.search_toolkits(""))
        })
        .join()
        .unwrap()
        .unwrap();

        assert_eq!(
            catalog
                .iter()
                .map(|toolkit| toolkit.slug.as_str())
                .collect::<Vec<_>>(),
            ["gmail", "slack"]
        );
        let first_page = rx.recv().unwrap();
        let second_page = rx.recv().unwrap();
        assert!(first_page.contains("limit=1000"));
        assert!(second_page.contains("cursor=next-page"));
        server.join().unwrap();
    }

    #[test]
    fn accepts_only_https_composio_connect_links() {
        assert!(validate_connect_url("https://connect.composio.dev/link/ln_123").is_ok());
        assert!(validate_connect_url("http://connect.composio.dev/link/ln_123").is_err());
        assert!(validate_connect_url("https://attacker.example/link/ln_123").is_err());
        assert!(validate_connect_url("https://user@connect.composio.dev/link/ln_123").is_err());
        assert!(validate_connect_url("not a url").is_err());
    }

    #[test]
    fn platform_endpoint_requires_https_except_loopback_test_server() {
        assert!(
            ComposioApi::with_base_url("key", "user".into(), "http://example.com/api").is_err()
        );
        assert!(ComposioApi::with_base_url("key", "user".into(), "file://127.0.0.1/api").is_err());
        assert!(
            ComposioApi::with_base_url("key", "user".into(), "http://127.0.0.1:1234/api").is_ok()
        );
        assert!(
            ComposioApi::with_base_url("key", "user".into(), "https://backend.composio.dev/api")
                .is_ok()
        );
    }

    #[test]
    fn rejects_malformed_toolkit_and_connected_account_identifiers() {
        assert!(validate_slug("gmail").is_ok());
        assert!(validate_slug("../gmail").is_err());
        assert!(validate_slug("gmail/execute").is_err());
        assert!(validate_account_id("ca_123").is_ok());
        assert!(validate_account_id("ca_123?x=y").is_err());
    }

    #[test]
    fn maps_toolkit_branding_and_usage_from_current_catalog_shape() {
        let toolkit: ToolkitRaw = serde_json::from_value(serde_json::json!({
            "slug": "google_calendar", "name": "Google Calendar", "app": "Google Calendar",
            "meta": {"description": "Manage events", "logo": "https://cdn.composio.dev/google-calendar.svg"}
        })).unwrap();
        let public = toolkit.into_public();
        assert_eq!(public.slug, "google_calendar");
        assert_eq!(public.publisher, "Google Calendar");
    }

    #[test]
    fn maps_connected_accounts_without_returning_provider_tokens() {
        let account: ConnectedAccountRaw = serde_json::from_value(serde_json::json!({
            "id":"ca_123", "status":"ACTIVE", "toolkit":{"slug":"gmail"}, "alias":"Work Gmail",
            "state":{"val":{"displayName":"work@example.test","oauth_token":"secret"}}
        }))
        .unwrap();
        let public = account.into_public();
        assert_eq!(public.id, "ca_123");
        assert_eq!(public.label.as_deref(), Some("Work Gmail"));
        assert!(!serde_json::to_string(&public).unwrap().contains("secret"));
    }

    #[tokio::test]
    async fn connect_uses_managed_auth_config_and_keeps_platform_key_in_header() {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::net::TcpListener;
        use std::sync::mpsc;
        use std::thread;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (tx, rx) = mpsc::channel();
        let server = thread::spawn(move || {
            for response_body in [
                r#"{"items":[{"id":"ac_managed_123"}]}"#,
                r#"{"redirect_url":"https://connect.composio.dev/link/ln_123","connected_account_id":"ca_123"}"#,
            ] {
                let (stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream);
                let mut request = String::new();
                let mut content_length = 0usize;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    if let Some((name, value)) = line.split_once(':') {
                        if name.eq_ignore_ascii_case("content-length") {
                            content_length = value.trim().parse().unwrap_or(0);
                        }
                    }
                    request.push_str(&line);
                }
                let mut body = vec![0; content_length];
                reader.read_exact(&mut body).unwrap();
                request.push_str(std::str::from_utf8(&body).unwrap());
                tx.send(request).unwrap();
                let mut stream = reader.into_inner();
                write!(stream, "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", response_body.len(), response_body).unwrap();
            }
        });

        let api = ComposioApi::with_base_url(
            "platform-secret",
            "local-user".to_string(),
            &format!("http://{address}/api/v3.1"),
        )
        .unwrap();
        let link = std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(api.connect("gmail"))
        })
        .join()
        .unwrap()
        .unwrap();
        assert_eq!(link.url, "https://connect.composio.dev/link/ln_123");
        assert_eq!(link.connected_account_id.as_deref(), Some("ca_123"));
        let lookup_config = rx.recv().unwrap();
        let create_link = rx.recv().unwrap();
        assert!(lookup_config.contains("GET /api/v3.1/auth_configs?"));
        assert!(lookup_config.contains("toolkit_slug=gmail"));
        assert!(lookup_config.contains("is_composio_managed=true"));
        assert!(
            lookup_config
                .to_ascii_lowercase()
                .contains("x-api-key: platform-secret")
        );
        assert!(create_link.contains("POST /api/v3.1/connected_accounts/link"));
        assert!(create_link.contains("x-api-key: platform-secret"));
        let link_body = create_link.lines().last().unwrap_or_default();
        assert!(link_body.contains(r#""auth_config_id":"ac_managed_123""#));
        assert!(link_body.contains(r#""user_id":"local-user""#));
        assert!(!link_body.contains("platform-secret"));
        server.join().unwrap();
    }

    #[test]
    fn maps_account_display_name_when_alias_is_missing() {
        let account: ConnectedAccountRaw = serde_json::from_value(serde_json::json!({
            "id":"ca_123", "status":"ACTIVE", "toolkit":{"slug":"gmail"},
            "state":{"val":{"displayName":"Personal Gmail"}}
        }))
        .unwrap();
        assert_eq!(
            account.into_public().label.as_deref(),
            Some("Personal Gmail")
        );
    }
}
