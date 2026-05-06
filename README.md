# inpost-points-cli

CLI tool for the InPost `/v1/points` API with:
- full search parameter coverage,
- local configuration,
- HTTP response caching (TTL),
- a default minimal point view (`name`, `address`, `location_description`, `location_type`, coordinates, map link),
- configurable map link vendor (`google`, `openstreetmap`, `apple`, `bing`),
- optional functions display via `--show-functions`,
- full detail view via `--all-info`,
- optional JSON output via `--json`.

Default endpoint:

`https://api-global-points.easypack24.net/v1/points`

Implementation is based on these [docs](https://dokumentacja-inpost.atlassian.net/wiki/spaces/PL/pages/18153470/Zas+b+Points+Paczkomat+PaczkoPunkty).

## Installation and build

```bash
cargo build --release
```

Examples below use `inpost-points-cli` directly. Add it to your `PATH` (for example via `cargo install --path .`) or call it as `./target/release/inpost-points-cli`.

## Quick start

1. Initialize config:
```bash
inpost-points-cli config init
```

2. Fetch points list:
```bash
inpost-points-cli points list --results 25
```

3. Fetch point details:
```bash
inpost-points-cli points get KRA02APP
```

JSON:
```bash
inpost-points-cli points get KRA02APP --json
```

Show point functions:
```bash
inpost-points-cli points get KRA02APP --show-functions
```

Show full point data:
```bash
inpost-points-cli points get KRA02APP --all-info
```

Set map link vendor:
```bash
inpost-points-cli config set --location-link-vendor openstreetmap
```

4. (Optional) set token only for environments that require authorization:
```bash
inpost-points-cli config set --token "YOUR_TOKEN"
```

## Commands

### Help output

Main help (excerpt):

```text
$ inpost-points-cli --help
CLI for the InPost Points API with local config, response cache, and human-friendly output.

Usage: inpost-points-cli [OPTIONS] <COMMAND>

Commands:
  points  Search and fetch points
  config  Manage CLI configuration
  cache   Manage local cache
  help    Print this message or the help of the given subcommand(s)

Options:
      --points-endpoint <POINTS_ENDPOINT>
          Override API endpoint URL
      --token <TOKEN>
          API token (optional for global endpoint)
      --auth-header <AUTH_HEADER>
          Authorization header name
      --auth-prefix <AUTH_PREFIX>
          Authorization prefix, e.g. 'Bearer'
      --timeout-secs <TIMEOUT_SECS>
          HTTP timeout in seconds
      --cache-ttl-secs <CACHE_TTL_SECS>
          Cache TTL in seconds
      --default-results <DEFAULT_RESULTS>
          Default number of points returned when --results is not provided
      --location-link-vendor <LOCATION_LINK_VENDOR>
          Map provider for location links [possible values: google, openstreetmap, apple, bing]
      --no-cache
          Disable cache
  -h, --help
          Print help
  -V, --version
          Print version
```

Point details help (excerpt):

```text
$ inpost-points-cli points get --help
Get one point by name

Usage: inpost-points-cli points get [OPTIONS] <NAME>

Arguments:
  <NAME>  Point identifier, e.g. KRA02APP

Options:
      --fields <FIELDS>
          Comma-separated list of fields to include in API response
      --raw-collection
          Print full collection response instead of first item
      --show-functions
          Include point functions in minimal view
      --all-info
          Show all available point fields
      --json
          Output raw JSON
      --location-link-vendor <LOCATION_LINK_VENDOR>
          Map provider for location links [possible values: google, openstreetmap, apple, bing]
  -h, --help
          Print help
```

### Points

```bash
# full parameter list:
inpost-points-cli points list --help

# example filtering:
inpost-points-cli points list \
  --type parcel_locker,pop \
  --functions parcel,parcel_send \
  --city Krakow,Warsaw \
  --location-247 true \
  --sort-by distance_to_relative_point \
  --sort-order asc \
  --relative-point 52.123,19.321 \
  --max-distance 10000 \
  --results 112

# aggregate all pages:
inpost-points-cli points list --city Krakow --all-pages

# JSON:
inpost-points-cli points list --results 10 --json

# default minimal view + functions:
inpost-points-cli points list --results 10 --show-functions

# full view with all fields:
inpost-points-cli points list --results 3 --all-info

# one-off map vendor override for this command run:
inpost-points-cli --location-link-vendor bing points get KRA02APP
```

### Config

```bash
inpost-points-cli config show
inpost-points-cli config path
inpost-points-cli config set --points-endpoint "https://api.inpost.pl/v1/points"
inpost-points-cli config set --cache-ttl-secs 600 --cache-enabled true
inpost-points-cli config set --default-results 112
inpost-points-cli config set --location-link-vendor google
```

### Cache

```bash
inpost-points-cli cache stats
inpost-points-cli cache prune --ttl-secs 600
inpost-points-cli cache clear
```

## Configuration

TOML file:

```toml
points_endpoint = "https://api-global-points.easypack24.net/v1/points"
token = ""
timeout_secs = 20
cache_ttl_secs = 300
cache_enabled = true
default_results = 25
map_link_vendor = "google"
auth_header = "Authorization"
auth_prefix = "Bearer"
```

Token is optional for the global-points endpoint. Override via environment variable:

```bash
export INPOST_TOKEN="YOUR_TOKEN"
```
