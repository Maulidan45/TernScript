//! Frontend typed API sites. Host bindings are verified against an exported
//! backend contract by the root CLI before Wasm emission.
use crate::{semantic::Sig, syntax::*, Error, Res};
use std::collections::{BTreeMap, HashMap};
#[derive(Debug, Clone)]
pub struct Pending {
    pub id: usize,
    pub alias: String,
    pub post: bool,
    pub text: bool,
    pub body: Option<usize>,
    pub callback: String,
    pub span: Span,
}
#[derive(Debug, Clone)]
pub struct Site {
    pub site: Pending,
    pub request: Option<Ty>,
    pub response: Ty,
}
pub fn resolve(
    p: &Program,
    funcs: &HashMap<String, Sig>,
    expr: &[Ty],
    pending: Vec<Pending>,
) -> Res<BTreeMap<usize, Site>> {
    if pending.len() > 64 {
        return Err(Error::at(
            "TERN-E0250",
            Span::default(),
            "maximum 64 API call sites",
        ));
    }
    let mut out = BTreeMap::new();
    for site in pending {
        let request = site.body.map(|id| expr[id]);
        let response = funcs[&site.callback].args[1];
        if site.text {
            if response != Ty::Text
                || (site.post && !matches!(request, Some(Ty::Text | Ty::TextLoan(_))))
                || (!site.post && request.is_some())
            {
                return Err(Error::at(
                    "TERN-E0250",
                    site.span,
                    "Text API requires a named Text/loan and fn(Int,Text)->Unit callback",
                ));
            }
        } else if request
            .is_some_and(|t| !matches!(t, Ty::Record(_)) || !crate::wire::supported(t, &p.records))
            || !crate::wire::supported(response, &p.records)
        {
            return Err(Error::at(
                "TERN-E0250",
                site.span,
                "API requires numeric/bool copyable values; strings and owners remain unsupported",
            ));
        }
        out.insert(
            site.id,
            Site {
                site,
                request,
                response,
            },
        );
    }
    Ok(out)
}
