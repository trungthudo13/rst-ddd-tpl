# Running the Item demo

[Architecture](../ARCHITECTURE.md) · [Logging](logging.md) · [Containers](containers.md)

Install Rust through rustup and native C/C++ build tools, including CMake and
pkg-config. Cargo uses [rust-toolchain.toml](../rust-toolchain.toml). HiQLite runs
inside the service; a separate database server is unnecessary.

Run from the repository root:

```bash
cp .env.tpl .env
LOGGING_PROVIDER=console cargo run --locked
```

The inline setting enables local console output. Omit it to use the OTLP logging
configuration in `.env`; see [logging](logging.md) for backend requirements.
HiQLite loads `.env` without overriding existing process environment variables.

## Configuration

[.env.tpl](../.env.tpl) defines a local single-node demo:

| Setting | Template value | Purpose |
| --- | --- | --- |
| `APP_ADDR` | `127.0.0.1:13000` | HTTP listener; code fallback is `0.0.0.0:13000` |
| `DEBUG` | `true` | Enable `/docs/swagger/` and `/docs/openapi.json`; disabled when unset |
| `HQL_NODE_ID` | `1` | HiQLite node identity |
| `HQL_NODES` | `1 127.0.0.1:18100 127.0.0.1:18200` | Node ID, Raft address, database API address |
| `HQL_LISTEN_ADDR_RAFT` / `HQL_LISTEN_ADDR_API` | `127.0.0.1` | Database listeners |
| `HQL_DATA_DIR` / `HQL_FILENAME_DB` | `.data` / `hiqlite.db` | Persistence location |
| `HQL_SECRET_RAFT` / `HQL_SECRET_API` | Demo values | Replace transport secrets for deployment |
| `HQL_LOG_SYNC` | `immediate_async` | Database log synchronization |

Migrations are embedded and applied before requests are accepted. `.env` and
`.data/` are Git-ignored; `Cargo.lock` is committed. Stop with Ctrl-C to drain
connections, close the database, and flush logging. `/api/health` reports process
liveness rather than database readiness.

## REST API

```bash
curl -sS http://127.0.0.1:13000/api/health
curl -sS -X POST http://127.0.0.1:13000/api/items \
  -H 'content-type: application/json' -d '{"title":"First item"}'
```

Copy the returned `id` into `ITEM_ID`:

```bash
ITEM_ID="paste-created-uuid-here"
curl -sS http://127.0.0.1:13000/api/items
curl -sS "http://127.0.0.1:13000/api/items/$ITEM_ID"
curl -sS -X PATCH "http://127.0.0.1:13000/api/items/$ITEM_ID" \
  -H 'content-type: application/json' -d '{"title":"Updated item"}'
curl -i -X DELETE "http://127.0.0.1:13000/api/items/$ITEM_ID"
```

| Operation | Success |
| --- | --- |
| `POST /api/items` | 201 with the created Item |
| `GET /api/items`, `GET /api/items/{id}` | 200 with Items or one Item |
| `PATCH /api/items/{id}` | 200 with the updated Item |
| `DELETE /api/items/{id}` | 204 |
| `POST /api/items/bulk-delete` with `{"ids":["<uuid>"]}` | 204; absent IDs ignored, empty list accepted |

A blank title or malformed UUID returns 400. Unknown UUIDs return 404 for
get/update/delete. Unexpected failures return a generic 500 without provider
details. Axum handles malformed JSON and missing fields through extractor responses.

With `DEBUG=true`, use `http://127.0.0.1:13000/docs/swagger/` for Swagger UI and
`http://127.0.0.1:13000/docs/openapi.json` for the document. OpenAPI specifies
`/api` as its server URL and keeps operation paths relative to it.
