//! Datalair — In-memory CSV data viewer powered by Lithair
//!
//! Loads CSV files at startup, serves them through a professional datatable UI
//! with server-side filtering, sorting, and pagination.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::RwLock;

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct AppConfig {
    server: ServerConfig,
    dataset: Vec<DatasetConfig>,
}

#[derive(Debug, Deserialize)]
struct ServerConfig {
    host: String,
    port: u16,
}

#[derive(Debug, Clone, Deserialize)]
struct DatasetConfig {
    name: String,
    path: String,
    encoding: Option<String>,
    delimiter: Option<String>,
}

// ---------------------------------------------------------------------------
// In-memory dataset
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
struct Dataset {
    name: String,
    file_path: String,
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
    row_count: usize,
    // Metadata
    file_size_bytes: u64,
    memory_size_bytes: u64,
    file_modified: String,
    encoding_detected: String,
    delimiter_detected: String,
    load_duration_ms: u64,
    loaded_at: String,
}

#[derive(Debug, Serialize)]
struct DatasetMeta {
    name: String,
    file_path: String,
    columns: Vec<String>,
    row_count: usize,
    file_size_bytes: u64,
    memory_size_bytes: u64,
    file_modified: String,
    encoding_detected: String,
    delimiter_detected: String,
    load_duration_ms: u64,
    loaded_at: String,
}

#[derive(Debug, Serialize)]
struct GlobalStats {
    datasets: Vec<DatasetMeta>,
    total_datasets: usize,
    total_rows: usize,
    total_memory_bytes: u64,
    total_file_size_bytes: u64,
}

/// Shared state: all loaded datasets
type SharedState = Arc<RwLock<HashMap<String, Dataset>>>;

// ---------------------------------------------------------------------------
// CSV loading with auto-detection
// ---------------------------------------------------------------------------

fn detect_encoding(raw: &[u8]) -> &'static encoding_rs::Encoding {
    // BOM detection
    if raw.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return encoding_rs::UTF_8;
    }
    if raw.starts_with(&[0xFF, 0xFE]) || raw.starts_with(&[0xFE, 0xFF]) {
        return encoding_rs::UTF_16LE;
    }

    // Try UTF-8 first
    match std::str::from_utf8(raw) {
        Ok(_) => encoding_rs::UTF_8,
        Err(_) => encoding_rs::WINDOWS_1252,
    }
}

fn detect_delimiter(sample: &str) -> u8 {
    // Count occurrences of ; and , in the first few lines
    let first_lines: String = sample.lines().take(5).collect::<Vec<_>>().join("\n");
    let semicolons = first_lines.matches(';').count();
    let commas = first_lines.matches(',').count();

    if semicolons > commas {
        b';'
    } else {
        b','
    }
}

