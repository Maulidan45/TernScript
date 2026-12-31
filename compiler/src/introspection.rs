use crate::{json_string as q, semantic::Analysis, syntax::*};
fn span(s: Span) -> String {
    format!(
        "{{\"source\":{},\"line\":{},\"column\":{},\"offset\":{}}}",
        s.source, s.line, s.col, s.offset
    )
}
fn ty(t: Option<Ty>) -> String {
    t.map(|t| q(&t.name())).unwrap_or("null".into())
}
fn expr(e: &Expr) -> String {
    use ExprKind::*;
    let k = match &e.kind {
        Int(x) => format!("\"kind\":\"Int\",\"value\":{x}"),
        Float(x) => format!("\"kind\":\"Float\",\"value\":{x}"),
        Bool(x) => format!("\"kind\":\"Bool\",\"value\":{x}"),
        Str(x) => format!("\"kind\":\"String\",\"value\":{}", q(x)),
        Name(x) => format!("\"kind\":\"Name\",\"name\":{}", q(x)),
        Unary(op, a) => format!(
            "\"kind\":\"Unary\",\"operator\":{},\"operand\":{}",
            q(op),
            expr(a)
        ),
        Binary(op, a, b) => format!(
            "\"kind\":\"Binary\",\"operator\":{},\"left\":{},\"right\":{}",
            q(op),
            expr(a),
            expr(b)
        ),
        Array(es) => format!(
            "\"kind\":\"Array\",\"elements\":[{}]",
            es.iter().map(expr).collect::<Vec<_>>().join(",")
        ),
        Index(a, i) => format!(
            "\"kind\":\"Index\",\"array\":{},\"index\":{}",
            expr(a),
            expr(i)
        ),
        Record(n, fs) => format!(
            "\"kind\":\"Record\",\"name\":{},\"fields\":[{}]",
            q(n),
            fs.iter()
                .map(|(n, e)| format!("{{\"name\":{},\"value\":{}}}", q(n), expr(e)))
                .collect::<Vec<_>>()
                .join(",")
        ),
        Field(a, f) => format!(
            "\"kind\":\"Field\",\"record\":{},\"name\":{}",
            expr(a),
            q(f)
        ),
        Call(n, args) => format!(
            "\"kind\":\"Call\",\"name\":{},\"arguments\":[{}]",
            q(n),
            args.iter().map(expr).collect::<Vec<_>>().join(",")
        ),
    };
    format!("{{\"id\":{},\"span\":{},{k}}}", e.id, span(e.s))
}
fn block(b: &[Stmt]) -> String {
    format!("[{}]", b.iter().map(stmt).collect::<Vec<_>>().join(","))
}
fn stmt(st: &Stmt) -> String {
    use StmtKind::*;
    let k = match &st.kind {
        AwaitRecv(n,m,t,e)=>format!("\"kind\":\"AwaitRecv\",\"name\":{},\"mutable\":{m},\"annotation\":{},\"expression\":{}",q(n),ty(*t),expr(e)),
        Borrow(n,a,m,b)=>format!("\"kind\":\"Borrow\",\"owner\":{},\"alias\":{},\"mutable\":{m},\"body\":{}",q(n),q(a),block(b)),
        Match(e,arms)=>format!("\"kind\":\"Match\",\"value\":{},\"arms\":[{}]",expr(e),arms.iter().map(|a|format!("{{\"variant\":{},\"binding\":{},\"body\":{}}}",q(&a.variant),a.binding.as_ref().map(|s|q(s)).unwrap_or("null".into()),block(&a.body))).collect::<Vec<_>>().join(",")),
        Let(n, m, c, t, e) => format!(
            "\"kind\":\"Binding\",\"name\":{},\"mutable\":{m},\"constant\":{c},\"annotation\":{},\"value\":{}",
            q(n),
            ty(*t),
            expr(e)
        ),
        Unpack(bindings,e)=>format!("\"kind\":\"Unpack\",\"fields\":[{}],\"value\":{}",bindings.iter().map(|(f,n)|format!("{{\"field\":{},\"binding\":{}}}",q(f),n.as_ref().map(|n|q(n)).unwrap_or("null".into()))).collect::<Vec<_>>().join(","),expr(e)),
        Assign(n, op, e) => format!(
            "\"kind\":\"Assign\",\"name\":{},\"operator\":{},\"value\":{}",
            q(n),
            q(op),
            expr(e)
        ),
        SetPlace(n,steps,e)=>format!("\"kind\":\"SetPlace\",\"name\":{},\"path\":[{}],\"value\":{}",q(n),steps.iter().map(|step|match step{PlaceStep::Field(f)=>format!("{{\"field\":{}}}",q(f)),PlaceStep::Index(i)=>format!("{{\"index\":{}}}",expr(i))}).collect::<Vec<_>>().join(","),expr(e)),
        SetIndex(n,i,e)=>format!("\"kind\":\"SetIndex\",\"name\":{},\"index\":{},\"value\":{}",q(n),expr(i),expr(e)),
        SetField(n,f,e)=>format!("\"kind\":\"SetField\",\"name\":{},\"field\":{},\"value\":{}",q(n),q(f),expr(e)),
        ForEach(n,a,b)=>format!("\"kind\":\"ForEach\",\"name\":{},\"array\":{},\"body\":{}",q(n),expr(a),block(b)),
        Expr(e) => format!("\"kind\":\"Expression\",\"expression\":{}", expr(e)),
        Await(e)=>format!("\"kind\":\"Await\",\"expression\":{}",expr(e)),
        Return(e) => format!(
            "\"kind\":\"Return\",\"value\":{}",
            e.as_ref().map(expr).unwrap_or("null".into())
        ),
        If(c, a, b) => format!(
            "\"kind\":\"If\",\"condition\":{},\"then\":{},\"else\":{}",
            expr(c),
            block(a),
            block(b)
        ),
        While(c, b) => format!(
            "\"kind\":\"While\",\"condition\":{},\"body\":{}",
            expr(c),
            block(b)
        ),
        For(n, a, b, body) => format!(
            "\"kind\":\"ForRange\",\"name\":{},\"start\":{},\"end\":{},\"body\":{}",
            q(n),
            expr(a),
            expr(b),
            block(body)
        ),
    };
    format!("{{\"span\":{},{k}}}", span(st.s))
}
pub fn ast(p: &Program) -> String {
    let f=p.functions.iter().map(|f|format!("{{\"kind\":\"Function\",\"name\":{},\"async\":{},\"span\":{},\"parameters\":[{}],\"return\":{},\"body\":{}}}",q(&f.name),f.asynchronous,span(f.s),f.params.iter().map(|(n,t)|format!("{{\"name\":{},\"annotation\":{}}}",q(n),ty(*t))).collect::<Vec<_>>().join(","),ty(f.ret),block(&f.body))).collect::<Vec<_>>().join(",");
    let records = p
        .records
        .iter()
        .map(|r| {
            format!(
                "{{\"id\":{},\"name\":{}{},\"fields\":[{}]}}",
                r.id,
                q(&r.name),
                if r.public { ",\"public\":true" } else { "" },
                r.fields
                    .iter()
                    .map(|(n, t)| format!("{{\"name\":{},\"type\":{}}}", q(n), q(&t.name())))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"schema\":1,\"sources\":[{}],\"dependencies\":[{}],\"records\":[{records}],\"functions\":[{f}],\"entry\":{}}}",
        p.sources.iter().map(|s|q(s)).collect::<Vec<_>>().join(","),p.dependencies.iter().map(|(a,b)|format!("{{\"from\":{},\"module\":{}}}",q(a),q(b))).collect::<Vec<_>>().join(","),block(&p.entry)
    )
}
pub fn symbols(p: &Program, a: &Analysis) -> String {
    let f=p.functions.iter().map(|f|{let sig=&a.funcs[&f.name];format!("{{\"name\":{},\"kind\":\"function\",\"span\":{},\"parameters\":[{}],\"return\":{}}}",q(&f.name),span(f.s),f.params.iter().zip(&sig.args).map(|((n,_),t)|format!("{{\"name\":{},\"type\":{}}}",q(n),q(&t.name()))).collect::<Vec<_>>().join(","),q(&sig.ret.name()))}).collect::<Vec<_>>().join(",");
    format!("{{\"schema\":1,\"symbols\":[{f}]}}")
}
