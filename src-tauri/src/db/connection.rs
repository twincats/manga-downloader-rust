use parking_lot::Mutex;
use rusqlite::Connection;

pub struct Db(pub Mutex<Connection>);

impl Db {
    pub fn new(path: &str) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;

        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;
            "#,
        )?;

        Ok(Self(Mutex::new(conn)))
    }
}
