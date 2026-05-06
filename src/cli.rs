use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum LocationLinkVendorArg {
    Google,
    Openstreetmap,
    Apple,
    Bing,
}

#[derive(Debug, Parser)]
#[command(
    name = "inpost-points",
    about = "CLI for the InPost Points API",
    long_about = "CLI for the InPost Points API with local config, response cache, and human-friendly output.",
    version
)]
pub struct Cli {
    #[arg(long, global = true, help = "Override API endpoint URL")]
    pub points_endpoint: Option<String>,

    #[arg(
        long,
        global = true,
        env = "INPOST_TOKEN",
        help = "API token (optional for global endpoint)"
    )]
    pub token: Option<String>,

    #[arg(long, global = true, help = "Authorization header name")]
    pub auth_header: Option<String>,

    #[arg(long, global = true, help = "Authorization prefix, e.g. 'Bearer'")]
    pub auth_prefix: Option<String>,

    #[arg(long, global = true, help = "HTTP timeout in seconds")]
    pub timeout_secs: Option<u64>,

    #[arg(long, global = true, help = "Cache TTL in seconds")]
    pub cache_ttl_secs: Option<u64>,

    #[arg(
        long,
        global = true,
        help = "Default number of points returned when --results is not provided"
    )]
    pub default_results: Option<u64>,

    #[arg(
        long,
        global = true,
        value_enum,
        help = "Map provider for location links"
    )]
    pub location_link_vendor: Option<LocationLinkVendorArg>,

    #[arg(long, global = true, default_value_t = false, help = "Disable cache")]
    pub no_cache: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    #[command(about = "Search and fetch points")]
    Points {
        #[command(subcommand)]
        command: PointsSubcommand,
    },
    #[command(about = "Manage CLI configuration")]
    Config {
        #[command(subcommand)]
        command: ConfigSubcommand,
    },
    #[command(about = "Manage local cache")]
    Cache {
        #[command(subcommand)]
        command: CacheSubcommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum ConfigSubcommand {
    #[command(about = "Create default config file")]
    Init {
        #[arg(long, help = "Overwrite existing config file")]
        force: bool,
    },
    #[command(about = "Show effective configuration")]
    Show,
    #[command(about = "Print config file path")]
    Path,
    #[command(about = "Update selected config values")]
    Set(ConfigSetArgs),
}

#[derive(Debug, Args)]
pub struct ConfigSetArgs {
    #[arg(long, help = "Set API endpoint URL")]
    pub points_endpoint: Option<String>,
    #[arg(long, help = "Set API token")]
    pub token: Option<String>,
    #[arg(long, help = "Set HTTP timeout in seconds")]
    pub timeout_secs: Option<u64>,
    #[arg(long, help = "Set cache TTL in seconds")]
    pub cache_ttl_secs: Option<u64>,
    #[arg(long, help = "Enable or disable cache")]
    pub cache_enabled: Option<bool>,
    #[arg(long, help = "Set default number of returned points")]
    pub default_results: Option<u64>,
    #[arg(long, value_enum, help = "Set default map provider for location links")]
    pub location_link_vendor: Option<LocationLinkVendorArg>,
    #[arg(long, help = "Set authorization header name")]
    pub auth_header: Option<String>,
    #[arg(long, help = "Set authorization prefix")]
    pub auth_prefix: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum CacheSubcommand {
    #[command(about = "Show cache statistics")]
    Stats,
    #[command(about = "Remove all cache entries")]
    Clear,
    #[command(about = "Remove expired cache entries")]
    Prune {
        #[arg(long, help = "TTL in seconds used for pruning")]
        ttl_secs: Option<u64>,
    },
}

#[derive(Debug, Subcommand)]
pub enum PointsSubcommand {
    #[command(about = "List points with filters")]
    List(PointsListArgs),
    #[command(about = "Get one point by name")]
    Get(PointsGetArgs),
}

#[derive(Debug, Args)]
pub struct PointsListArgs {
    #[command(flatten)]
    pub query: PointsQueryArgs,

    #[arg(
        long,
        help = "Target number of points to return (auto-paginates up to N)"
    )]
    pub results: Option<u64>,

    #[arg(
        long,
        default_value_t = false,
        help = "Fetch and aggregate all pages (ignores --results)"
    )]
    pub all_pages: bool,

    #[arg(long, default_value_t = false, help = "Disable cache for this command")]
    pub no_cache: bool,

    #[arg(
        long,
        default_value_t = false,
        help = "Include point functions in minimal view"
    )]
    pub show_functions: bool,

    #[arg(
        long,
        default_value_t = false,
        help = "Show all available point fields"
    )]
    pub all_info: bool,

    #[arg(long, default_value_t = false, help = "Output raw JSON")]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct PointsGetArgs {
    #[arg(help = "Point identifier, e.g. KRA02APP")]
    pub name: String,

    #[command(flatten)]
    pub query: PointsMinimalQueryArgs,

    #[arg(
        long,
        default_value_t = false,
        help = "Print full collection response instead of first item"
    )]
    pub raw_collection: bool,

    #[arg(long, default_value_t = false, help = "Disable cache for this command")]
    pub no_cache: bool,

    #[arg(
        long,
        default_value_t = false,
        help = "Include point functions in minimal view"
    )]
    pub show_functions: bool,

    #[arg(
        long,
        default_value_t = false,
        help = "Show all available point fields"
    )]
    pub all_info: bool,

    #[arg(long, default_value_t = false, help = "Output raw JSON")]
    pub json: bool,
}

