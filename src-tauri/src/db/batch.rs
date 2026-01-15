use rusqlite::Transaction;
use serde::Deserialize;
use serde_json::Value;

use crate::db::rpc;

#[derive(Deserialize)]
pub struct BatchItem {
    pub action: String,
    pub payload: Value,
}

#[derive(Deserialize)]
pub struct BatchPayload {
    pub actions: Vec<BatchItem>,
}

pub fn execute(tx: &Transaction, payload: BatchPayload) -> anyhow::Result<Value> {
    let mut results = Vec::new();

    for item in payload.actions {
        let r = rpc::exec(tx, &item.action, item.payload)?;
        results.push(r);
    }

    Ok(Value::Array(results))
}
