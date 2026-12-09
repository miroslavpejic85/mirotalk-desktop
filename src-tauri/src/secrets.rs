//! Server API keys in the OS credential store (macOS Keychain, Windows
//! Credential Manager, Secret Service on Linux). Keys never touch the config
//! file, logs or the webview: the frontend can only set or delete them.

const SERVICE: &str = "com.mirotalk.desktop";

fn entry(instance_id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, &format!("api-key:{instance_id}"))
        .map_err(|e| format!("Credential store unavailable: {e}"))
}

pub fn set(instance_id: &str, key: &str) -> Result<(), String> {
    entry(instance_id)?
        .set_password(key)
        .map_err(|e| format!("Cannot store API key: {e}"))
}

pub fn get(instance_id: &str) -> Result<Option<String>, String> {
    match entry(instance_id)?.get_password() {
        Ok(key) => Ok(Some(key)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(format!("Cannot read API key: {e}")),
    }
}

pub fn delete(instance_id: &str) -> Result<(), String> {
    match entry(instance_id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("Cannot delete API key: {e}")),
    }
}
