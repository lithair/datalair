# Datalair

In-memory CSV data viewer powered by [Lithair](https://github.com/lithair/lithair).

Load CSV files, browse and filter them instantly from your browser. No Excel, no database, no waiting.

## Quick Start

```bash
# Clone and build
git clone https://github.com/lithair/datalair.git
cd datalair
cargo build --release

# Configure your datasets
cat > config.toml << 'EOF'
[server]
host = "127.0.0.1"
port = 8080

[[dataset]]
name = "sales"
path = "/path/to/sales.csv"

[[dataset]]
name = "clients"
path = "/path/to/clients.csv"
EOF

# Run
cargo run --release
# Open http://127.0.0.1:8080
```

## Features

- **Instant loading** — CSV files loaded into memory at startup, zero disk I/O at query time
- **Auto-detection** — encoding (UTF-8, Windows-1252) and delimiter (`,`, `;`) detected automatically
- **Server-side filtering** — per-column text search, case-insensitive
- **Smart sorting** — numeric columns sorted numerically, text columns alphabetically
- **Pagination** — configurable page size (25, 50, 100, 250, 500 rows)
- **Global search** — search across all columns at once
- **Hot reload** — reload a dataset from disk without restarting the server
- **Keyboard shortcuts** — `Ctrl+F` to search, `Escape` to clear

## Configuration

All configuration lives in `config.toml`:

```toml
[server]
host = "127.0.0.1"    # Bind address
port = 8080            # Bind port

[[dataset]]
name = "my_data"       # Display name (used in URL: /api/datasets/my_data)
path = "data/file.csv" # Path to CSV file (absolute or relative)
# encoding = "cp1252"  # Optional: force encoding (default: auto-detect)
# delimiter = ";"      # Optional: force delimiter (default: auto-detect)
```

Add as many `[[dataset]]` entries as needed. Each file is loaded entirely into memory.

## API

```bash
# List datasets
curl http://localhost:8080/api/datasets

# Query with filtering, sorting, pagination
curl "http://localhost:8080/api/datasets/sales?filter_region=Europe&sort=amount&order=desc&page=1&limit=100"

# Reload a dataset from disk
curl -X POST http://localhost:8080/api/datasets/sales/reload
```

## Performance Testing

A script generates a ~100MB CSV file for stress-testing Datalair with realistic data:

```bash
python3 scripts/generate_test_csv.py
```

This creates `data/large_test.csv` (~600k rows, 13 columns). The file is git-ignored.
Add it to your `config.toml` to test:

```toml
[[dataset]]
name = "large_test"
path = "data/large_test.csv"
```

## Requirements

- Rust 1.75+
- No external runtime dependencies (single static binary)

## License

MIT
