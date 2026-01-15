use super::connection::Db;

pub fn init(db: &Db) -> rusqlite::Result<()> {
    let conn = db.0.lock();

    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS app_config (
            key         TEXT PRIMARY KEY,
            value       TEXT NOT NULL,
            updated_at  INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS scrape_site (
            id                INTEGER PRIMARY KEY AUTOINCREMENT,
            site_key          TEXT NOT NULL UNIQUE,
            name              TEXT NOT NULL,
            domains           TEXT NOT NULL,
            manga_rule_json   TEXT NOT NULL,
            chapter_rule_json TEXT NOT NULL,
            enabled           INTEGER NOT NULL DEFAULT 1,
            created_at        INTEGER NOT NULL,
            updated_at        INTEGER NOT NULL
        );
        "#,
    )?;

    seed_default_data(&conn)?;

    Ok(())
}

fn seed_default_data(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        r#"
        INSERT INTO app_config (key, value, updated_at)
        VALUES
            ('theme', 'dark', strftime('%s','now')),
            ('language', 'id', strftime('%s','now')),
            ('image_format', 'webp', strftime('%s','now')),
            ('reader_direction', 'ltr', strftime('%s','now')),
            ('download_dir', 'D:/Tutorial/manga', strftime('%s','now'))
        ON CONFLICT(key) DO NOTHING;
        "#,
    )
}