#[derive(Debug, Args, Default, Clone)]
pub struct PointsMinimalQueryArgs {
    #[arg(
        long = "fields",
        value_delimiter = ',',
        help = "Comma-separated list of fields to include in API response"
    )]
    pub fields: Vec<String>,
}

impl PointsMinimalQueryArgs {
    pub fn to_query_pairs(&self) -> Vec<(String, String)> {
        let mut pairs = Vec::new();
        push_csv(&mut pairs, "fields", &self.fields);
        pairs
    }
}

#[derive(Debug, Args, Default, Clone)]
pub struct PointsQueryArgs {
    #[arg(long, value_delimiter = ',', help = "Filter by point name(s)")]
    pub name: Vec<String>,

    #[arg(
        long = "type",
        value_delimiter = ',',
        help = "Filter by point type(s), e.g. parcel_locker,pop"
    )]
    pub point_type: Vec<String>,

    #[arg(long, value_delimiter = ',', help = "Filter by required function(s)")]
    pub functions: Vec<String>,

    #[arg(long, value_delimiter = ',', help = "Filter by partner_id value(s)")]
    pub partner_id: Vec<i64>,

    #[arg(long, help = "Filter NEXT points only")]
    pub is_next: Option<bool>,

    #[arg(long, help = "Filter points with/without payment support")]
    pub payment_available: Option<bool>,

    #[arg(long, value_delimiter = ',', help = "Filter by postal code(s)")]
    pub post_code: Vec<String>,

    #[arg(long, value_delimiter = ',', help = "Filter by city name(s)")]
    pub city: Vec<String>,

    #[arg(long, value_delimiter = ',', help = "Filter by province name(s)")]
    pub province: Vec<String>,

    #[arg(long, value_delimiter = ',', help = "Filter by virtual flag value(s)")]
    pub virtual_value: Vec<i64>,

    #[arg(long, help = "Filter points updated on/after date (YYYY-MM-DD)")]
    pub updated_from: Option<String>,

    #[arg(long, help = "Filter points updated on/before date (YYYY-MM-DD)")]
    pub updated_to: Option<String>,

    #[arg(long, help = "Filter by 24/7 availability")]
    pub location_247: Option<bool>,

    #[arg(
        long,
        value_delimiter = ',',
        help = "Filter by supported locker temperature(s), e.g. 4,20"
    )]
    pub supported_locker_temperatures: Vec<i64>,

    #[arg(long, help = "Reference coordinates for nearest-point search: lat,lon")]
    pub relative_point: Option<String>,

    #[arg(long, help = "Reference postal code for nearest-point search")]
    pub relative_post_code: Option<String>,

    #[arg(long, help = "Max distance in meters for relative search")]
    pub max_distance: Option<f64>,

    #[arg(long, help = "API-side limit for relative search")]
    pub limit: Option<u64>,

    #[arg(long, help = "Sort field, e.g. name or distance_to_relative_point")]
    pub sort_by: Option<String>,

    #[arg(long, help = "Sort direction: asc or desc")]
    pub sort_order: Option<String>,

    #[arg(long, help = "API page number")]
    pub page: Option<u64>,

    #[arg(long, help = "API page size (max depends on endpoint)")]
    pub per_page: Option<u64>,

    #[arg(
        long = "fields",
        value_delimiter = ',',
        help = "Comma-separated list of fields to include in API response"
    )]
    pub fields: Vec<String>,
}

