//! Reproducible frontend stress corpus. This is not a substitute for an
//! independent audit or long-running coverage-guided fuzzing.
use tern_compiler::{codegen, semantic, syntax};

struct Rng(u64);
impl Rng {
    fn index(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 as usize) % n
    }
}

const SEEDS: &[&str] = &[
    include_str!("../../examples/calculator.tern"),
    include_str!("../../examples/control.tern"),
    include_str!("../../examples/collections.tern"),
    include_str!("../../examples/ownership.tern"),
    include_str!("../../tests/language/variants.tern"),
    include_str!("../../tests/language/nested.tern"),
    "fn f(a:Int)->Int { if a < 0 { return -a } else { return a } }\nprint(f(-2))\n",
    "let α = 3\nprint(\"こんにちは 🌊 {α}\")\n",
];
const INSERT: &[&str] = &[
    "",
    "0",
    "9223372036854775808",
    "-",
    ".",
    ":",
    "=>",
    "..",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    "=",
    "?",
    "let ",
    "var ",
    "fn ",
    "return ",
    "match ",
    "None",
    "Some(",
    "borrow ",
    "move(",
    ",",
    "\"",
    "\\",
    "\n",
    "\r\n",
    "\t",
    "//",
    "α",
    "🌊",
    "\0",
    "\u{202e}",
    "\u{200d}",
    "<",
    ">",
    "true",
    "false",
];

#[test]
fn structured_frontend_mutation_corpus() {
    let mut rng = Rng(0x7ea9_102b_551f_24d3);
    let (mut parsed, mut typed, mut generated) = (0, 0, 0);
    for iter in 0..12000 {
        let input = SEEDS[rng.index(SEEDS.len())];
        let mut source = input.to_owned();
        if iter % 11 != 0 {
            for _ in 0..1 + rng.index(5) {
                let boundaries: Vec<usize> = source
                    .char_indices()
                    .map(|(i, _)| i)
                    .chain(std::iter::once(source.len()))
                    .collect();
                let start = rng.index(boundaries.len());
                let end = (start + rng.index(12)).min(boundaries.len() - 1);
                let replacement = INSERT[rng.index(INSERT.len())];
                source.replace_range(boundaries[start]..boundaries[end], replacement);
            }
        }
        let Ok(p) = syntax::parse(&source) else {
            continue;
        };
        parsed += 1;
        let Ok(analysis) = semantic::analyze(&p) else {
            continue;
        };
        typed += 1;
        // Cover native and Wasm lowering, including safe rejections.
        for wasm in [false, true] {
            if let Ok(ir) = codegen::generate_for(&p, &analysis, wasm) {
                generated += 1;
                assert_eq!(
                    ir,
                    codegen::generate_for(&p, &analysis, wasm).unwrap(),
                    "iteration {iter}"
                );
            }
        }
    }
    println!("12000 mutations: {parsed} parsed, {typed} typed, {generated} target IR builds (deterministic)");
    assert!(parsed >= 1000 && typed >= 500 && generated >= 1000);
}

#[test]
fn structured_depth_boundaries() {
    // Legal combinations of parser nesting and operator chains, deliberately
    // deeper than ordinary source; both native and Wasm frontend must return.
    for groups in [1, 2, 3, 8, 16, 25, 30, 32] {
        let mut s = String::from("1");
        for _ in 0..groups {
            s = format!("({s}{})", "+1".repeat(31));
        }
        eprintln!("groups={groups}: parse");
        let result = syntax::parse(&format!("print({s})"));
        if groups <= 3 {
            let p = result.unwrap();
            eprintln!("groups={groups}: analyze");
            let a = semantic::analyze(&p).unwrap();
            eprintln!("groups={groups}: native");
            assert!(codegen::generate_for(&p, &a, false).is_ok());
            eprintln!("groups={groups}: wasm");
            assert!(codegen::generate_for(&p, &a, true).is_ok());
        } else {
            assert!(result
                .unwrap_err()
                .message
                .contains("expression tree depth"));
        }
    }
    for s in [
        format!("print({}1{})", "(".repeat(60), ")".repeat(60)),
        format!("print({})", "1+".repeat(5000) + "1"),
        format!("let a=1\nprint(a{})", ".x".repeat(1000)),
        format!("{}print(1){}", "if true {\n".repeat(80), "\n}".repeat(80)),
    ] {
        eprintln!("malformed prefix {:?}", &s[..20.min(s.len())]);
        assert!(syntax::parse(&s).is_err());
    }
}

#[test]
fn nested_calls_and_blocks() {
    let s = format!(
        "fn f(x:Int)->Int=x+1\nprint({}1{})",
        "f(".repeat(40),
        ")".repeat(40)
    );
    eprintln!("nested calls: parse");
    let p = syntax::parse(&s).unwrap();
    eprintln!("nested calls: semantic");
    let a = semantic::analyze(&p).unwrap();
    eprintln!("nested calls: native");
    codegen::generate_for(&p, &a, false).unwrap();
    codegen::generate_for(&p, &a, true).unwrap();
    let s = format!("{}print(1){}", "if true {\n".repeat(40), "\n}".repeat(40));
    eprintln!("nested block: parse");
    let p = syntax::parse(&s).unwrap();
    eprintln!("nested block: semantic");
    let a = semantic::analyze(&p).unwrap();
    eprintln!("nested block: native");
    codegen::generate_for(&p, &a, false).unwrap();
    codegen::generate_for(&p, &a, true).unwrap();
}
