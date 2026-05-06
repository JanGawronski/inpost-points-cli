mod api;
mod cache;
mod cli;
mod config;

use anyhow::{Context, Result, anyhow};
use clap::Parser;
use serde_json::{Value, json};
use std::process;

use crate::api::ApiClient;
use crate::cache::CacheStore;
use crate::cli::{
    CacheSubcommand, Cli, Commands, ConfigSetArgs, ConfigSubcommand, PointsGetArgs, PointsListArgs,
    PointsSubcommand,
};
use crate::config::{AppConfig, MapLinkVendor};

const MAX_PER_PAGE: u64 = 500;

#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("Error: {err:#}");
        process::exit(1);
    }
}

async fn run() -> Result<()> {
    let cli = Cli::parse();
    let mut config = AppConfig::load_or_default()?;
    config.apply_overrides(&cli);

    match cli.command {
        Commands::Points { command } => handle_points(command, &config, cli.no_cache).await,
        Commands::Config { command } => handle_config(command, config),
        Commands::Cache { command } => handle_cache(command, &config),
    }
}

async fn handle_points(
    cmd: PointsSubcommand,
    config: &AppConfig,
    global_no_cache: bool,
) -> Result<()> {
    let cache_dir = AppConfig::cache_dir_path()?;
    let api = ApiClient::new(config.clone(), cache_dir)?;

    match cmd {
        PointsSubcommand::List(args) => list_points(&api, config, args, global_no_cache).await,
        PointsSubcommand::Get(args) => get_point(&api, config, args, global_no_cache).await,
    }
}

async fn list_points(
    api: &ApiClient,
    config: &AppConfig,
    args: PointsListArgs,
    global_no_cache: bool,
) -> Result<()> {
    let use_cache = !(global_no_cache || args.no_cache);
    let mut query = args.query.to_query_pairs();

    let value = if args.all_pages {
        fetch_all_pages(api, &mut query, use_cache).await?
    } else {
        let requested = args.results.unwrap_or(config.default_results);
        if requested == 0 {
            return Err(anyhow!("results must be greater than 0"));
        }
        fetch_points_up_to(api, &mut query, use_cache, requested).await?
    };

    if args.json {
        print_json(&value)
    } else if args.all_info {
        print_points_list_all_info(&value)
    } else {
        print_points_list_minimal(&value, args.show_functions, config.map_link_vendor)
    }
}

async fn get_point(
    api: &ApiClient,
    config: &AppConfig,
    args: PointsGetArgs,
    global_no_cache: bool,
) -> Result<()> {
    let use_cache = !(global_no_cache || args.no_cache);
    let mut query = args.query.to_query_pairs();
    upsert_query_param(&mut query, "name", args.name.clone());

    let value = fetch_points(api, &query, use_cache).await?;
    if args.raw_collection {
        if args.json {
            return print_json(&value);
        }
        if args.all_info {
            return print_points_list_all_info(&value);
        }
        return print_points_list_minimal(&value, args.show_functions, config.map_link_vendor);
    }

    let first_item = value
        .get("items")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .cloned()
        .ok_or_else(|| anyhow!("Point '{}' not found", args.name))?;

    if args.json {
        print_json(&first_item)
    } else if args.all_info {
        print_point_all_info(&first_item);
        Ok(())
    } else {
        print_point_minimal(
            &first_item,
            args.show_functions,
            None,
            config.map_link_vendor,
        );
        Ok(())
    }
}

async fn fetch_points(
    api: &ApiClient,
    query: &[(String, String)],
    use_cache: bool,
) -> Result<Value> {
    let body = api.get_points(query, use_cache).await?;
    let value: Value = serde_json::from_str(&body).context("Cannot parse API JSON response")?;
    Ok(value)
}

