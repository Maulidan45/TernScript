//! Verify the frontend types against a root-granted backend contract snapshot.
use crate::manifest::Manifest;
use serde_json::{json, Value};
use std::{fs, path::Path};
use tern_compiler::{
    contracts,
    semantic::Analysis,
    syntax::{Program, Span},
    wire, Error, Res,
};
fn err(s: Span, m: impl Into<String>) -> Error {
    Error::at("TERN-E0250", s, m)
}
fn schema(t: tern_compiler::syntax::Ty, p: &Program) -> Value {
    serde_json::from_str(&contracts::schema(t, &p.records)).expect("compiler schema JSON")
}
pub fn bind(root: &Path, m: &Manifest, p: &Program, a: &mut Analysis) -> Res<()> {
    if !a.api {
        return Ok(());
    }
    let mut entries = Vec::new();
    let has_text = a.api_sites.values().any(|site| site.site.text);
    for site in a.api_sites.values() {
        let s = site.site.span;
        let grant = m
            .api_contracts
            .get(&site.site.alias)
            .ok_or_else(|| err(s, "API alias not granted in root manifest"))?;
        let file = root.join(&grant.file);
        let meta = fs::symlink_metadata(&file).map_err(|_| err(s, "contract file unavailable"))?;
        if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > 65536 {
            return Err(err(
                s,
                "contract must be a regular project-local JSON file <=64KiB",
            ));
        }
        let raw = fs::read(&file).map_err(|_| err(s, "cannot read contract file"))?;
        if raw.len() > 65536 {
            return Err(err(s, "contract exceeds limit"));
        }
        let contract: Value =
            serde_json::from_slice(&raw).map_err(|_| err(s, "invalid exported contract JSON"))?;
        if contract["schemaVersion"] != 1 {
            return Err(err(s, "unsupported schema version"));
        }
        let endpoint = contract["endpoints"]
            .as_array()
            .and_then(|v| v.get(grant.endpoint))
            .ok_or_else(|| err(s, "contract endpoint not found"))?;
        if endpoint
            .get("contentType")
            .is_some_and(|value| value != "application/json")
        {
            return Err(err(
                s,
                "HTML or non-JSON contracts cannot be granted to a Wasm JSON client",
            ));
        }
        if endpoint.get("authentication").is_some() {
            return Err(err(s,"operator bearer endpoint cannot be granted directly to Wasm; use an explicitly authorized server-side gateway"));
        }
        if let Some(transport) = endpoint.get("transport") {
            if transport != "https" {
                return Err(err(s, "unsupported contract transport"));
            }
        }
        let method = if site.site.post { "POST" } else { "GET" };
        if endpoint["method"] != method || endpoint["status"] != 200 {
            return Err(err(s, "API method/status does not match backend contract"));
        }
        let prefix = endpoint["path"]
            .as_str()
            .and_then(|p| p.strip_suffix("/{id}"))
            .filter(|p| contracts::valid_prefix(p))
            .ok_or_else(|| err(s, "invalid contract route"))?;
        let path = format!("{prefix}/{{id}}");
        if endpoint["pathParameters"]["id"]
            != json!({"type":"integer","minimum":0,"maximum":9223372036854775807i64})
        {
            return Err(err(s, "invalid path id contract"));
        }
        let request = if site.site.text {
            if site.site.post {
                json!({"type":"object","properties":{"text":{"type":"string"}},"required":["text"],"additionalProperties":false})
            } else {
                Value::Null
            }
        } else {
            site.request.map(|t| schema(t, p)).unwrap_or(Value::Null)
        };
        let response = schema(site.response, p);
        if endpoint["requestBody"] != request || endpoint["response"] != response {
            return Err(err(s,"frontend record/scalar types do not exactly match backend request/response schemas"));
        }
        let (request_words, response_words) = if site.site.text {
            (0, 0)
        } else {
            (
                site.request
                    .map(|t| wire::count(t, &p.records, s))
                    .transpose()?
                    .unwrap_or(0),
                wire::count(site.response, &p.records, s)?,
            )
        };
        let mut entry = json!({"site":site.site.id,"alias":site.site.alias,"endpoint":{"method":method,"path":path,"status":200,"requestBody":request,"response":response,"pathParameters":endpoint["pathParameters"]},"requestWords":request_words,"responseWords":response_words});
        if endpoint.get("transport").is_some() {
            entry["endpoint"]["transport"] = json!("https");
        }
        if has_text {
            entry["transport"] = json!(if site.site.text { "text" } else { "words" });
        }
        entries.push(entry);
    }
    let result = json!({"schemaVersion":if has_text {3} else {2},"sites":entries}).to_string();
    if result.len() > 65536 {
        return Err(err(
            Span::default(),
            "embedded frontend contract metadata exceeds 64KiB",
        ));
    }
    a.api_metadata = Some(result);
    Ok(())
}
