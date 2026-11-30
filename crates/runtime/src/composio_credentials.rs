//! Application-owned Composio credentials stored in the OS keyring.

use std::fmt;
use std::sync::Arc;
use zeroize::Zeroizing;

const SERVICE: &str = "com.aucteris.octelis";
const ACCOUNT: &str = "composio-platform-api-key";

pub trait CredentialBackend: Send + Sync {
    fn get(&self, account: &str) -> anyhow::Result<Option<String>>;
    fn set(&self, account: &str, value: &str) -> anyhow::Result<()>;
    fn delete(&self, account: &str) -> anyhow::Result<()>;
}

struct SystemCredentialBackend;

impl CredentialBackend for SystemCredentialBackend {
    fn get(&self, account: &str) -> anyhow::Result<Option<String>> {
        let entry = keyring::Entry::new(SERVICE, account)?;
        match entry.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
    fn set(&self, account: &str, value: &str) -> anyhow::Result<()> {
        keyring::Entry::new(SERVICE, account)?.set_password(value)?;
        Ok(())
    }
    fn delete(&self, account: &str) -> anyhow::Result<()> {
        match keyring::Entry::new(SERVICE, account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
}

#[derive(Clone)]
pub struct ComposioCredentials {
    backend: Arc<dyn CredentialBackend>,
}

impl fmt::Debug for ComposioCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComposioCredentials")
            .field("configured", &self.is_configured().unwrap_or(false))
            .finish_non_exhaustive()
    }
}

impl Default for ComposioCredentials {
    fn default() -> Self {
        Self::new(Arc::new(SystemCredentialBackend))
    }
}

impl ComposioCredentials {
    pub fn new(backend: Arc<dyn CredentialBackend>) -> Self {
        Self { backend }
    }

    pub fn is_configured(&self) -> anyhow::Result<bool> {
        Ok(self
            .read_for_engine()?
            .is_some_and(|key| !key.trim().is_empty()))
    }

    /// The returned value is intended only for the local Composio API client.
    pub fn read_for_engine(&self) -> anyhow::Result<Option<Zeroizing<String>>> {
        Ok(self.backend.get(ACCOUNT)?.map(Zeroizing::new))
    }

    /// Stores only after the caller has validated the key against Composio.
    pub fn save_validated(&self, api_key: &str) -> anyhow::Result<()> {
        let api_key = api_key.trim();
        if api_key.is_empty() {
            anyhow::bail!("Composio Platform API key cannot be empty");
        }
        self.backend.set(ACCOUNT, api_key)
    }

    pub fn delete(&self) -> anyhow::Result<()> {
        self.backend.delete(ACCOUNT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MemoryCredentialBackend(Mutex<HashMap<String, String>>);
    impl CredentialBackend for MemoryCredentialBackend {
        fn get(&self, account: &str) -> anyhow::Result<Option<String>> {
            Ok(self.0.lock().unwrap().get(account).cloned())
        }
        fn set(&self, account: &str, value: &str) -> anyhow::Result<()> {
            self.0
                .lock()
                .unwrap()
                .insert(account.to_owned(), value.to_owned());
            Ok(())
        }
        fn delete(&self, account: &str) -> anyhow::Result<()> {
            self.0.lock().unwrap().remove(account);
            Ok(())
        }
    }

    #[test]
    fn status_only_reports_presence_and_key_is_not_in_debug() {
        let credentials = ComposioCredentials::new(Arc::new(MemoryCredentialBackend::default()));
        assert!(!credentials.is_configured().unwrap());
        credentials.save_validated("  platform-secret  ").unwrap();
        assert!(credentials.is_configured().unwrap());
        assert_eq!(
            credentials
                .read_for_engine()
                .unwrap()
                .as_deref()
                .map(String::as_str),
            Some("platform-secret")
        );
        assert!(!format!("{credentials:?}").contains("platform-secret"));
    }

    #[test]
    fn empty_key_cannot_replace_existing_credential() {
        let credentials = ComposioCredentials::new(Arc::new(MemoryCredentialBackend::default()));
        credentials.save_validated("existing-key").unwrap();
        assert!(credentials.save_validated("  ").is_err());
        assert_eq!(
            credentials
                .read_for_engine()
                .unwrap()
                .as_deref()
                .map(String::as_str),
            Some("existing-key")
        );
    }

    #[test]
    fn deleting_key_clears_global_configuration_status() {
        let credentials = ComposioCredentials::new(Arc::new(MemoryCredentialBackend::default()));
        credentials.save_validated("key").unwrap();
        credentials.delete().unwrap();
        assert!(!credentials.is_configured().unwrap());
    }
}
