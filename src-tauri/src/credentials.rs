use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
#[cfg(feature = "os-keyring")]
use std::time::Duration;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::{engine::general_purpose::STANDARD, Engine};
use rand::RngCore;
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::utils::file::write_private;

#[cfg(feature = "os-keyring")]
const SERVICE: &str = "com.bozz.sqlmanager";
#[cfg(feature = "os-keyring")]
const PROBE_ACCOUNT: &str = "__sql_manager_probe__";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialBackend {
    Keyring,
    File,
}

impl CredentialBackend {
    pub fn name(self) -> &'static str {
        match self {
            Self::Keyring => "keyring",
            Self::File => "file",
        }
    }

    pub fn note(self) -> &'static str {
        match self {
            Self::Keyring => "密码保存在操作系统凭据库中，不会写入 SQLite。",
            Self::File => "当前系统凭据库不可用，密码使用本机 AES-256-GCM 加密后保存在应用数据目录，不会以明文写入 SQLite。",
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct SecretFile {
    version: u32,
    entries: std::collections::BTreeMap<String, SecretEntry>,
}

#[derive(Serialize, Deserialize)]
struct SecretEntry {
    nonce: String,
    ciphertext: String,
}

struct Inner {
    backend: CredentialBackend,
    dir: PathBuf,
}

pub struct CredentialStore {
    inner: Mutex<Inner>,
}

impl CredentialStore {
    pub fn open(data_dir: &Path, try_keyring: bool) -> Self {
        let dir = data_dir.join("secrets");
        let backend = if try_keyring && probe_keyring() {
            CredentialBackend::Keyring
        } else {
            CredentialBackend::File
        };
        Self {
            inner: Mutex::new(Inner { backend, dir }),
        }
    }

    pub fn backend(&self) -> CredentialBackend {
        self.inner.lock().expect("credential lock").backend
    }

    pub fn set(&self, account: &str, password: &str) -> Result<(), AppError> {
        let mut inner = self.inner.lock().expect("credential lock");
        if inner.backend == CredentialBackend::Keyring {
            match keyring_set(account, password) {
                Ok(()) => return Ok(()),
                Err(error) => {
                    tracing::warn!("系统凭据库写入失败，改用本地加密文件: {error}");
                    inner.backend = CredentialBackend::File;
                }
            }
        }
        file_set(&inner.dir, account, password)
    }

    pub fn get(&self, account: &str) -> Result<Option<String>, AppError> {
        let inner = self.inner.lock().expect("credential lock");
        match inner.backend {
            CredentialBackend::Keyring => match keyring_get(account) {
                Ok(value) => Ok(value),
                Err(error) => {
                    tracing::warn!("系统凭据库读取失败: {error}");
                    file_get(&inner.dir, account)
                }
            },
            CredentialBackend::File => file_get(&inner.dir, account),
        }
    }

    pub fn delete(&self, account: &str) -> Result<(), AppError> {
        let inner = self.inner.lock().expect("credential lock");
        if inner.backend == CredentialBackend::Keyring {
            let _ = keyring_delete(account);
        }
        if secret_path(&inner.dir).exists() {
            file_delete(&inner.dir, account)?;
        }
        Ok(())
    }
}

fn probe_keyring() -> bool {
    #[cfg(not(feature = "os-keyring"))]
    {
        false
    }
    #[cfg(feature = "os-keyring")]
    {
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let ok = (|| {
                keyring_set(PROBE_ACCOUNT, "ok")?;
                let value = keyring_get(PROBE_ACCOUNT)?.unwrap_or_default();
                let _ = keyring_delete(PROBE_ACCOUNT);
                if value != "ok" {
                    return Err(AppError::message("凭据库探测失败"));
                }
                Ok(())
            })()
            .is_ok();
            let _ = sender.send(ok);
        });
        receiver.recv_timeout(Duration::from_secs(2)).unwrap_or(false)
    }
}

fn keyring_set(account: &str, password: &str) -> Result<(), AppError> {
    #[cfg(feature = "os-keyring")]
    {
        let entry = keyring::Entry::new(SERVICE, account)
            .map_err(|error| AppError::message(format!("凭据库不可用: {error}")))?;
        entry
            .set_password(password)
            .map_err(|error| AppError::message(format!("凭据库写入失败: {error}")))
    }
    #[cfg(not(feature = "os-keyring"))]
    {
        let _ = (account, password);
        Err(AppError::message("当前构建未启用系统凭据库"))
    }
}

fn keyring_get(account: &str) -> Result<Option<String>, AppError> {
    #[cfg(feature = "os-keyring")]
    {
        let entry = keyring::Entry::new(SERVICE, account)
            .map_err(|error| AppError::message(format!("凭据库不可用: {error}")))?;
        match entry.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(AppError::message(format!("凭据库读取失败: {error}"))),
        }
    }
    #[cfg(not(feature = "os-keyring"))]
    {
        let _ = account;
        Err(AppError::message("当前构建未启用系统凭据库"))
    }
}

