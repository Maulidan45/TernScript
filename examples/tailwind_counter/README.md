# TernScript + Tailwind CSS

Native static HTML/CSS shell and a genuinely compiled TernScript Wasm
frontend. Example:

```tern
use std.ui
fn tambah() {
    ui.set_state("counter", ui.read_state("counter") + 1)
}
ui.create("root", "button", "increment", "Tambah")
ui.set_classes("increment", "bg-blue-600 text-white px-4 py-2 rounded-lg")
ui.state_int("counter", 0)
ui.on_click("increment", tambah)
```

The complete main.tern also creates a card and reactive counter. Tailwind
4.3.5 is a **build-time** tool. The shipped style.css is the actual
minified generated output, not a manually imitated stylesheet. No CDN,
Tailwind script, npm or Node runtime is required by the browser. The
TernScript Wasm host still bootstraps the application as normal.

From the project root on Linux (e.g. WSL; native Windows toolchain not
certified yet):

```sh
ternscript build examples/tailwind_counter/main.tern --target wasm --profile size -o examples/tailwind_counter/app.wasm
python3 -m http.server 8090 --bind 127.0.0.1 --directory examples/tailwind_counter
```

Open http://127.0.0.1:8090/ locally. This simplest local preview is not
a production HTTP server; serve only HTML/CSS/JS/Wasm assets in production,
not project source. The example includes the matching tern-host.mjs.

## Change classes and rebuild CSS

Use the official Tailwind standalone CLI v4.3.5, verified against the
GitHub release asset digest for Linux x64 glibc:
`e47695cee3f0d90623a91f3939b08bdee610eb5ad99340adff9d4145b284d6cc`.
Official download:
https://github.com/tailwindlabs/tailwindcss/releases/tag/v4.3.5
GitHub asset metadata:
https://api.github.com/repos/tailwindlabs/tailwindcss/releases/tags/v4.3.5
The large standalone build tool is not included in the TernScript
distribution or the deployment assets. The alternative official npm CLI
is described at https://tailwindcss.com/docs/installation/tailwind-cli.

```sh
cd examples/tailwind_counter
/path/to/tailwindcss-linux-x64 -i input.css -o style.css --minify
```

input.css uses source(none) and explicit @source directives for index.html
and main.tern, so Tailwind extracts literal utilities from TernScript
without needing a custom plugin. See
https://tailwindcss.com/docs/detecting-classes-in-source-files.
Exact generated style.css SHA-256:
`a41236e54e19c4c3489385e47633fdf9566b23688cd2a937668518ab4ebc3940`.
The Tailwind MIT notice is in TAILWIND-LICENSE.txt.

## Class API and limits
- ui.set_classes(id, classes) replaces the element's class attribute only.
  Both parameters must be literals; classes may be empty to clear.
- IDs use ordinary bounded ASCII UI IDs. A class list is at most 512
  ASCII bytes, 32 unique tokens, max 64 bytes each, separated by one
  space. Utility modifiers like sm:, hover:, focus-visible:, fractions
  and negative classes are supported. Arbitrary bracket values,
  quotes, control characters, URLs, CSS strings and selectors are denied
  through this API. Static author-controlled HTML/CSS is separate.
- Literal alternatives in event callbacks are supported. Host independently
  validates forged Wasm, applies only within granted root and validates
  before mutating. It cannot set other attributes or inject raw HTML.
  Authored CSS must still be trusted. No general CSS sandbox is claimed.
- Created UI nodes and handlers are disposed on instance teardown.
  Class changes on preexisting authored nodes are not automatically
  rolled back, just like text updates.
- Actual browser tests use strict same-origin CSP, no inline script/style,
  responsive padding, button hover, class change and reactive count,
  plus real page teardown. See tests/test_tailwind_browser.py.
