//! Secret Service storage for the two core secrets.

use inlines_core::{Error, Result, SecretStore};

pub struct KeyringStore {
    keyring: oo7::Keyring,
}

impl KeyringStore {
    /// Must be called outside the Tokio runtime (from the GTK thread).
    pub fn open() -> Result<Self> {
        let keyring = crate::runtime()
            .block_on(oo7::Keyring::new())
            .map_err(|e| Error::SecretStore(format!("no Secret Service available: {e}")))?;
        crate::runtime()
            .block_on(keyring.unlock())
            .map_err(|e| Error::SecretStore(format!("keyring is locked: {e}")))?;
        Ok(Self { keyring })
    }

    fn attrs(key: &str) -> [(&'static str, String); 2] {
        [("application", crate::APP_ID.to_string()), ("inlines-key", key.to_string())]
    }
}

impl SecretStore for KeyringStore {
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
        crate::runtime().block_on(async {
            let items = self
                .keyring
                .search_items(&Self::attrs(key))
                .await
                .map_err(|e| Error::SecretStore(e.to_string()))?;
            match items.first() {
                Some(item) => {
                    let s = item.secret().await.map_err(|e| Error::SecretStore(e.to_string()))?;
                    Ok(Some(s.to_vec()))
                }
                None => Ok(None),
            }
        })
    }

    fn set(&self, key: &str, value: &[u8]) -> Result<()> {
        crate::runtime().block_on(async {
            self.keyring
                .create_item(&format!("In Lines {key}"), &Self::attrs(key), value.to_vec(), true)
                .await
                .map_err(|e| Error::SecretStore(e.to_string()))
        })
    }

    fn delete(&self, key: &str) -> Result<()> {
        crate::runtime().block_on(async {
            self.keyring
                .delete(&Self::attrs(key))
                .await
                .map_err(|e| Error::SecretStore(e.to_string()))
        })
    }
}
