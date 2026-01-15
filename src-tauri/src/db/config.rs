use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::db::validate::now;

#[derive(Deserialize)]
pub struct ConfigSet {
    pub key: String,
    pub value: String,
}

#[derive(Serialize)]
pub struct ConfigRow {
    pub key: String,
    pub value: String,
}

pub fn set(conn: &Connection, p: ConfigSet) -> rusqlite::Result<()> {
    conn.execute(
        r#"
        INSERT INTO app_config (key,value,updated_at)
        VALUES (?,?,?)
        ON CONFLICT(key) DO UPDATE SET
            value = excluded.value,
            updated_at = excluded.updated_at
        "#,
        params![p.key, p.value, now()],
    )?;
    Ok(())
}

pub fn get(conn: &Connection, key: &str) -> rusqlite::Result<Option<ConfigRow>> {
    let mut stmt = conn.prepare("SELECT key,value FROM app_config WHERE key=? LIMIT 1")?;

    let mut rows = stmt.query([key])?;
    if let Some(r) = rows.next()? {
        Ok(Some(ConfigRow {
            key: r.get(0)?,
            value: r.get(1)?,
        }))
    } else {
        Ok(None)
    }
}
