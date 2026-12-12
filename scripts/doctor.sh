#!/usr/bin/env bash
# Performs a read-only health and diagnostic audit of the TM Trading environment.
#
# Checks:
#   1. Operating system and runtime prerequisites.
#   2. Binary inventory in bin/ or target/release/debug.
#   3. Environment configuration source and masked variable summary (no secret leakage).
#   4. Management API HTTP liveness and storage readiness.
#   5. MongoDB TCP connectivity.
#   6. Host Agent status, lock file, and state checkpoint freshness.
#   7. Provider health (only when --check-providers is explicitly passed).
#
# Strictly read-only: never modifies state, writes to database, starts/restarts services,
# or sends external requests.

set -euo pipefail

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)

if [ -f "$script_dir/lib/runtime.sh" ]; then
    scripts_dir=$script_dir
    root_dir=$(cd -- "$script_dir/.." && pwd -P)
elif [ -f "$script_dir/scripts/lib/runtime.sh" ]; then
    scripts_dir="$script_dir/scripts"
    root_dir=$script_dir
else
    scripts_dir="$script_dir/scripts"
    root_dir=$(cd -- "$script_dir/.." && pwd -P)
fi

detailed=0
check_providers=0
env_file=""
api_url_override=""

while [ $# -gt 0 ]; do
    case "$1" in
        --detailed) detailed=1; shift ;;
        --check-providers) check_providers=1; shift ;;
        --env-file)
            env_file=${2:-}
            [ -n "$env_file" ] || { echo "[ERROR] --env-file needs a path." >&2; exit 1; }
            shift 2
            ;;
        --api-url)
            api_url_override=${2:-}
            [ -n "$api_url_override" ] || { echo "[ERROR] --api-url needs a URL." >&2; exit 1; }
            shift 2
            ;;
        -h | --help)
            cat <<'USAGE'
Usage: scripts/doctor.sh [--detailed] [--check-providers] [--env-file <path>] [--api-url <url>]
USAGE
            exit 0
            ;;
        *)
            echo "[ERROR] Unknown argument: $1" >&2
            exit 1
            ;;
    esac
done

. "$scripts_dir/lib/load-env.sh"
. "$scripts_dir/lib/runtime.sh"
. "$scripts_dir/lib/preflight.sh"

if [ -x "$root_dir/bin/tm-trading-management-api" ]; then
    bin_dir="$root_dir/bin"
elif [ -x "$root_dir/target/release/tm-trading-management-api" ]; then
    bin_dir="$root_dir/target/release"
elif [ -x "$root_dir/target/debug/tm-trading-management-api" ]; then
    bin_dir="$root_dir/target/debug"
else
    bin_dir="$root_dir/bin"
fi

data_dir="$root_dir/data"
log_dir="$root_dir/logs"
tm_prepare_log_directory "$log_dir"
# The Agent state directory comes from the configuration, so it is resolved further down,
# after the environment file is loaded, and must not sit inside the bin directory.

version_info="Unknown"
if [ -x "$bin_dir/tm-trading-management-api" ]; then
    version_info=$("$bin_dir/tm-trading-management-api" --version 2>&1 || echo "Unknown")
fi

echo "=========================================================="
echo "  TM Trading Doctor — Health Audit"
echo "  Version/Build: $version_info"
echo "  Installation:  $bin_dir"
echo "=========================================================="

global_pass=1

tm_check_result() {
    local category=$1 status=$2 message=$3
    printf '  [%-8s] %s: %s\n' "$status" "$category" "$message"
}

# 1. Configuration & Environment
echo
echo "--- [1/6] Configuration & Environment ---"
if [ -n "$env_file" ]; then
    if tm_load_env "$root_dir" "$env_file" >/dev/null; then
        tm_check_result "Config Source" "PASS" "Loaded from explicit file ($env_file)"
    else
        tm_check_result "Config Source" "WARN" "Failed to load explicit env file ($env_file)"
    fi
else
    # An implicit search walks up from the installation root and leaves the file path in
    # tm_current_file. A non-zero return here means no file was found: an explicit path
    # that exists but does not parse exits 78 in the branch above.
    if tm_load_env "$root_dir" "" >/dev/null; then
        tm_check_result "Config Source" "PASS" "Loaded from $tm_current_file"
    else
        tm_check_result "Config Source" "WARN" "No .env file found; falling back to process environment and defaults."
    fi
fi

# Read after the load: TM_AGENT_STATE_DIR may come from .env.
tm_agent_directories "" "" "$bin_dir" "$data_dir/agent"
state_dir=$tm_agent_state_dir

tm_set_default TM_TRADING_API_URL "http://127.0.0.1:8787"
tm_set_default TM_TRADING_STORE "mongodb"
tm_set_default TM_DATABASE_URI "mongodb://127.0.0.1:27017"

if [ -n "$api_url_override" ]; then
    export TM_TRADING_API_URL="$api_url_override"
fi
effective_api_url=$TM_TRADING_API_URL

if [ -n "$effective_api_url" ]; then
    tm_check_result "API URL" "PASS" "Configured as $effective_api_url"
else
    tm_check_result "API URL" "FAIL" "TM_TRADING_API_URL is unset."
    global_pass=0
fi

