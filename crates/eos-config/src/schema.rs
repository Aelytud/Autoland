use schemars::schema_for;
use serde_json::Value;

use crate::model::AppConfig;

/// Generates the JSON Schema for [`AppConfig`] deterministically.
#[must_use]
pub fn generate_json_schema() -> Value {
    let schema = schema_for!(AppConfig);
    serde_json::to_value(schema).unwrap_or(Value::Null)
}

/// Serializes the generated JSON Schema for [`AppConfig`] as pretty-printed JSON.
pub fn generate_json_schema_pretty() -> Result<String, serde_json::Error> {
    let mut formatted = serde_json::to_string_pretty(&generate_json_schema())?;
    formatted.push('\n');
    Ok(formatted)
}
