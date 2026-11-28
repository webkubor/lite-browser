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
            identity_json TEXT NOT NULL, created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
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
    Ok(Arc::new(Mutex::new(db)))
}
