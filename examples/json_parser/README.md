# Native bounded JSON parser/query example (Linux)
The real native application reads operator-approved stdin, validates the whole
JSON document and extracts nested typed values. Launch from the TernScript root:

```sh
printf '%s' '{"user":{"name":"Halo 🌊","id":9223372036854775807},"active":true,"tags":["native","json"]}' |
  TERN_ALLOW_STDIN=1 ./dist/ternscript-linux-x86_64 run examples/json_parser/main.tern
```

Output:
```text
"Halo 🌊"
9223372036854775807
true
2
```

JSON parsing itself is pure, does not require external permissions and can
consume an ordinary named Text owner or lexical loan; this example grants
stdin input separately. Bounded input64KiB, unique keys everywhere, depth32,
8192 values, 128 fields/object, 1024 elements/array. Queries validate the
whole document on each call, use a bounded JSON Pointer path and return exact
signed Int, finite Float, Bool, or independent Text. This is not a persistent
generic Json type or a complete serialization framework.