async fn fetch_all_pages(
    api: &ApiClient,
    query: &mut Vec<(String, String)>,
    use_cache: bool,
) -> Result<Value> {
    let mut first_page = fetch_points(api, query, use_cache).await?;
    let total_pages = first_page
        .get("total_pages")
        .and_then(Value::as_u64)
        .unwrap_or(1);
    let start_page = first_page.get("page").and_then(Value::as_u64).unwrap_or(1);
    let total_available = first_page.get("count").and_then(Value::as_u64).unwrap_or(0);

    let mut all_items = first_page
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    if total_pages > start_page {
        for page in (start_page + 1)..=total_pages {
            upsert_query_param(query, "page", page.to_string());
            let page_value = fetch_points(api, query, use_cache).await?;
            if let Some(items) = page_value.get("items").and_then(Value::as_array) {
                all_items.extend(items.clone());
            }
        }
    }

    first_page["items"] = Value::Array(all_items.clone());
    first_page["count"] = json!(all_items.len());
    first_page["page"] = json!(1);
    first_page["per_page"] = json!(all_items.len());
    first_page["total_pages"] = json!(1);

    if first_page.get("meta").is_none() {
        first_page["meta"] = json!({});
    }
    if let Some(meta) = first_page.get_mut("meta").and_then(Value::as_object_mut) {
        meta.insert("aggregated".to_string(), json!(true));
        meta.insert("aggregated_pages".to_string(), json!(total_pages));
        meta.insert("total_available".to_string(), json!(total_available));
    }

    Ok(first_page)
}

async fn fetch_points_up_to(
    api: &ApiClient,
    query: &mut Vec<(String, String)>,
    use_cache: bool,
    requested: u64,
) -> Result<Value> {
    let start_page = query_param_u64(query, "page").unwrap_or(1);
    let per_page = query_param_u64(query, "per_page")
        .unwrap_or(requested.min(MAX_PER_PAGE))
        .max(1)
        .min(MAX_PER_PAGE);

    upsert_query_param(query, "per_page", per_page.to_string());

    let mut current_page = start_page;
    let mut collected: Vec<Value> = Vec::new();
    let mut base: Option<Value> = None;
    let mut total_available: Option<u64> = None;
    let mut fetched_pages = 0_u64;

    loop {
        upsert_query_param(query, "page", current_page.to_string());
        let page_value = fetch_points(api, query, use_cache).await?;
        fetched_pages += 1;

        if base.is_none() {
            total_available = page_value.get("count").and_then(Value::as_u64);
            base = Some(page_value.clone());
        }

        let total_pages = page_value
            .get("total_pages")
            .and_then(Value::as_u64)
            .unwrap_or(current_page);

        let items = page_value
            .get("items")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        if items.is_empty() {
            break;
        }
        collected.extend(items);

        if collected.len() as u64 >= requested || current_page >= total_pages {
            break;
        }
        current_page += 1;
    }

    collected.truncate(requested as usize);
    let mut result = base.ok_or_else(|| anyhow!("Cannot build response from API pages"))?;
    result["items"] = Value::Array(collected.clone());
    result["count"] = json!(collected.len());
    result["page"] = json!(1);
    result["per_page"] = json!(collected.len());
    result["total_pages"] = json!(1);

    if result.get("meta").is_none() {
        result["meta"] = json!({});
    }
    if let Some(meta) = result.get_mut("meta").and_then(Value::as_object_mut) {
        meta.insert("requested_results".to_string(), json!(requested));
        meta.insert("returned_results".to_string(), json!(collected.len()));
        meta.insert("fetched_pages".to_string(), json!(fetched_pages));
        if let Some(total_available) = total_available {
            meta.insert("total_available".to_string(), json!(total_available));
        }
    }

    Ok(result)
}

fn handle_config(cmd: ConfigSubcommand, mut config: AppConfig) -> Result<()> {
    match cmd {
        ConfigSubcommand::Init { force } => {
            let path = AppConfig::config_file_path()?;
            if path.exists() && !force {
                return Err(anyhow!(
                    "Config already exists at {} (use --force to overwrite)",
                    path.display()
                ));
            }
            let path = config.save()?;
            println!("{}", path.display());
            Ok(())
        }
        ConfigSubcommand::Show => {
            let rendered = serde_json::to_value(config.redacted())?;
            println!("{}", serde_json::to_string_pretty(&rendered)?);
            Ok(())
        }
        ConfigSubcommand::Path => {
            println!("{}", AppConfig::config_file_path()?.display());
            Ok(())
        }
        ConfigSubcommand::Set(args) => set_config_values(&mut config, args),
    }
}