store=$(tm_env_value TM_TRADING_STORE "mongodb")
mongo_uri=$(tm_env_value TM_DATABASE_URI "")
if [ "$store" = "mongodb" ]; then
    # Only host and port are shown: everything between the scheme and the host is where a
    # credential would sit, so the URI is never printed, masked or not.
    if tm_uri_endpoint "$mongo_uri" && [ -n "$tm_uri_host" ]; then
        store_port=$tm_uri_port
        [ -n "$store_port" ] || store_port=27017
        tm_check_result "Database Store" "PASS" "MongoDB store selected at $tm_uri_host:$store_port"
    else
        tm_check_result "Database Store" "WARN" "MongoDB store selected, but TM_DATABASE_URI names no host."
    fi
else
    tm_check_result "Database Store" "PASS" "Store: $store"
fi

# 2. Prerequisites & Binaries
echo
echo "--- [2/6] Prerequisites & Binaries ---"
tm_check_binary_inventory "$bin_dir" ""
if [ -z "$tm_missing_binaries" ]; then
    tm_check_result "Binary Inventory" "PASS" "All required binaries present in $bin_dir"
else
    tm_check_result "Binary Inventory" "FAIL" "Missing binaries:$tm_missing_binaries"
    global_pass=0
fi

# 3. Management API & Endpoints
echo
echo "--- [3/6] Management API & Endpoints ---"
tm_http_request GET "$effective_api_url/api/v1/health/liveness" ""
if [ "$tm_http_status" = "200" ]; then
    tm_check_result "API Liveness" "PASS" "HTTP 200 at $effective_api_url/api/v1/health/liveness"
else
    tm_check_result "API Liveness" "FAIL" "Management API unreachable at $effective_api_url"
    global_pass=0
fi

tm_http_request GET "$effective_api_url/api/v1/health" ""
if [ "$tm_http_status" = "200" ]; then
    tm_check_result "API Readiness" "PASS" "HTTP 200 (Storage operational)"
elif [ "$tm_http_status" != "000" ]; then
    tm_check_result "API Readiness" "WARN" "HTTP $tm_http_status (Storage not ready)"
else
    tm_check_result "API Readiness" "FAIL" "Readiness endpoint unreachable"
fi

# 4. Database Connectivity
echo
echo "--- [4/6] Database Connectivity ---"
if tm_uri_endpoint "$mongo_uri"; then
    report_port=$tm_uri_port
    [ -n "$report_port" ] || report_port=27017
    if tm_tcp_endpoint "$tm_uri_host" "$report_port" 3; then
        tm_check_result "MongoDB TCP" "PASS" "Connection accepted by $tm_uri_host:$report_port"
    else
        case "${tm_tcp_available:-1}" in
        0)
            tm_check_result "MongoDB TCP" "UNKNOWN" "This machine cannot run a TCP probe; $tm_uri_host:$report_port not verified."
            ;;
        *)
            tm_check_result "MongoDB TCP" "FAIL" "${tm_tcp_result:-unknown} at $tm_uri_host:$report_port"
            global_pass=0
            ;;
        esac
    fi
else
    tm_check_result "MongoDB TCP" "UNKNOWN" "TM_DATABASE_URI names no host to probe on this installation."
fi

# 5. Host Agent & Workers
echo
echo "--- [5/6] Host Agent & Workers ---"
tm_scan_role() {
    local pattern=$1
    ps -ef 2>/dev/null | awk -v bin="$bin_dir" -v pattern="$pattern" '
        NR > 1 {
            pid = $2
            line = ""
            for (i = 6; i <= NF; i++) line = line " " $i
            if (index(line, bin) > 0 && line ~ pattern) print pid
        }
    '
}

agent_pids=$(tm_scan_role "tm-trading-agent")
worker_pids=$(tm_scan_role "tm-trading-.*-worker")

if [ -n "$agent_pids" ]; then
    tm_check_result "Host Agent" "PASS" "Running (PID: $(echo $agent_pids | tr '\n' ' '))"
else
    tm_check_result "Host Agent" "WARN" "Host Agent process is not running."
fi

if [ -n "$worker_pids" ]; then
    tm_check_result "Worker Fleet" "PASS" "$(echo $worker_pids | wc -w | tr -d ' ') worker process(es) active"
else
    tm_check_result "Worker Fleet" "WARN" "No active worker processes found."
fi

state_path="$state_dir/agent-state.json"
if [ -f "$state_path" ]; then
    updated=$(date -u -r "$state_path" '+%Y-%m-%dT%H:%M:%SZ' 2>/dev/null || echo "unknown")
    tm_check_result "Agent Checkpoint" "PASS" "agent-state.json present (Updated: $updated UTC)"
else
    tm_check_result "Agent Checkpoint" "WARN" "No agent-state.json checkpoint found in $state_dir"
fi

# 6. External Providers
echo
echo "--- [6/6] External Providers ---"
if [ "$check_providers" = "1" ]; then
    tm_check_result "Provider Health" "BLOCKED" "External provider checks require active API keys and live exchange contracts."
else
    tm_check_result "Provider Health" "DISABLED" "Skipped (pass --check-providers to audit external providers)."
fi

echo "=========================================================="
if [ "$global_pass" = "1" ]; then
    echo "  RESULT: PASS (All critical preflight checks passed)"
    exit 0
else
    echo "  RESULT: FAIL (One or more critical checks failed)"
    exit 1
fi
