# TernScript editor extension

Independent TernScript publisher (`ternscript.ternscript`). Local, unpublished extension for VS Code-compatible editors. It provides the official Tern bird icon (no text) for `.tern` files, syntax highlighting, language configuration, full-document compiler diagnostics, basic keyword/function/module completion, typed hover, document symbols and formatting. No npm runtime dependencies or cloud API calls. In Restricted Mode, only declarative language features are available: the compiler-backed tooling does not start until workspace trust is granted.

## Install automatically with TernScript Setup

When running the updated native setup interactively, accept the optional editor integration prompt (default Yes). The installer uses the bundled VSIX, checks its SHA-256, discovers compatible installed editor CLIs, and verifies the installed extension version. Compiler installation remains successful if an editor is missing or unsupported. Unattended setup can explicitly opt in with `--editor-integration` or skip with `--no-editor-integration`. Restart the editor once.

The .tern icon automatically applies to each TernScript file after the extension is installed; not every file icon theme honors language default icons. No manual VSIX upload or per-project setup is necessary in a supported editor. See [editor integration](../../docs/editor-integration.md) in the source repository.

## Manual fallback

1. Download `ternscript-0.1.84.vsix`.
2. In VS Code, open the command palette (Ctrl+Shift+P on Windows/Linux, Cmd+Shift+P on macOS).
3. Choose **Extensions: Install from VSIX...** and select the downloaded file.
4. Reload the editor; open a .tern file. Use a file icon theme that respects language default icons (e.g. the standard Seti theme). Themes with their own explicit .tern mapping or disabled icons can override the language default.
5. For diagnostics, completion and formatting, install the TernScript compiler and set `ternscript.path` to the executable if not already on PATH. The icon and syntax grammar are declarative editor contributions. On Windows, use the native TernScript executable; WSL is not required for the icon.

The same .vsix is designed for VS Code-compatible editors that allow installation of VSIX extensions and implement the language/icon API. On a compatible Antigravity, Cursor, or Windsurf version, look for Install from VSIX in the Extensions panel. Individual editor builds and themes can differ. Other IDE platforms require their own integration.

The extension is not yet published to a marketplace. The compiler/runtime is unchanged by this icon-only extension update.

Status: manifest, icons, PNG content types, package, Node syntax and existing unchanged extension client checked. Actual editor GUI installation in each fork requires independent verification. LSP analyzes unsaved entry text and on-disk modules; no execution of TernScript programs on open.
