//! `SQLite` persistence (via `SQLx`).
//!
//! [`Database`] owns the connection pool and runs the embedded migrations on
//! start-up. Each table has a small repository type in [`repositories`] that
//! maps rows to domain models; repositories are cheap to clone and are handed
//! to feature modules through [`crate::app::AppContext`].
//!
//! Tests use an in-memory database (see [`Database::in_memory`]), which keeps
//! them fast while exercising the real SQL.

pub mod backup;
pub mod repositories;

use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};

pub use repositories::{
    AimRepository, FavoriteRepository, GoalRepository, GuideRepository, MatchRepository,
    NewsRepository, ProfileRepository,
};

/// Database errors.
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("migration failed: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("corrupt row: {0}")]
    Corrupt(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type DbResult<T> = Result<T, DbError>;

/// Handle to the application database. Cloning is cheap (shared pool).
#[derive(Clone, Debug)]
pub struct Database {
    pool: SqlitePool,
}

impl Database {
    /// Opens (or creates) the database file and applies pending migrations.
    pub async fn open(path: &Path) -> DbResult<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(options)
            .await?;
        Self::from_pool(pool).await
    }

    /// A private in-memory database (one connection so all queries share it).
    pub async fn in_memory() -> DbResult<Self> {
        let options = SqliteConnectOptions::from_str("sqlite::memory:")?.foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .idle_timeout(None)
            .max_lifetime(None)
            .connect_with(options)
            .await?;
        Self::from_pool(pool).await
    }

    async fn from_pool(pool: SqlitePool) -> DbResult<Self> {
        sqlx::migrate!("./migrations").run(&pool).await?;
        Ok(Self { pool })
    }

    /// The underlying pool, for repositories.
    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub fn matches(&self) -> MatchRepository {
        MatchRepository::new(self.pool.clone())
    }

    pub fn aim(&self) -> AimRepository {
        AimRepository::new(self.pool.clone())
    }

    pub fn goals(&self) -> GoalRepository {
        GoalRepository::new(self.pool.clone())
    }

    pub fn favorites(&self) -> FavoriteRepository {
        FavoriteRepository::new(self.pool.clone())
    }

    pub fn profile(&self) -> ProfileRepository {
        ProfileRepository::new(self.pool.clone())
    }

    pub fn guides(&self) -> GuideRepository {
        GuideRepository::new(self.pool.clone())
    }

    pub fn news(&self) -> NewsRepository {
        NewsRepository::new(self.pool.clone())
    }

    /// Writes a consistent copy of the database to `dest` (`VACUUM INTO`).
    pub async fn export_sqlite(&self, dest: &Path) -> DbResult<()> {
        if let Some(parent) = dest.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        if tokio::fs::try_exists(dest).await? {
            tokio::fs::remove_file(dest).await?;
        }
        sqlx::query("VACUUM INTO ?")
            .bind(dest.to_string_lossy().into_owned())
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
