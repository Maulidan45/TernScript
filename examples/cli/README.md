# Native command-line applications (Linux)

Arguments are exact OS-provided UTF-8 strings, excluding the executable name.
The root project must permit process_args and the operator must independently
permit access. Pass values after `--` to the compiler's run command:

```sh
TERN_ALLOW_ARGS=1 ./dist/ternscript-linux-x86_64 run examples/cli/main.tern -- 'Halo Tern' '🌊' '--literal'
```

Expected output:
```text
Halo TernScript
🌊
--literal
```

Or build a native executable and invoke it directly:
```sh
./dist/ternscript-linux-x86_64 build examples/cli/main.tern -o ./tern-cli
TERN_ALLOW_ARGS=1 ./tern-cli 'Halo Tern' '🌊'
```

The separate stdin example reads a bounded stream to EOF, prints byte and
Unicode scalar counts, and replaces literal text. It requires an independent
stdin grant.
```sh
printf 'Halo Tern 🌊' | TERN_ALLOW_STDIN=1 ./dist/ternscript-linux-x86_64 run examples/cli/stdin/main.tern
```
No shell evaluation of app arguments takes place; arguments with spaces and
metacharacters remain literal. Argument access is up to 64 values, 16KiB per
value and 64KiB total. Stdin reads at most 64KiB, valid UTF-8 without NUL, and
waits for EOF (on a terminal, send EOF with Ctrl+D). This is not a time limit.
These APIs do not expose environment, process spawning, argv[0], files or
arbitrary raw memory.
