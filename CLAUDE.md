# CLAUDE.md

This file provides guidance to Claude Code when working with code in this repository.

## Project Overview

Datalair is an in-memory CSV data viewer powered by [Lithair](https://github.com/lithair/lithair). It loads CSV files at startup, stores them entirely in memory, and serves a professional datatable UI with server-side filtering, sorting, and pagination.

Philosophy: stop opening Excel to filter CSVs. Start the server, open `localhost:8080`, your data is ready.

## Project Structure

```
datalair/
├── Cargo.toml           # Dependencies (lithair-core, csv, encoding_rs, etc.)
├── config.toml          # Dataset configuration (paths, encoding, delimiter)
├── src/
│   └── main.rs          # All backend logic (config, CSV engine, API, server)
├── frontend/
│   └── index.html       # Single-page datatable UI (vanilla JS, dark theme)
└── data/                # CSV files (not committed)
```

## Common Commands

```bash
cargo build              # Debug build
cargo build --release    # Release build
cargo run                # Start server (reads config.toml)
cargo run -- path/to/custom-config.toml  # Custom config path
```

Server runs at `http://127.0.0.1:8080` by default (configurable in `config.toml`).

## Architecture

### Config (`config.toml`)

```toml
[server]
host = "127.0.0.1"
port = 8080

[[dataset]]
name = "my_data"
path = "data/my_file.csv"
# encoding = "cp1252"   # Optional: auto-detected (UTF-8 / CP1252)
# delimiter = ";"       # Optional: auto-detected (, / ;)
```

### Backend (single binary, `src/main.rs`)

- **CSV loading**: auto-detects encoding (UTF-8 vs CP1252 via `encoding_rs`) and delimiter (`,` vs `;`)
- **In-memory storage**: `Arc<RwLock<HashMap<String, Dataset>>>` — datasets stored as `Vec<Vec<String>>`
- **Query engine**: server-side filtering (case-insensitive "contains"), numeric-aware sorting, pagination
- **Hot reload**: POST to `/api/datasets/{name}/reload` reloads from disk without restart

### API Endpoints

| Method | Path | Description |
|--------|------|-------------|
| `GET` | `/api/datasets` | List all loaded datasets with metadata |
| `GET` | `/api/datasets/{name}?page=1&limit=50&sort=col&order=asc&search=term&filter_col=val` | Query dataset |
| `POST` | `/api/datasets/{name}/reload` | Reload dataset from disk |

### Frontend (`frontend/index.html`)

Single HTML file served via Lithair's SCC2 frontend engine. Vanilla JS, no build step. DataTables-inspired dark theme with:
- Dataset selector
- Per-column filters
- Clickable column sort (numeric-aware)
- Global search
- Pagination with configurable page size
- Keyboard shortcuts: `Ctrl+F` (focus search), `Escape` (clear)

## Coding Conventions

- Uses `lithair-core` via path dependency (will switch to crates.io version for release)
- `log` crate for all logging, `env_logger` for initialization
- All data types use `serde` derive for JSON serialization
- Custom routes use Lithair's `with_route(Method, path, handler)` builder
- Frontend uses Lithair's `with_frontend(dir)` for SCC2 in-memory serving
- No `unwrap()` on fallible operations — use `context()` / `with_context()` from `anyhow`
