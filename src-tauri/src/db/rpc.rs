use super::{batch, config, connection::Db, site};
use crate::error::domain::RpcError;
use serde_json::Value;
use tauri::{AppHandle, Manager};

pub fn exec(conn: &rusqlite::Connection, action: &str, payload: Value) -> anyhow::Result<Value> {
    match action {
        "site.upsert" => {
            let p = serde_json::from_value(payload)?;
            site::upsert(conn, p).map_err(|e| RpcError::InvalidPayload(e))?;
            Ok(Value::Null)
        }

        "site.list" => {
            let rows = site::list(conn)?;
            let value = serde_json::to_value(rows)?;
            Ok(value)
        }

        "site.find_by_domain" => {
            let d = payload["domain"]
                .as_str()
                .ok_or(RpcError::InvalidPayload("domain missing".to_string()))?;
            let r = site::find_by_domain(conn, d)?;
            let value = serde_json::to_value(r)?;
            Ok(value)
        }

        "config.set" => {
            let p = serde_json::from_value(payload)?;
            config::set(conn, p)?;
            Ok(Value::Null)
        }

        "config.get" => {
            let k = payload["key"]
                .as_str()
                .ok_or(RpcError::InvalidPayload("key missing".to_string()))?;
            let v = config::get(conn, k)?;
            let value = serde_json::to_value(v)?;
            Ok(value)
        }

        _ => Err(RpcError::UnknownAction(action.to_string()).into()),
    }
}

pub fn handle(app: &AppHandle, action: &str, payload: Value) -> anyhow::Result<Value> {
    let db = app.state::<Db>();
    let mut conn = db.0.lock();

    if action == "batch" {
        let batch_payload: batch::BatchPayload = serde_json::from_value(payload)?;

        let tx = conn.transaction()?;
        let result = batch::execute(&tx, batch_payload)?;
        tx.commit()?;
        Ok(result)
    } else {
        exec(&conn, action, payload)
    }
}
