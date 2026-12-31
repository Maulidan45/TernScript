# Automatic TernScript editor integration

TernScript Setup can install the official bird file icon and language tooling in compatible editors without asking developers to find a VSIX manually. The compiler remains 1.0.0; the editor extension has its own version, 0.1.84, using the independent publisher `ternscript`. The editor extension ID is `ternscript.ternscript`.

## Once per developer machine

- Run the matching TernScript setup for your Windows or Linux platform.
- The interactive installer offers automatic installation in detected compatible editors. Accept (default Yes) or decline. The user controls this optional editor change; the installer never modifies editor settings or downloads a marketplace extension.
- Restart the editor after installation. Create or open any `.tern` file; the extension declares the language and its bird icon. Its light and dark variants use the approved mark without text.
- Noninteractive setup defaults to skipping this optional integration. Add `--editor-integration` to explicitly opt in or `--no-editor-integration` to skip. The installer can be rerun later if an editor is installed subsequently.

The bundled extension is checksum-verified. When a known older TernScript extension is present, the installer verifies the new extension before removing only that known old extension; other installed extensions are untouched. The integration queries installed extension versions and does not force overwrite or downgrade an existing newer version; it installs through the editor's own CLI, verifies the resulting version, and treats absent or unsupported editors as nonfatal. No account, API token, WSL or manual VSIX upload is necessary for the supported flow.

## Compatibility

Discovery targets VS Code, VS Code Insiders, VSCodium, Cursor, Windsurf and Antigravity when the installed editor exposes compatible `--list-extensions --show-versions` and `--install-extension` CLI options. Windows searches standard installation layouts including Antigravity IDE and its earlier Antigravity folder; Linux resolves known CLI names from absolute PATH directories. Custom or portable installation locations can require manual setup. The extension is not published to an extension marketplace.

For an existing Windows installation, the editor-only update executable includes the same VSIX and detects compatible editor CLIs. It verifies the new extension without installing, downloading, or modifying the compiler/toolchain. The website offers only the two platform setup packages.

In Restricted Mode, declarative syntax highlighting and language icons remain available; no compiler process starts until the developer grants workspace trust. Compiler-backed diagnostics, completion, formatting and related features require a trusted workspace.

Each editor and each active file icon theme decides whether it uses the contributed language icon. If icons are disabled or the theme overrides .tern, select a theme that supports language-default icons. An application with a different extension API needs a separate adapter; no language can force every editor to display its logo.

## Build and validation

Build the bundled extension using `python3 scripts/build_vsix.py`. The native setup packagers include the VSIX and its SHA-256. They optionally accept `--editor-vsix` to specify the exact verified extension file, otherwise build it from the source tree.

Local regression coverage includes CLI model checks of detection, idempotency and upgrades; package integrity tests, and end-to-end Linux setup using mock compatible editors. The Windows x64 installer was cross-built and its embedded payloads checked. Real native editor GUI installation, custom editor implementations and all third-party themes still require independent tests.
