//! Validated full-stack HTTP contracts and JSON Schema 2020-12 export.
//! Requests and responses are type-checked before any LLVM adapter is emitted.
use crate::{json_string as q, semantic::Sig, syntax::*, Error, Res};
use std::collections::{BTreeMap, HashMap};
#[derive(Debug, Clone)]
pub struct PendingContract {
    pub expression: usize,
    pub group: Option<usize>,
    pub authenticated: bool,
    pub principal: bool,
    pub tls: bool,
    pub handler: String,
    pub prefix: String,
    pub post: bool,
    pub text: bool,
    pub page: bool,
    pub hydrate: bool,
    pub port: Option<i64>,
    pub span: Span,
}
#[derive(Debug, Clone)]
pub struct Contract {
    pub site: PendingContract,
    pub request: Option<RecordDef>,
    pub response: Ty,
}
fn error(s: Span, m: &str) -> Error {
    Error::at("TERN-E0230", s, m)
}
fn record(records: &[RecordDef], id: usize) -> &RecordDef {
    records
        .iter()
        .find(|r| r.id == id)
        .expect("verified record id")
}
pub fn resolve(
    p: &Program,
    funcs: &HashMap<String, Sig>,
    sites: Vec<PendingContract>,
) -> Res<BTreeMap<usize, Contract>> {
    if sites.len() > 64 {
        return Err(error(Span::default(), "maximum 64 typed JSON route sites"));
    }
    let mut layouts = crate::layout::Layouts::new(&p.records)?;
    let mut nodes = 0usize;
    let mut out = BTreeMap::new();
    for site in sites {
        let sig = &funcs[&site.handler];
        let body_index = 1 + usize::from(site.principal);
        if site.hydrate && (!site.page || site.authenticated || site.tls || site.port.is_none()) {
            return Err(error(
                site.span,
                "hydration requires static plaintext loopback page route",
            ));
        }
        if site.page && (!site.text || site.post) {
            return Err(error(
                site.span,
                "SSR page handler must be synchronous fn(Int)->Text",
            ));
        }
        if site.text {
            if sig.ret != Ty::Text || (site.post && sig.args[body_index] != Ty::Text) {
                return Err(error(
                    site.span,
                    "owned JSON text handler must be fn(Int[, Text])->Text",
                ));
            }
            out.insert(
                site.expression,
                Contract {
                    site,
                    request: None,
                    response: Ty::Text,
                },
            );
            continue;
        }
        let valid = matches!(
            sig.ret,
            Ty::Int
                | Ty::Float
                | Ty::Bool
                | Ty::String
                | Ty::Record(_)
                | Ty::Array(..)
                | Ty::Option(_)
                | Ty::Result(..)
        );
        if !valid {
            return Err(error(
                site.span,
                "typed JSON handler must return a copyable scalar, record/array, Option or Result",
            ));
        }
        nodes += layouts.checked(sig.ret, site.span)?.nodes;
        if !crate::wire::unambiguous(sig.ret, &p.records) {
            return Err(error(
                site.span,
                "direct Option<Option<...>> is ambiguous in JSON; use a record or Result wrapper",
            ));
        }
        if nodes > 32768 {
            return Err(error(
                site.span,
                "total JSON response layout expansion exceeds 32768 nodes",
            ));
        }
        let request = if site.post {
            let Ty::Record(id) = sig.args[body_index] else {
                return Err(error(
                    site.span,
                    "POST body parameter must be a named record",
                ));
            };
            let record = record(&p.records, id);
            if !crate::wire::supported(Ty::Record(id), &p.records) {
                return Err(error(site.span,"POST body requires numeric/bool copyable values; incoming strings/owners require a separate lifetime design"));
            }
            let l = layouts.checked(Ty::Record(id), site.span)?;
            nodes += l.nodes;
            if nodes > 32768 || schema(Ty::Record(id), &p.records).len() > 65536 {
                return Err(error(
                    site.span,
                    "JSON request schema expansion exceeds budget",
                ));
            }
            Some(record.clone())
        } else {
            None
        };
        out.insert(
            site.expression,
            Contract {
                site,
                request,
                response: sig.ret,
            },
        );
    }
    Ok(out)
}
pub fn valid_prefix(s: &str) -> bool {
    s.len() <= 128
        && s.starts_with('/')
        && !s.ends_with('/')
        && s != "/health"
        && s.split('/').skip(1).all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~'))
        })
}
impl Contract {
    // Compiler-provided, tightly scoped runtime schema; no raw request pointers in TernScript.
    pub fn request_wire(&self, records: &[RecordDef]) -> Option<String> {
        if self.site.text && self.site.post {
            return Some(object(vec![("text".into(), schema(Ty::Text, records))]));
        }
        self.request
            .as_ref()
            .map(|r| schema(Ty::Record(r.id), records))
    }
}
fn object(fields: Vec<(String, String)>) -> String {
    format!("{{\"type\":\"object\",\"properties\":{{{}}},\"required\":[{}],\"additionalProperties\":false}}",
        fields.iter().map(|(k,v)|format!("{}:{v}",q(k))).collect::<Vec<_>>().join(","),
        fields.iter().map(|(k,_)|q(k)).collect::<Vec<_>>().join(","))
}
pub fn schema(t: Ty, records: &[RecordDef]) -> String {
    match t {
        Ty::Int=>"{\"type\":\"integer\",\"minimum\":-9223372036854775808,\"maximum\":9223372036854775807,\"x-tern-integer-bits\":64}".into(),
        Ty::Float=>"{\"type\":\"number\"}".into(),
        Ty::Bool=>"{\"type\":\"boolean\"}".into(),
        Ty::String | Ty::Text=>"{\"type\":\"string\"}".into(),
        Ty::Array(s,n)=>format!("{{\"type\":\"array\",\"items\":{},\"minItems\":{n},\"maxItems\":{n}}}",schema(s.ty(),records)),
        Ty::Record(id)=>object(record(records,id).fields.iter().map(|(n,t)|(n.clone(),schema(*t,records))).collect()),
        Ty::Option(t)=>format!("{{\"anyOf\":[{},{{\"type\":\"null\"}}]}}",schema(t.ty(),records)),
        Ty::Result(a,b)=>format!("{{\"oneOf\":[{},{}]}}",object(vec![("ok".into(),schema(a.ty(),records))]),object(vec![("err".into(),schema(b.ty(),records))])),
        _=>unreachable!("not a verified JSON value"),
    }
}
pub fn json(contracts: &BTreeMap<usize, Contract>, records: &[RecordDef]) -> String {
    let endpoints=contracts.values().map(|c| {
        let request=c.request_wire(records).unwrap_or("null".into());
        let tls=if c.site.tls {",\"transport\":\"https\""} else {""};
        let content=if c.site.hydrate {",\"contentType\":\"text/html\",\"hydration\":\"wasm\""} else if c.site.page {",\"contentType\":\"text/html\""} else {""};
        let auth=if c.site.authenticated {",\"authentication\":\"bearer\""} else {""};
        let authority=if c.site.principal {format!(",\"principal\":\"server\",\"scope\":{}",q(&format!("{}:{}",if c.site.post{"POST"}else{"GET"},c.site.prefix)))} else {String::new()};
        format!("{{\"expression\":{},\"method\":{},\"path\":{},\"port\":{},\"handler\":{},\"pathParameters\":{{\"id\":{{\"type\":\"integer\",\"minimum\":0,\"maximum\":9223372036854775807}}}},\"requestBody\":{},\"response\":{},\"status\":200{auth}{tls}{content}{authority}}}",c.site.expression,q(if c.site.post{"POST"}else{"GET"}),q(&format!("{}/{{id}}",c.site.prefix)),c.site.port.map(|x|x.to_string()).unwrap_or("null".into()),q(&c.site.handler),request,schema(c.response,records))
    }).collect::<Vec<_>>().join(",");
    format!("{{\"schemaVersion\":1,\"jsonSchemaDialect\":\"https://json-schema.org/draft/2020-12/schema\",\"endpoints\":[{endpoints}]}}")
}