fn load_csv(config: &DatasetConfig) -> Result<Dataset> {
    let start_time = std::time::Instant::now();

    let raw_bytes = std::fs::read(&config.path)
        .with_context(|| format!("Cannot read file: {}", config.path))?;
    let file_size_bytes = raw_bytes.len() as u64;

    // File metadata
    let file_meta = std::fs::metadata(&config.path)
        .with_context(|| format!("Cannot read metadata: {}", config.path))?;
    let file_modified = file_meta
        .modified()
        .ok()
        .and_then(|t| {
            let duration = t.duration_since(std::time::UNIX_EPOCH).ok()?;
            let secs = duration.as_secs() as i64;
            let dt = chrono::DateTime::from_timestamp(secs, 0)?;
            Some(dt.format("%Y-%m-%d %H:%M:%S").to_string())
        })
        .unwrap_or_else(|| "unknown".to_string());

    // Encoding
    let encoding = match &config.encoding {
        Some(e) if e.eq_ignore_ascii_case("cp1252") || e.eq_ignore_ascii_case("windows-1252") => {
            encoding_rs::WINDOWS_1252
        }
        Some(e) if e.eq_ignore_ascii_case("utf-8") || e.eq_ignore_ascii_case("utf8") => {
            encoding_rs::UTF_8
        }
        Some(e) => anyhow::bail!("Unsupported encoding: {}", e),
        None => detect_encoding(&raw_bytes),
    };
    let encoding_name = encoding.name().to_string();

    let (decoded, _, had_errors) = encoding.decode(&raw_bytes);
    if had_errors {
        log::warn!(
            "Dataset '{}': encoding errors detected, some characters may be replaced",
            config.name
        );
    }
    let text = decoded.into_owned();

    // Delimiter
    let delimiter = match &config.delimiter {
        Some(d) if d == ";" => b';',
        Some(d) if d == "," => b',',
        Some(d) if d == "\t" || d.eq_ignore_ascii_case("tab") => b'\t',
        Some(d) => anyhow::bail!("Unsupported delimiter: {}", d),
        None => detect_delimiter(&text),
    };
    let delimiter_name = match delimiter {
        b';' => ";".to_string(),
        b',' => ",".to_string(),
        b'\t' => "tab".to_string(),
        other => format!("{}", other as char),
    };

    log::info!(
        "Loading '{}' from {} (encoding: {}, delimiter: '{}')",
        config.name,
        config.path,
        encoding_name,
        delimiter as char
    );

    // Parse CSV
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .flexible(true)
        .has_headers(true)
        .from_reader(text.as_bytes());

    let columns: Vec<String> = reader
        .headers()
        .context("No CSV headers found")?
        .iter()
        .map(|h| h.trim().to_string())
        .collect();

    let mut rows = Vec::new();
    for result in reader.records() {
        let record = result.context("Error reading CSV row")?;
        let row: Vec<String> = record.iter().map(|field| field.trim().to_string()).collect();
        // Pad or truncate to match column count
        let mut padded = row;
        padded.resize(columns.len(), String::new());
        rows.push(padded);
    }

    let row_count = rows.len();
    let load_duration_ms = start_time.elapsed().as_millis() as u64;

    // Compute in-memory size (strings + vec overhead)
    let memory_size_bytes: u64 = columns.iter().map(|c| c.len() as u64).sum::<u64>()
        + rows
            .iter()
            .map(|row| {
                row.iter().map(|cell| cell.len() as u64 + 24).sum::<u64>() // 24 = String struct overhead
                    + 24 // Vec<String> overhead
            })
            .sum::<u64>()
        + 24; // outer Vec overhead

    let loaded_at = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();

    log::info!(
        "Dataset '{}': {} columns, {} rows loaded in {}ms (disk: {}, mem: {})",
        config.name,
        columns.len(),
        row_count,
        load_duration_ms,
        format_bytes(file_size_bytes),
        format_bytes(memory_size_bytes)
    );

    Ok(Dataset {
        name: config.name.clone(),
        file_path: config.path.clone(),
        columns,
        rows,
        row_count,
        file_size_bytes,
        memory_size_bytes,
        file_modified,
        encoding_detected: encoding_name,
        delimiter_detected: delimiter_name,
        load_duration_ms,
        loaded_at,
    })
}

fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    const GB: u64 = 1024 * MB;
    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

// ---------------------------------------------------------------------------
// Query parameters
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct QueryParams {
    page: Option<usize>,
    limit: Option<usize>,
    sort: Option<String>,
    order: Option<String>,
    search: Option<String>,
    // Per-column filters: filter_<column>=<value>
    #[serde(flatten)]
    filters: HashMap<String, String>,
}

fn parse_query_string(query: &str) -> QueryParams {
    let mut page = None;
    let mut limit = None;
    let mut sort = None;
    let mut order = None;
    let mut search = None;
    let mut filters = HashMap::new();

    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let mut parts = pair.splitn(2, '=');
        let key = parts.next().unwrap_or("");
        let value = parts
            .next()
            .unwrap_or("")
            .replace('+', " ");
        let value = urldecode(&value);

        match key {
            "page" => page = value.parse().ok(),
            "limit" => limit = value.parse().ok(),
            "sort" => sort = Some(value),
            "order" => order = Some(value),
            "search" => search = Some(value),
            k if k.starts_with("filter_") => {
                if let Some(col) = k.strip_prefix("filter_") {
                    if !value.is_empty() {
                        filters.insert(col.to_string(), value);
                    }
                }
            }
            _ => {}
        }
    }

    QueryParams {
        page,
        limit,
        sort,
        order,
        search,
        filters,
    }
}

fn urldecode(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut chars = s.bytes();
    while let Some(b) = chars.next() {
        if b == b'%' {
            let hi = chars.next().unwrap_or(b'0');
            let lo = chars.next().unwrap_or(b'0');
            let hex = [hi, lo];
            if let Ok(s) = std::str::from_utf8(&hex) {
                if let Ok(byte) = u8::from_str_radix(s, 16) {
                    result.push(byte as char);
                    continue;
                }
            }
            result.push('%');
            result.push(hi as char);
            result.push(lo as char);
        } else {
            result.push(b as char);
        }
    }
    result
}

