# TernScript alpha editor extension

Local, unpublished VS Code extension with syntax highlighting, full-document compiler diagnostics, basic keyword/function/module completion, typed hover, document symbols and safe formatting. Uses the bundled TernScript stdio LSP executable, not an LLM or network service. No npm runtime dependencies.

Install the local VSIX with Extensions: Install from VSIX. In a verified Linux x86-64 environment, install the compiler and LLVM 19, then set ternscript.path to its executable. On Windows use VS Code Remote WSL with the compiler installed inside Linux; a native Windows compiler is not verified. Open a folder containing .tern files and ternscript.toml. Unregistered local VSIX only; not published to the Marketplace.

Status: alpha. LSP protocol tested over stdio; extension source syntax and package checked. Actual VS Code GUI extension-host execution is not yet verified. Diagnostics report first compiler error; unsaved entry text is analyzed while imported modules remain on disk. No code execution on open.
