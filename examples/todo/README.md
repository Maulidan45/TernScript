# TernScript Tasks — full-stack Todo and dashboard

A real native TernWeb backend and persistent TernDB, with application logic
written in TernScript on both sides. The compiled WebAssembly frontend uses
generated typed contracts and a local same-origin development proxy. The only
authored JS is startup glue that instantiates the Wasm host and contract client.

## Start locally on Linux

From the extracted TernScript root:

```sh
store="$(mktemp -d)"
chmod 700 "$store"
TERN_ALLOW_LISTEN=127.0.0.1:8110 \
TERN_ALLOW_DB_STORE=todos TERN_DB_STORE_DIR="$store" \
  ./dist/ternscript-linux-x86_64 dev examples/todo --port 8111
```

Open **http://127.0.0.1:8111/** on the same machine. Select any of eight
numbered slots, type a short title, save, load, update, complete, reopen or
delete. Dashboard counts and slot states come from the actual database.
Changes persist across a stop/restart using the same private store directory.
The title input is deliberately separate from the loaded title display.
Click Refresh after a cancelled or failed request; cancellation is local
and does not roll back a server commit.

The backend is bound to 127.0.0.1 only, with a fixed limit of 1000 accepted
connections and 30s idle expiration. Restart the dev command when the
listener exits. This is a bounded eight-slot, single-local-operator example,
**not** a multiuser public Todo service, not limitless CRUD, and not an
authenticated production deployment. Use only synthetic/private data.

## Contract and validation

| Method | Path | Exact body | Response |
|---|---|---|---|
| POST | /todo/{id} | `{"text":"title"}` | JSON string of saved title |
| GET | /todo/{id} | none | JSON string of existing title or empty |
| GET | /state/{id} | none | 0 missing, 1 pending, 2 complete; -1 invalid id |
| POST | /state/{id} | `{"action":1}` | 1 complete, 2 reopen, 3 delete as input; response current state (0/1/2), or -1 invalid input |
| GET | /summary/0 | none | exact record: total, pending, completed, states: Array<Int,8> |

IDs 1..8 are meaningful task slots. The summary route uses id 0; other ids
return counts -1 and all empty states. Save requires nonempty title, at most
512 UTF-8 bytes, no CR/LF; the runtime forbids NUL in Text. Semantic refusal
returns an empty JSON string or -1 respectively without changing the DB.
The strict generated schema rejects ambiguous/malformed body or bad path
before dispatch (400); unsupported methods and routes use transport
errors. Saving an existing title preserves its completion status.
All SQL parameters are prepared. Dashboard derives eight exact states on
the original serialized app thread and counts them, not a mock data array.

Regenerate the client contract after deliberate server edits:

```sh
./dist/ternscript-linux-x86_64 contracts examples/todo/server.tern > examples/todo/ui/contracts.json
```

## Verification

```sh
python3 tests/test_todo.py
TERN_CHROME_HEADLESS=/path/to/chrome-headless-shell python3 tests/test_todo_browser.py
```

First command runs native API, durable restart, and actual Wasm through the
real dev proxy with simulated DOM. The optional browser suite uses a
sandbox-enabled trusted Chrome for Testing headless shell and Playwright
1.62.0, synthetic local fixture copies, private SQLite store and real DOM.
The browser runtime is not bundled. Screenshot, if generated, depicts
synthetic tasks only.
