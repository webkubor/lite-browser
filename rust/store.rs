use rusqlite::{Connection, Result};
use std::fs::OpenOptions;
#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::sync::{Arc, Mutex};

pub type Store = Arc<Mutex<Connection>>;

pub fn open(path: impl AsRef<Path>) -> Result<Store> {
    let mut options = OpenOptions::new();
    options.create(true).write(true);
    #[cfg(unix)]
    options.mode(0o600);
    options
        .open(path.as_ref())
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    let db = Connection::open(path)?;
    #[cfg(unix)]
    std::fs::set_permissions(db.path().unwrap(), std::fs::Permissions::from_mode(0o600))
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.pragma_update(None, "foreign_keys", "ON")?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS proxies (
            id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE, server TEXT NOT NULL,
            username_env TEXT, password_env TEXT, created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        CREATE TABLE IF NOT EXISTS profiles (
            id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE, os TEXT, locale TEXT,
            proxy_id TEXT REFERENCES proxies(id) ON DELETE RESTRICT,
            identity_json TEXT NOT NULL, created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            headless INTEGER NOT NULL DEFAULT 1
        );
        CREATE TABLE IF NOT EXISTS mailboxes (
            id TEXT PRIMARY KEY, address TEXT NOT NULL UNIQUE, label TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        CREATE TABLE IF NOT EXISTS email_accounts (
            id TEXT PRIMARY KEY, address TEXT NOT NULL UNIQUE, label TEXT NOT NULL,
            provider TEXT NOT NULL, secret_ref TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );",
    )?;
    // 2026-12-05 之前建的库没有 headless 列；CREATE TABLE IF NOT EXISTS 不会补，
    // 必须单独 ALTER。重复执行会报 duplicate column，所以忽略那个错误。
    if let Err(e) =
        db.execute_batch("ALTER TABLE profiles ADD COLUMN headless INTEGER NOT NULL DEFAULT 1;")
    {
        let msg = e.to_string();
        if !msg.contains("duplicate column") {
            return Err(e);
        }
    }
    Ok(Arc::new(Mutex::new(db)))
}
