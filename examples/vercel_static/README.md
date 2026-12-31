# TernScript static Vercel deployment preview

The public/ directory is prebuilt with the TernScript 0.1.0-alpha.59 SSG
plus the verified standalone WebAssembly playground. No Node.js, Rust,
LLVM, database or server required by end users. The root is a static
HTML/CSS example; /about.html is its second page; /playground.html runs
the constrained browser compiler preview locally.

Vercel: import this folder as a project, choose Other framework, leave
install/build commands blank, set the output directory to public.
vercel.json specifies these settings and basic response headers.
No live deployment, Vercel account, or paid service has been used here.

The backend-native TernWeb currently binds loopback only with exact
manifest and runtime permission grants. Do not open it publicly by
bypassing the permission mechanism. Vercel Container Runtime (beta)
requires a separate verified server adapter and remote persistent DB.

Reference: https://vercel.com/docs/builds/configure-a-build and
https://vercel.com/docs/project-configuration/vercel-json

From the TernScript project root on Linux, create a new bundle:

    ternscript ssg examples/static_site/main.tern -o examples/vercel_static/public
    cp dist/ternscript-playground.html examples/vercel_static/public/playground.html

Copy project LICENSE and the Rust toolchain license notices to
public/licenses before public redistribution. Do not overwrite existing
SSG output; regenerate into a new directory on subsequent builds.