impl PointsQueryArgs {
    pub fn to_query_pairs(&self) -> Vec<(String, String)> {
        let mut pairs = Vec::new();
        push_csv(&mut pairs, "name", &self.name);
        push_csv(&mut pairs, "type", &self.point_type);
        push_csv(&mut pairs, "functions", &self.functions);
        push_csv(&mut pairs, "partner_id", &self.partner_id);
        push_bool(&mut pairs, "is_next", self.is_next);
        push_bool(&mut pairs, "payment_available", self.payment_available);
        push_csv(&mut pairs, "post_code", &self.post_code);
        push_csv(&mut pairs, "city", &self.city);
        push_csv(&mut pairs, "province", &self.province);
        push_csv(&mut pairs, "virtual", &self.virtual_value);
        push_opt(&mut pairs, "updated_from", self.updated_from.as_deref());
        push_opt(&mut pairs, "updated_to", self.updated_to.as_deref());
        push_bool(&mut pairs, "location_247", self.location_247);
        push_csv(
            &mut pairs,
            "supported_locker_temperatures",
            &self.supported_locker_temperatures,
        );
        push_opt(&mut pairs, "relative_point", self.relative_point.as_deref());
        push_opt(
            &mut pairs,
            "relative_post_code",
            self.relative_post_code.as_deref(),
        );
        push_num(&mut pairs, "max_distance", self.max_distance);
        push_num(&mut pairs, "limit", self.limit);
        push_opt(&mut pairs, "sort_by", self.sort_by.as_deref());
        push_opt(&mut pairs, "sort_order", self.sort_order.as_deref());
        push_num(&mut pairs, "page", self.page);
        push_num(&mut pairs, "per_page", self.per_page);
        push_csv(&mut pairs, "fields", &self.fields);
        pairs
    }
}

fn push_opt(pairs: &mut Vec<(String, String)>, key: &str, value: Option<&str>) {
    if let Some(v) = value.filter(|v| !v.is_empty()) {
        pairs.push((key.to_string(), v.to_string()));
    }
}

fn push_bool(pairs: &mut Vec<(String, String)>, key: &str, value: Option<bool>) {
    if let Some(v) = value {
        pairs.push((key.to_string(), v.to_string()));
    }
}

fn push_num<T: ToString>(pairs: &mut Vec<(String, String)>, key: &str, value: Option<T>) {
    if let Some(v) = value {
        pairs.push((key.to_string(), v.to_string()));
    }
}

fn push_csv<T: ToString>(pairs: &mut Vec<(String, String)>, key: &str, values: &[T]) {
    if values.is_empty() {
        return;
    }
    let joined = values
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",");
    if !joined.is_empty() {
        pairs.push((key.to_string(), joined));
    }
}
