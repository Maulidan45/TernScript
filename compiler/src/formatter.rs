//! Token-preserving line formatter. No token rewriting or newline insertion.
//! Strings and comments retain their exact source spelling. The complete
//! lexer stream is compared before returning the candidate.
use crate::{
    syntax::{lex, Span, Token},
    Error, Res,
};
fn comment_start(line: &str) -> usize {
    let mut it = line.char_indices().peekable();
    let mut string = false;
    while let Some((i, c)) = it.next() {
        if string {
            if c == '\\' {
                it.next();
            } else if c == '"' {
                string = false;
            }
        } else if c == '"' {
            string = true;
        } else if c == '/' && it.peek().is_some_and(|(_, d)| *d == '/') {
            return i;
        }
    }
    line.len()
}
fn tokens(src: &str) -> Res<Vec<Token>> {
    Ok(lex(src)?.into_iter().map(|t| t.k).collect())
}
fn format_error() -> Error {
    Error::at(
        "TERN-E0501",
        Span::default(),
        "formatter could not preserve token stream; source unchanged",
    )
}
fn value(k: &Token) -> bool {
    matches!(
        k,
        Token::Int(_) | Token::Float(_) | Token::Str(_) | Token::Id(_)
    ) || matches!(k,Token::Sym(s) if [")","]"].contains(&s.as_str()))
}
fn sym(k: &Token, v: &str) -> bool {
    matches!(k,Token::Sym(s) if s==v)
}
fn word(k: &Token) -> Option<&str> {
    if let Token::Id(s) = k {
        Some(s)
    } else {
        None
    }
}
fn raw_line(code: &str) -> Res<Vec<(Token, String)>> {
    let ts = lex(code)?;
    let mut out = Vec::new();
    for pair in ts.windows(2) {
        let a = &pair[0];
        if matches!(a.k, Token::Newline | Token::Eof) {
            continue;
        }
        let start = a.s.offset;
        let end = pair[1].s.offset;
        out.push((
            a.k.clone(),
            code[start..end].trim_end_matches([' ', '\t', '\r']).into(),
        ));
    }
    Ok(out)
}
fn candidate(src: &str, space: bool) -> Res<String> {
    let mut out = String::with_capacity(src.len());
    let mut depth = 0i32;
    let mut generic = 0i32;
    for part in src.split_inclusive('\n') {
        let (line, ending) = if let Some(s) = part.strip_suffix("\r\n") {
            (s, "\r\n")
        } else if let Some(s) = part.strip_suffix('\n') {
            (s, "\n")
        } else {
            (part, "")
        };
        let at = comment_start(line);
        let (code, comment) = line.split_at(at);
        let ts = raw_line(code)?;
        if ts.is_empty() && comment.is_empty() {
            out.push_str(ending);
            continue;
        }
        let leading = ts
            .iter()
            .take_while(|(k, _)| matches!(k,Token::Sym(s) if ["}",")","]"].contains(&s.as_str())))
            .count() as i32;
        let indent = (depth - leading).max(0) as usize;
        out.push_str(&" ".repeat(indent.min(64) * 4));
        if !space {
            out.push_str(code.trim());
        } else {
            let mut prev: Option<&Token> = None;
            let mut prev_generic_open = false;
            for (k, raw) in &ts {
                let open = sym(k, "<")
                    && prev
                        .and_then(word)
                        .is_some_and(|p| ["Array", "Option", "Result", "Owned"].contains(&p));
                let close = sym(k, ">") && generic > 0;
                let add = prev.is_some_and(|p| {
                    if open || close || prev_generic_open {
                        return false;
                    }
                    if matches!(k,Token::Sym(s) if [",",":",")","]",".",".."].contains(&s.as_str()))
                    {
                        return false;
                    }
                    if matches!(p,Token::Sym(s) if ["(","[",".","..","!"].contains(&s.as_str())) {
                        return false;
                    }
                    if sym(k, "(")
                        && word(p).is_some_and(|n| {
                            !["if", "while", "for", "match", "return", "await"].contains(&n)
                        })
                    {
                        return false;
                    }
                    if sym(k, "[")
                        && value(p)
                        && !word(p).is_some_and(|n| ["return", "in", "await"].contains(&n))
                    {
                        return false;
                    }
                    true
                });
                if add {
                    out.push(' ');
                }
                out.push_str(raw);
                if open {
                    generic += 1;
                }
                if close {
                    generic -= 1;
                }
                prev_generic_open = open;
                prev = Some(k);
            }
        }
        if !comment.is_empty() {
            if !ts.is_empty() {
                out.push_str("  ");
            }
            out.push_str(comment);
        }
        for (k, _) in &ts {
            if matches!(k,Token::Sym(s) if ["{","(","["].contains(&s.as_str())) {
                depth = (depth + 1).min(128);
            }
            if matches!(k,Token::Sym(s) if ["}",")","]"].contains(&s.as_str())) {
                depth = (depth - 1).max(0);
            }
        }
        out.push_str(ending);
    }
    Ok(out)
}
pub fn format(src: &str) -> Res<String> {
    let before = tokens(src)?;
    let pretty = candidate(src, true)?;
    if tokens(&pretty).is_ok_and(|ts| ts == before) {
        // Enforce idempotence: deterministic formatter is stable after one pass.
        let second = candidate(&pretty, true)?;
        if pretty == second {
            return Ok(pretty);
        }
    }
    let safe = candidate(src, false)?;
    if tokens(&safe).is_ok_and(|ts| ts == before) {
        return Ok(safe);
    }
    Err(format_error())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact() {
        let src = "fn f(x:Int)->Int{\n//  keep me  \nreturn x+1 // hi\n}\nprint(f(2))\n";
        let out = format(src).unwrap();
        assert_eq!(
            out,
            "fn f(x: Int) -> Int {\n    //  keep me  \n    return x + 1  // hi\n}\nprint(f(2))\n"
        );
        assert_eq!(format(&out).unwrap(), out);
    }
    #[test]
    fn strings_and_comments() {
        let src = "print( \"https://x // {a} \\\"q\\\" \" ) // comment\r\n//  last";
        let out = format(src).unwrap();
        assert!(out.contains("\"https://x // {a} \\\"q\\\" \""));
        assert!(out.ends_with("//  last"));
        assert_eq!(tokens(src).unwrap(), tokens(&out).unwrap());
    }
    #[test]
    fn generic_and_operator() {
        let src = "let a:Array<Int,3> = [1,2,3]\nprint(1<2&&2>=1)\nfor i in 0..3{print(a[i])}\n";
        let out = format(src).unwrap();
        assert_eq!(tokens(src).unwrap(), tokens(&out).unwrap());
        assert_eq!(format(&out).unwrap(), out);
    }
    #[test]
    fn bad_token() {
        assert!(format("print(\"unterminated").is_err());
    }
}
