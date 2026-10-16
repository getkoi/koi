//! Pure reported-result helpers. No network or credential transport.
use anyhow::{Context, Result};
use async_trait::async_trait;
use serde_json::Value;
#[async_trait]
pub trait ToolClient: Send {
    async fn call(&mut self, name: &str, args: Value) -> Result<Value>;
}
pub fn required<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    value[key]
        .as_str()
        .with_context(|| format!("missing {key}"))
}
pub fn objects(value: &Value) -> Vec<&Value> {
    let mut result = Vec::new();
    fn visit<'a>(v: &'a Value, result: &mut Vec<&'a Value>) {
        match v {
            Value::Object(map) => {
                result.push(v);
                for child in map.values() {
                    visit(child, result);
                }
            }
            Value::Array(list) => {
                for child in list {
                    visit(child, result);
                }
            }
            _ => {}
        }
    }
    visit(value, &mut result);
    result
}

/// Interpret a trusted host's reported raw MCP read; this does not verify provenance.
pub fn unpack(result: &Value) -> Result<Value> {
    anyhow::ensure!(
        result["isError"] != true && result.get("error").is_none(),
        "reported Jira read failed"
    );
    if let Some(value) = result
        .get("structuredContent")
        .filter(|value| !value.is_null())
    {
        return Ok(value.clone());
    }
    if let Some(blocks) = result["content"].as_array() {
        for block in blocks {
            if let Some(value) = block["text"]
                .as_str()
                .and_then(|text| serde_json::from_str(text).ok())
            {
                return Ok(value);
            }
        }
    }
    anyhow::bail!("host did not report a structured Jira readback")
}