// ---------------------------------------------------------------------------
// Query engine
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct QueryResponse {
    dataset: String,
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
    total: usize,
    page: usize,
    limit: usize,
    total_pages: usize,
    filtered: usize,
}

fn query_dataset(dataset: &Dataset, params: &QueryParams) -> QueryResponse {
    let page = params.page.unwrap_or(1).max(1);
    let limit = params.limit.unwrap_or(50).clamp(1, 10000);

    // Apply global search (any column contains the search term)
    let mut filtered_rows: Vec<&Vec<String>> = dataset
        .rows
        .iter()
        .filter(|row| {
            // Global search
            if let Some(ref search) = params.search {
                let search_lower = search.to_lowercase();
                if !row.iter().any(|cell| cell.to_lowercase().contains(&search_lower)) {
                    return false;
                }
            }
            // Per-column filters
            for (col_name, filter_value) in &params.filters {
                if let Some(col_idx) = dataset.columns.iter().position(|c| c == col_name) {
                    let filter_lower = filter_value.to_lowercase();
                    if let Some(cell) = row.get(col_idx) {
                        if !cell.to_lowercase().contains(&filter_lower) {
                            return false;
                        }
                    }
                }
            }
            true
        })
        .collect();

    let filtered_count = filtered_rows.len();

    // Sort
    if let Some(ref sort_col) = params.sort {
        if let Some(col_idx) = dataset.columns.iter().position(|c| c == sort_col) {
            let desc = params
                .order
                .as_deref()
                .map(|o| o.eq_ignore_ascii_case("desc"))
                .unwrap_or(false);

            filtered_rows.sort_by(|a, b| {
                let va = a.get(col_idx).map(|s| s.as_str()).unwrap_or("");
                let vb = b.get(col_idx).map(|s| s.as_str()).unwrap_or("");

                // Try numeric comparison first
                let cmp = match (va.parse::<f64>(), vb.parse::<f64>()) {
                    (Ok(na), Ok(nb)) => na.partial_cmp(&nb).unwrap_or(std::cmp::Ordering::Equal),
                    _ => va.to_lowercase().cmp(&vb.to_lowercase()),
                };
                if desc {
                    cmp.reverse()
                } else {
                    cmp
                }
            });
        }
    }

    // Paginate
    let total_pages = (filtered_count + limit - 1) / limit.max(1);
    let start = (page - 1) * limit;
    let page_rows: Vec<Vec<String>> = filtered_rows
        .into_iter()
        .skip(start)
        .take(limit)
        .cloned()
        .collect();

    QueryResponse {
        dataset: dataset.name.clone(),
        columns: dataset.columns.clone(),
        rows: page_rows,
        total: dataset.row_count,
        page,
        limit,
        total_pages,
        filtered: filtered_count,
    }
}

// ---------------------------------------------------------------------------
// HTTP helpers
// ---------------------------------------------------------------------------

fn json_response(status: u16, body: &impl Serialize) -> Result<hyper::Response<http_body_util::Full<bytes::Bytes>>> {
    let json = serde_json::to_string(body)?;
    Ok(hyper::Response::builder()
        .status(status)
        .header("Content-Type", "application/json")
        .header("Access-Control-Allow-Origin", "*")
        .body(http_body_util::Full::new(bytes::Bytes::from(json)))?)
}

fn error_response(status: u16, msg: &str) -> Result<hyper::Response<http_body_util::Full<bytes::Bytes>>> {
    let body = serde_json::json!({ "error": msg });
    json_response(status, &body)
}

// ---------------------------------------------------------------------------
// Main
// ---------------------------------------------------------------------------

