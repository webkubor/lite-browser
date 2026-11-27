use rusqlite::{Connection, Result};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::{
    fs::OpenOptions,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
};

pub type Store = Arc<Mutex<Connection>>;

pub fn open(path: impl AsRef<Path>) -> Result<Store> {
    OpenOptions::new()
        .create(true)
        .write(true)
        .mode(0o600)
        .open(path.as_ref())
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    let db = Connection::open(path)?;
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
        );",
    )?;
    Ok(Arc::new(Mutex::new(db)))
}
