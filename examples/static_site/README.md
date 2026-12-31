# Static site example (alpha.37)
Actual TernScript native render program constructs a bounded JSON page
document using owned Text, concatenation and JSON quoting.
The static generator validates all pages and renders escaped HTML/CSS.

```sh
ternscript ssg examples/static_site/main.tern -o my_site
```

Open my_site/index.html, or preview that output folder using a trusted
local static-file server. Home and About are ordinary HTML links.
No JavaScript, Wasm runtime, native backend or database is required
when reading the generated pages. Only static HTML and CSS are written.
The generator requires a new output directory; it never overwrites an
existing folder or source.

The hostile-looking sample text is intentionally literal, not HTML.
Only trusted renderer source should be run; generation is bounded,
not an OS sandbox. No network/public deployment is performed.

The checked-in `generated/` folder is actual output from the bundled
alpha.37 compiler, included as a preview. Generate into a different
new directory to test reproducibility.
