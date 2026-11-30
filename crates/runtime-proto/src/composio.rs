//! Secret-free Composio state exchanged between the local engine and UI.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposioStatus {
    pub configured: bool,
    pub runtime_tools_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposioToolkit {
    pub slug: String,
    pub name: String,
    pub publisher: String,
    pub description: String,
    pub logo: Option<String>,
    pub no_auth: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposioAccount {
    pub id: String,
    pub toolkit_slug: String,
    pub status: String,
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposioConnectionLink {
    pub url: String,
    pub connected_account_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_contracts_contain_no_platform_credentials() {
        let payload = serde_json::to_string(&ComposioStatus {
            configured: true,
            runtime_tools_available: false,
        })
        .unwrap();
        assert!(!payload.contains("apiKey"));
        assert!(!payload.contains("secret"));
        let old: ComposioStatus = serde_json::from_str("{}").unwrap();
        assert!(!old.configured);
    }
}