fn keyring_delete(account: &str) -> Result<(), AppError> {
    #[cfg(feature = "os-keyring")]
    {
        let entry = keyring::Entry::new(SERVICE, account)
            .map_err(|error| AppError::message(format!("凭据库不可用: {error}")))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(AppError::message(format!("凭据库删除失败: {error}"))),
        }
    }
    #[cfg(not(feature = "os-keyring"))]
    {
        let _ = account;
        Ok(())
    }
}

fn secret_path(dir: &Path) -> PathBuf {
    dir.join("credentials.json")
}

fn key_path(dir: &Path) -> PathBuf {
    dir.join("master.key")
}

fn load_key(dir: &Path) -> Result<[u8; 32], AppError> {
    let path = key_path(dir);
    if path.exists() {
        let bytes = fs::read(&path)?;
        if bytes.len() != 32 {
            return Err(AppError::message("凭据主密钥无效"));
        }
        let mut key = [0u8; 32];
        key.copy_from_slice(&bytes);
        return Ok(key);
    }
    let mut key = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut key);
    write_private(&path, &key)?;
    Ok(key)
}

fn load_file(dir: &Path) -> Result<SecretFile, AppError> {
    let path = secret_path(dir);
    if !path.exists() {
        return Ok(SecretFile {
            version: 1,
            entries: std::collections::BTreeMap::new(),
        });
    }
    let text = fs::read_to_string(path)?;
    if text.trim().is_empty() {
        return Ok(SecretFile {
            version: 1,
            entries: std::collections::BTreeMap::new(),
        });
    }
    serde_json::from_str(&text).map_err(|error| AppError::message(format!("凭据文件损坏: {error}")))
}

fn save_file(dir: &Path, file: &SecretFile) -> Result<(), AppError> {
    let text = serde_json::to_string(file)
        .map_err(|error| AppError::message(format!("凭据文件写入失败: {error}")))?;
    write_private(&secret_path(dir), text.as_bytes())
}

fn file_set(dir: &Path, account: &str, password: &str) -> Result<(), AppError> {
    let key = load_key(dir)?;
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|_| AppError::message("无法初始化加密"))?;
    let mut nonce_bytes = [0u8; 12];
    rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, password.as_bytes())
        .map_err(|_| AppError::message("密码加密失败"))?;
    let mut file = load_file(dir)?;
    file.version = 1;
    file.entries.insert(
        account.to_string(),
        SecretEntry {
            nonce: STANDARD.encode(nonce_bytes),
            ciphertext: STANDARD.encode(ciphertext),
        },
    );
    save_file(dir, &file)
}

fn file_get(dir: &Path, account: &str) -> Result<Option<String>, AppError> {
    let file = load_file(dir)?;
    let Some(entry) = file.entries.get(account) else {
        return Ok(None);
    };
    let key = load_key(dir)?;
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|_| AppError::message("无法初始化加密"))?;
    let nonce_bytes = STANDARD
        .decode(entry.nonce.as_bytes())
        .map_err(|_| AppError::message("凭据文件损坏"))?;
    if nonce_bytes.len() != 12 {
        return Err(AppError::message("凭据文件损坏"));
    }
    let ciphertext = STANDARD
        .decode(entry.ciphertext.as_bytes())
        .map_err(|_| AppError::message("凭据文件损坏"))?;
    let nonce = Nonce::from_slice(&nonce_bytes);
    let plain = cipher
        .decrypt(nonce, ciphertext.as_ref())
        .map_err(|_| AppError::message("密码解密失败"))?;
    String::from_utf8(plain).map(Some).map_err(|_| AppError::message("密码解密失败"))
}

fn file_delete(dir: &Path, account: &str) -> Result<(), AppError> {
    let mut file = load_file(dir)?;
    file.entries.remove(account);
    save_file(dir, &file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_backend_roundtrip_does_not_store_plaintext() {
        let dir = std::env::temp_dir().join(format!("sqlm-cred-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let store = CredentialStore {
            inner: Mutex::new(Inner {
                backend: CredentialBackend::File,
                dir: dir.clone(),
            }),
        };
        store.set("conn", "SuperSecret123").unwrap();
        assert_eq!(store.get("conn").unwrap().as_deref(), Some("SuperSecret123"));
        let raw = fs::read_to_string(secret_path(&dir)).unwrap();
        assert!(!raw.contains("SuperSecret123"));
        store.delete("conn").unwrap();
        assert_eq!(store.get("conn").unwrap(), None);
        let _ = fs::remove_dir_all(dir);
    }
}
