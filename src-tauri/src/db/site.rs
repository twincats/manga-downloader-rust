use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::db::validate;

#[derive(Deserialize)]
pub struct SiteUpsert {
    pub site_key: String,
    pub name: String,
    pub domains: String,
    pub manga_rule_json: String,
    pub chapter_rule_json: String,
}

#[derive(Serialize)]
pub struct SiteRow {
    pub site_key: String,
    pub name: String,
    pub domains: String,
    pub manga_rule_json: String,
    pub chapter_rule_json: String,
    pub enabled: i64,
}

pub fn upsert(conn: &Connection, p: SiteUpsert) -> Result<(), String> {
    validate::rule(&p.manga_rule_json)?;
    validate::rule(&p.chapter_rule_json)?;

    conn.execute(
        r#"
        INSERT INTO scrape_site
        (site_key,name,domains,manga_rule_json,chapter_rule_json,created_at,updated_at)
        VALUES (?,?,?,?,?,?,?)
        ON CONFLICT(site_key) DO UPDATE SET
            name=excluded.name,
            domains=excluded.domains,
            manga_rule_json=excluded.manga_rule_json,
            chapter_rule_json=excluded.chapter_rule_json,
            updated_at=excluded.updated_at
        "#,
        params![
            p.site_key,
            p.name,
            p.domains,
            p.manga_rule_json,
            p.chapter_rule_json,
            validate::now(),
            validate::now()
        ],
    )
    .map_err(|e| e.to_string())?;

    Ok(())
}

pub fn list(conn: &Connection) -> rusqlite::Result<Vec<SiteRow>> {
    let mut stmt = conn.prepare(
        r#"
        SELECT site_key,name,domains,manga_rule_json,chapter_rule_json,enabled
        FROM scrape_site ORDER BY site_key
        "#,
    )?;

    let rows = stmt.query_map([], |r| {
        Ok(SiteRow {
            site_key: r.get(0)?,
            name: r.get(1)?,
            domains: r.get(2)?,
            manga_rule_json: r.get(3)?,
            chapter_rule_json: r.get(4)?,
            enabled: r.get(5)?,
        })
    })?;

    Ok(rows.filter_map(Result::ok).collect())
}

pub fn find_by_domain(conn: &Connection, domain: &str) -> rusqlite::Result<Option<SiteRow>> {
    let mut stmt = conn.prepare(
        r#"
        SELECT site_key,name,domains,manga_rule_json,chapter_rule_json,enabled
        FROM scrape_site
        WHERE EXISTS (
            SELECT 1 FROM json_each(domains)
            WHERE json_each.value = ?
        )
        LIMIT 1
        "#,
    )?;

    let mut rows = stmt.query([domain])?;
    if let Some(r) = rows.next()? {
        Ok(Some(SiteRow {
            site_key: r.get(0)?,
            name: r.get(1)?,
            domains: r.get(2)?,
            manga_rule_json: r.get(3)?,
            chapter_rule_json: r.get(4)?,
            enabled: r.get(5)?,
        }))
    } else {
        Ok(None)
    }
}
