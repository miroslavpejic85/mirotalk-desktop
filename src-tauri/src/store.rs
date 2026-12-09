//! Config persistence: a single JSON file in the OS app-config directory.
//!
//! Writes are atomic (temp file + rename) so a crash can never leave a
//! half-written config, and on Unix the file is readable only by the user.
//! A corrupt file is kept aside as `config.json.corrupt` instead of being
//! silently overwritten.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::model::Config;

pub fn config_path(dir: &Path) -> PathBuf {
    dir.join("config.json")
}

pub fn load(path: &Path) -> Config {
    match fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<Config>(&text) {
            Ok(cfg) => cfg.sanitize(),
            Err(e) => {
                log::error!("config unreadable ({e}); keeping a copy and starting fresh");
                let _ = fs::rename(path, path.with_extension("json.corrupt"));
                Config::default()
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::default(),
        Err(e) => {
            log::error!("cannot read config: {e}");
            Config::default()
        }
    }
}

pub fn save(path: &Path, cfg: &Config) -> Result<(), String> {
    let dir = path.parent().ok_or("invalid config path")?;
    fs::create_dir_all(dir).map_err(|e| format!("cannot create config dir: {e}"))?;
    let json = serde_json::to_vec_pretty(cfg).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    {
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts
            .open(&tmp)
            .map_err(|e| format!("cannot write config: {e}"))?;
        file.write_all(&json)
            .map_err(|e| format!("cannot write config: {e}"))?;
        file.sync_all()
            .map_err(|e| format!("cannot write config: {e}"))?;
    }
    fs::rename(&tmp, path).map_err(|e| format!("cannot save config: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mirotalk-desktop-test-{name}-{}",
            crate::model::new_id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trip() {
        let dir = temp_dir("rt");
        let path = config_path(&dir);
        let fresh = load(&path);
        assert_eq!(fresh.instances.len(), Config::default().instances.len());
        assert!(!path.exists(), "loading must not create the file");
        let mut cfg = Config::default();
        cfg.settings.display_name = "Miro".into();
        save(&path, &cfg).unwrap();
        assert_eq!(load(&path), cfg);
        assert!(!path.with_extension("json.tmp").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn corrupt_file_is_preserved() {
        let dir = temp_dir("corrupt");
        let path = config_path(&dir);
        fs::write(&path, "{not json").unwrap();
        let cfg = load(&path);
        assert_eq!(cfg.instances.len(), Config::default().instances.len());
        assert_eq!(
            fs::read_to_string(path.with_extension("json.corrupt")).unwrap(),
            "{not json"
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