fn set_config_values(config: &mut AppConfig, args: ConfigSetArgs) -> Result<()> {
    let mut changed = false;

    if let Some(endpoint) = args.points_endpoint {
        config.points_endpoint = endpoint;
        changed = true;
    }
    if let Some(token) = args.token {
        config.token = Some(token);
        changed = true;
    }
    if let Some(timeout) = args.timeout_secs {
        config.timeout_secs = timeout;
        changed = true;
    }
    if let Some(ttl) = args.cache_ttl_secs {
        config.cache_ttl_secs = ttl;
        changed = true;
    }
    if let Some(enabled) = args.cache_enabled {
        config.cache_enabled = enabled;
        changed = true;
    }
    if let Some(default_results) = args.default_results {
        if default_results == 0 {
            return Err(anyhow!("default-results must be greater than 0"));
        }
        config.default_results = default_results;
        changed = true;
    }
    if let Some(vendor) = args.location_link_vendor {
        config.map_link_vendor = vendor.into();
        changed = true;
    }
    if let Some(header) = args.auth_header {
        config.auth_header = header;
        changed = true;
    }
    if let Some(prefix) = args.auth_prefix {
        config.auth_prefix = prefix;
        changed = true;
    }

    if !changed {
        return Err(anyhow!(
            "No values passed. Use flags like --points-endpoint, --default-results, --location-link-vendor or --cache-ttl-secs"
        ));
    }

    let path = config.save()?;
    println!("{}", path.display());
    Ok(())
}

fn handle_cache(cmd: CacheSubcommand, config: &AppConfig) -> Result<()> {
    let store = CacheStore::new(AppConfig::cache_dir_path()?);

    match cmd {
        CacheSubcommand::Stats => {
            let stats = store.stats()?;
            let rendered = serde_json::to_string_pretty(&stats)?;
            println!("{rendered}");
            Ok(())
        }
        CacheSubcommand::Clear => {
            let removed = store.clear()?;
            println!("{removed}");
            Ok(())
        }
        CacheSubcommand::Prune { ttl_secs } => {
            let ttl = ttl_secs.unwrap_or(config.cache_ttl_secs);
            let removed = store.prune(ttl)?;
            println!("{removed}");
            Ok(())
        }
    }
}

fn print_json(value: &Value) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

fn print_points_list_minimal(
    collection: &Value,
    show_functions: bool,
    map_link_vendor: MapLinkVendor,
) -> Result<()> {
    let items = collection
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("Invalid response: missing items array"))?;

    let returned = items.len();
    let requested = collection
        .get("meta")
        .and_then(|v| v.get("requested_results"))
        .and_then(Value::as_u64);
    let total_available = collection
        .get("meta")
        .and_then(|v| v.get("total_available"))
        .and_then(Value::as_u64)
        .or_else(|| collection.get("count").and_then(Value::as_u64));

    match (requested, total_available) {
        (Some(req), Some(avail)) => {
            println!("Showing {returned}/{req} points (available: {avail})")
        }
        (None, Some(avail)) => println!("Showing {returned} points (available: {avail})"),
        _ => println!("Showing {returned} points"),
    }
    println!();

    for (idx, item) in items.iter().enumerate() {
        print_point_minimal(item, show_functions, Some(idx + 1), map_link_vendor);
        if idx + 1 < items.len() {
            println!();
        }
    }

    Ok(())
}

fn print_points_list_all_info(collection: &Value) -> Result<()> {
    let items = collection
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("Invalid response: missing items array"))?;

    for (idx, item) in items.iter().enumerate() {
        print_point_all_info(item);
        if idx + 1 < items.len() {
            println!();
        }
    }
    Ok(())
}

fn print_point_minimal(
    point: &Value,
    show_functions: bool,
    index: Option<usize>,
    map_link_vendor: MapLinkVendor,
) {
    let name = string_field(point, "name").unwrap_or("unknown");
    let prefix = index.map_or(String::new(), |idx| format!("{idx:>3}. "));
    println!("{prefix}{name}");

    let address = format_address(point);
    println!("  address: {}", address.unwrap_or_else(|| "-".to_string()));

    let location_description = string_field(point, "location_description").unwrap_or("-");
    println!("  location_description: {location_description}");

    let location_type = string_field(point, "location_type").unwrap_or("-");
    println!("  location_type: {location_type}");

    let latitude = nested_number_field(point, &["location", "latitude"]);
    let longitude = nested_number_field(point, &["location", "longitude"]);
    match (latitude, longitude) {
        (Some(lat), Some(lon)) => {
            println!("  coordinates: {lat},{lon}");
            println!(
                "  location_link: {}",
                location_link(map_link_vendor, lat, lon)
            );
        }
        _ => {
            println!("  coordinates: -");
            println!("  location_link: -");
        }
    }

    if show_functions {
        let functions = array_join(item_field(point, "functions"));
        println!("  functions: {functions}");
    }
}

fn print_point_all_info(point: &Value) {
    let title = string_field(point, "name").unwrap_or("unknown");
    println!("{title}");
    println!("{}", "=".repeat(title.len()));
    print_human_tree(point, 0);
}

