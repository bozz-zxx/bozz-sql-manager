use std::path::PathBuf;

use sqlx::SqlitePool;
use tokio::sync::RwLock;

use crate::credentials::CredentialStore;
use crate::database::{ensure_layout, migrate, open_pool};
use crate::drivers::mysql::MysqlManager;
use crate::error::AppError;

pub struct AppState {
    pub db: RwLock<SqlitePool>,
    pub data_dir: PathBuf,
    pub credentials: CredentialStore,
    pub mysql: MysqlManager,
}

impl AppState {
    pub async fn initialize(data_dir: PathBuf) -> Result<Self, AppError> {
        Self::initialize_with(data_dir, true).await
    }

    pub async fn initialize_with(data_dir: PathBuf, try_keyring: bool) -> Result<Self, AppError> {
        ensure_layout(&data_dir)?;
        let pool = open_pool(&data_dir.join("database").join("metadata.db")).await?;
        migrate(&pool).await?;
        super::settings::ensure_defaults(&pool).await?;
        Ok(Self {
            db: RwLock::new(pool),
            credentials: CredentialStore::open(&data_dir, try_keyring),
            mysql: MysqlManager::default(),
            data_dir,
        })
    }

    pub async fn pool(&self) -> SqlitePool {
        self.db.read().await.clone()
    }
}