#[tokio::main]
async fn main() -> Result<()> {
    // Init logging
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    // Load config
    let config_path = std::env::args().nth(1).unwrap_or_else(|| "config.toml".to_string());
    let config_str = std::fs::read_to_string(&config_path)
        .with_context(|| format!("Cannot read config file: {}", config_path))?;
    let config: AppConfig =
        toml::from_str(&config_str).with_context(|| "Invalid config.toml format")?;

    log::info!("Datalair starting — {} dataset(s) configured", config.dataset.len());

    // Load all datasets
    let mut datasets = HashMap::new();
    for ds_config in &config.dataset {
        match load_csv(ds_config) {
            Ok(dataset) => {
                datasets.insert(ds_config.name.clone(), dataset);
            }
            Err(e) => {
                log::error!("Failed to load dataset '{}': {}", ds_config.name, e);
            }
        }
    }

    let state: SharedState = Arc::new(RwLock::new(datasets));
    let dataset_configs: Arc<Vec<DatasetConfig>> = Arc::new(config.dataset.clone());

    // Build server
    let mut server = lithair_core::app::LithairServer::new()
        .with_port(config.server.port)
        .with_host(&config.server.host)
        .with_cors(true)
        .with_logging_config(lithair_core::logging::LoggingConfig::development())
        .with_frontend("frontend");

    // GET /api/datasets — list all datasets with global stats
    let state_list = state.clone();
    server = server.with_route(http::Method::GET, "/api/datasets", move |_req| {
        let st = state_list.clone();
        Box::pin(async move {
            let datasets = st.read().await;
            let metas: Vec<DatasetMeta> = datasets
                .values()
                .map(|d| DatasetMeta {
                    name: d.name.clone(),
                    file_path: d.file_path.clone(),
                    columns: d.columns.clone(),
                    row_count: d.row_count,
                    file_size_bytes: d.file_size_bytes,
                    memory_size_bytes: d.memory_size_bytes,
                    file_modified: d.file_modified.clone(),
                    encoding_detected: d.encoding_detected.clone(),
                    delimiter_detected: d.delimiter_detected.clone(),
                    load_duration_ms: d.load_duration_ms,
                    loaded_at: d.loaded_at.clone(),
                })
                .collect();
            let stats = GlobalStats {
                total_datasets: metas.len(),
                total_rows: metas.iter().map(|m| m.row_count).sum(),
                total_memory_bytes: metas.iter().map(|m| m.memory_size_bytes).sum(),
                total_file_size_bytes: metas.iter().map(|m| m.file_size_bytes).sum(),
                datasets: metas,
            };
            json_response(200, &stats)
        })
    });

    // GET /api/datasets/* — query a specific dataset
    let state_query = state.clone();
    server = server.with_route(http::Method::GET, "/api/datasets/*", move |req| {
        let st = state_query.clone();
        Box::pin(async move {
            let path = req.uri().path().to_string();
            let name = path
                .strip_prefix("/api/datasets/")
                .unwrap_or("")
                .split('/')
                .next()
                .unwrap_or("");

            if name.is_empty() {
                return error_response(400, "Missing dataset name");
            }

            // Check for reload path
            if path.ends_with("/reload") {
                return error_response(405, "Use POST for reload");
            }

            let datasets = st.read().await;
            match datasets.get(name) {
                Some(dataset) => {
                    let query = req.uri().query().unwrap_or("");
                    let params = parse_query_string(query);
                    let response = query_dataset(dataset, &params);
                    json_response(200, &response)
                }
                None => error_response(404, &format!("Dataset '{}' not found", name)),
            }
        })
    });

    // POST /api/datasets/*/reload — reload a dataset from disk
    let state_reload = state.clone();
    let configs_reload = dataset_configs.clone();
    server = server.with_route(http::Method::POST, "/api/datasets/*", move |req| {
        let st = state_reload.clone();
        let cfgs = configs_reload.clone();
        Box::pin(async move {
            let path = req.uri().path().to_string();
            let name = path
                .strip_prefix("/api/datasets/")
                .unwrap_or("")
                .trim_end_matches("/reload")
                .split('/')
                .next()
                .unwrap_or("");

            if name.is_empty() {
                return error_response(400, "Missing dataset name");
            }

            // Find the config for this dataset
            let ds_config = cfgs.iter().find(|c| c.name == name);
            match ds_config {
                Some(cfg) => match load_csv(cfg) {
                    Ok(dataset) => {
                        let row_count = dataset.row_count;
                        let col_count = dataset.columns.len();
                        st.write().await.insert(name.to_string(), dataset);
                        log::info!("Dataset '{}' reloaded: {} rows, {} columns", name, row_count, col_count);
                        json_response(
                            200,
                            &serde_json::json!({
                                "status": "reloaded",
                                "dataset": name,
                                "rows": row_count,
                                "columns": col_count
                            }),
                        )
                    }
                    Err(e) => error_response(500, &format!("Reload failed: {}", e)),
                },
                None => error_response(404, &format!("Dataset '{}' not configured", name)),
            }
        })
    });

    log::info!(
        "Datalair ready at http://{}:{}",
        config.server.host,
        config.server.port
    );

    server.serve().await?;
    Ok(())
}