fn print_human_tree(value: &Value, indent: usize) {
    match value {
        Value::Object(obj) => {
            let mut keys = obj.keys().collect::<Vec<_>>();
            keys.sort_unstable();
            for key in keys {
                let Some(val) = obj.get(key) else { continue };
                if val.is_null() {
                    continue;
                }
                let pad = " ".repeat(indent);
                match val {
                    Value::Object(_) | Value::Array(_) => {
                        println!("{pad}{key}:");
                        print_human_tree(val, indent + 2);
                    }
                    _ => println!("{pad}{key}: {}", scalar_to_string(val)),
                }
            }
        }
        Value::Array(items) => {
            if items.is_empty() {
                println!("{}[]", " ".repeat(indent));
                return;
            }
            if items.iter().all(is_scalar) {
                let joined = items
                    .iter()
                    .map(scalar_to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                println!("{}{}", " ".repeat(indent), joined);
                return;
            }
            for (idx, item) in items.iter().enumerate() {
                let pad = " ".repeat(indent);
                match item {
                    Value::Object(_) | Value::Array(_) => {
                        println!("{pad}- [{idx}]");
                        print_human_tree(item, indent + 2);
                    }
                    _ => println!("{pad}- {}", scalar_to_string(item)),
                }
            }
        }
        _ => println!("{}{}", " ".repeat(indent), scalar_to_string(value)),
    }
}

fn is_scalar(value: &Value) -> bool {
    matches!(
        value,
        Value::String(_) | Value::Number(_) | Value::Bool(_) | Value::Null
    )
}

fn scalar_to_string(value: &Value) -> String {
    match value {
        Value::String(v) => v.to_string(),
        Value::Number(v) => v.to_string(),
        Value::Bool(v) => v.to_string(),
        Value::Null => "null".to_string(),
        _ => value.to_string(),
    }
}

fn string_field<'a>(obj: &'a Value, key: &str) -> Option<&'a str> {
    obj.get(key).and_then(Value::as_str)
}

fn item_field<'a>(obj: &'a Value, key: &str) -> Option<&'a Value> {
    obj.get(key)
}

fn nested_string_field<'a>(obj: &'a Value, path: &[&str]) -> Option<&'a str> {
    let mut cursor = obj;
    for key in path {
        cursor = cursor.get(*key)?;
    }
    cursor.as_str()
}

fn nested_number_field(obj: &Value, path: &[&str]) -> Option<f64> {
    let mut cursor = obj;
    for key in path {
        cursor = cursor.get(*key)?;
    }
    cursor.as_f64()
}

fn format_address(point: &Value) -> Option<String> {
    let line1 = nested_string_field(point, &["address", "line1"]);
    let line2 = nested_string_field(point, &["address", "line2"]);
    match (line1, line2) {
        (Some(a), Some(b)) if !a.is_empty() && !b.is_empty() => Some(format!("{a}, {b}")),
        (Some(a), _) if !a.is_empty() => Some(a.to_string()),
        (_, Some(b)) if !b.is_empty() => Some(b.to_string()),
        _ => None,
    }
}

fn location_link(vendor: MapLinkVendor, lat: f64, lon: f64) -> String {
    match vendor {
        MapLinkVendor::Google => {
            format!("https://www.google.com/maps/search/?api=1&query={lat},{lon}")
        }
        MapLinkVendor::Openstreetmap => {
            format!("https://www.openstreetmap.org/?mlat={lat}&mlon={lon}#map=16/{lat}/{lon}")
        }
        MapLinkVendor::Apple => format!("https://maps.apple.com/?q={lat},{lon}"),
        MapLinkVendor::Bing => format!("https://www.bing.com/maps?cp={lat}~{lon}&lvl=16"),
    }
}

fn array_join(value: Option<&Value>) -> String {
    match value.and_then(Value::as_array) {
        Some(arr) if !arr.is_empty() => arr
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", "),
        _ => "-".to_string(),
    }
}

fn query_param_u64(query: &[(String, String)], key: &str) -> Option<u64> {
    query.iter().find_map(|(k, v)| {
        if k == key {
            v.parse::<u64>().ok()
        } else {
            None
        }
    })
}

fn upsert_query_param(query: &mut Vec<(String, String)>, key: &str, value: String) {
    if let Some(pair) = query.iter_mut().find(|(name, _)| name == key) {
        pair.1 = value;
    } else {
        query.push((key.to_string(), value));
    }
}
