# Progress log — 0.1.0-alpha.37
Date: 2026-12-29 WIB. Alpha.1–36 remain separate checkpoints.

## Implemented
- Restricted `ternscript ssg FILE -o NEW_DIR`: compiler builds real native trusted TernScript data renderer with conservative in-memory effect policy. No ambient filesystem/process input, network, database, tasks or UI even if granted. Child private compiler-temp cwd, cleared environment, null stdin/stderr, bounded 64KiB stdout incl newline read through nonblocking pipe, 10s execution deadline, kill/reap on failure. No shell, unbounded collection or arbitrary untrusted-code sandbox claims.
- Entire strict duplicate-free JSON page document validated before output, exact known keys,1..16 distinct safe lowercase ASCII slugs incl index, bounded UTF-8 titles/headings/paragraphs and control characters. No author markup, CSS or arbitrary URL input; escaped text in title/headings/content, validated relative links, deterministic nav home first then sorted, constant responsive CSS and fixed no-script/no-external-load meta CSP. Native compile/generate, static delivery no app runtime.
- New private output directory; exclusive fixed HTML and CSS filenames, no existing outputs/source/symlink overwrites, no publication, no recursive deletion on partial I/O failure.
- Actual static-site example uses Text concat and JSON quote to build generated document, literal hostile-looking HTML displayed as data. Not dynamic SSR, hydration or a public static host.
- All earlier compiler/runtime/full-stack scaffold/graceful shutdown and benchmark evidence remain separate.

## Stable-release blockers
Generalized types/heap/lifetimes/MIR, broader standard library, native Windows/macOS/ARM and wider browser/mobile tests, dynamic SSR/hydration/router, general async/public production networking/multiuser authorization/quotas/CPU isolation, remote DB/registry/signing, remote CI/independent security review/representative72h soak. Stable1.0 not ready.

## Verification alpha.37
- Rustfmt/Clippy -D warnings,165 Rust tests; native pinned offline release PASS.
- 144 actual native SSG tests PASS twice release/dist: compiled dynamic Text/JSON example, byte-identical outputs across size/release and reordered pages, exact HTML escaping and CSP, private modes, invalid options/paths/dangling symlink/existing output, malformed duplicate/unknown/schema/traversal/size/control fields, cap/timeout/nonzero trap, no partial site on invalid document, refusal of otherwise-valid network/DB/process/FS/task-granted renderer. No general OS sandbox.
- All prior full regressions PASS first run including 100 scaffold,52 generated full-stack dev,251 graceful,289 worker,111 admission/fuel,86 FS,111 IO,464 native/Wasm JSON,27 forged JSON,150 native JSON,99 Todo,117 developer CLI,197 managed,55 TLS,95 auth,62 transaction,52 routes,18 Text API,31 WasmText+1500 UI,49 DBText,68 Text,48 HTTPText,22 nested wire,56 nested,15 numeric ABI,101 store,95 HTTP,36 Wasm,24 tasks,5 language,102 List+33 forged+75 ergonomics+67 typed+21 forged+1500 UI, typed List Option API,DB/full-stack/contracts/packages/LSP. 87 unsigned SBOM components, VSIX and dist checksum verification.
- Dist actual sandboxed Chrome for Testing159.0.8154.112/Playwright1.62.0 ran14 actual generated static website checks with JavaScript disabled: rendered computed Unicode heading, literal hostile string, no img/script node, ordinary Home/About navigation, active ARIA marker, CSP meta and CSS, 375px viewport fit, no source/Wasm exposure. No public network/SSR/hydration claim. Actual generated pages and CSS included under examples/static_site/generated.

