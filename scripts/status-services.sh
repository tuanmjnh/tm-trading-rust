#!/usr/bin/env bash
# Reports the status of the TM Trading services belonging to this installation.
#
# The report keeps the three questions separate on purpose:
#   Is the process running?      -> process table
#   Is the process responsive?   -> GET /api/v1/health/liveness
#   Is the service ready?        -> GET /api/v1/health
# A running PID is never reported as READY, and a port that only accepts a TCP
# connection is never reported as ready either.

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

env_file=""
api_url_override=""
while [ $# -gt 0 ]; do
    case "$1" in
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
Usage: scripts/status-services.sh [--env-file <path>] [--api-url <url>]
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
pid_file="$data_dir/pids.json"
log_dir="$root_dir/logs"
tm_prepare_log_directory "$log_dir"

if [ -n "$env_file" ]; then
    tm_load_env "$root_dir" "$env_file" >/dev/null
else
    tm_load_env "$root_dir" "" >/dev/null
fi

# Read after the load: TM_AGENT_STATE_DIR may come from .env.
tm_agent_directories "" "" "$bin_dir" "$data_dir/agent"
state_dir=$tm_agent_state_dir

tm_set_default TM_TRADING_API_URL "http://127.0.0.1:8787"
if [ -n "$api_url_override" ]; then
    export TM_TRADING_API_URL="$api_url_override"
fi
effective_api_url=$TM_TRADING_API_URL

echo "=========================================================="
echo "  TM Trading Service Status (Installation: $bin_dir)"
echo "=========================================================="

# PIDs recorded at start, then a scan of processes running from this bin directory, so a
# service started outside these launchers is still reported.
tm_pid_alive() {
    local pid=${1:-}
    [ -n "$pid" ] || return 1
    kill -0 "$pid" 2>/dev/null
}

tm_pid_field() {
    local key=$1
    [ -f "$pid_file" ] || return 0
    command -v jq >/dev/null 2>&1 || return 0
    jq -r ".$key // empty" "$pid_file" 2>/dev/null || true
}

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

tm_in_list() {
    local needle=$1
    local item
    for item in $2; do
        [ "$item" = "$needle" ] && return 0
    done
    return 1
}

tm_collect() {
    local pattern=$1 recorded=$2
    local found=""
    local pid
    if [ -n "$recorded" ] && tm_pid_alive "$recorded"; then
        found="$recorded"
    fi
    for pid in $(tm_scan_role "$pattern"); do
        tm_in_list "$pid" "$found" && continue
        found="$found $pid"
    done
    printf '%s' "${found# }"
}

api_pids=$(tm_collect "tm-trading-management-api" "$(tm_pid_field api)")
agent_pids=$(tm_collect "tm-trading-agent" "$(tm_pid_field agent)")
desktop_pids=$(tm_collect "tm-trading-desktop" "$(tm_pid_field desktop)")
worker_pids=$(tm_collect "tm-trading-.*-worker" "$(tm_pid_field workers)")

tm_count() {
    local list=$1
    [ -z "${list// /}" ] && { printf '0'; return; }
    printf '%s' "$(printf '%s\n' $list | wc -l | tr -d ' ')"
}

tm_row() {
    local component=$1 pids=$2 suffix=${3:-}
    local count
    count=$(tm_count "$pids")
    local status="STOPPED"
    if [ "$count" -gt 0 ]; then
        if [ -n "$suffix" ]; then
            status="$count $suffix"
        else
            status="RUNNING"
        fi
    fi
    local shown="-"
    if [ "$count" -gt 0 ]; then
        shown=$(printf '%s' "$pids" | tr '\n' ' ')
        shown=${shown% }
    fi
    printf '  %-22s %-14s %s\n' "$component" "$status" "$shown"
}

echo
echo "--- [Process Summary] ---"
printf '  %-22s %-14s %s\n' "Component" "Status" "PID"
tm_row "Management API" "$api_pids"
tm_row "Host Agent" "$agent_pids"
tm_row "Worker Fleet" "$worker_pids" "active"
tm_row "Desktop UI" "$desktop_pids"

echo "--- [Management API Endpoints] ---"
echo "  Target URL: $effective_api_url"

tm_http_request GET "$effective_api_url/api/v1/health/liveness" ""
if [ "$tm_http_status" = "200" ]; then
    echo "  Liveness:  [PASS] HTTP 200 (Process responsive)"
else
    echo "  Liveness:  [FAIL] Unreachable or returned HTTP $tm_http_status"
fi
liveness_ok=0
[ "$tm_http_status" = "200" ] && liveness_ok=1

tm_http_request GET "$effective_api_url/api/v1/health" ""
if [ "$tm_http_status" = "200" ]; then
    echo "  Readiness: [PASS] HTTP 200 (Storage healthy)"
elif [ "$tm_http_status" != "000" ]; then
    echo "  Readiness: [WARN] HTTP $tm_http_status (Storage not ready)"
else
    echo "  Readiness: [FAIL] Unreachable"
fi

echo
echo "--- [Host Agent State] ---"
lock_path="$state_dir/agent.lock"
state_path="$state_dir/agent-state.json"

if [ -f "$lock_path" ]; then
    echo "  Lock File:       [ACTIVE] $lock_path"
else
    echo "  Lock File:       [NONE] No active agent.lock"
fi

if [ -f "$state_path" ]; then
    updated=$(date -u -r "$state_path" '+%Y-%m-%dT%H:%M:%SZ' 2>/dev/null || echo "unknown")
    echo "  State File:      [FOUND] $state_path (Updated: $updated UTC)"
    if command -v jq >/dev/null 2>&1; then
        schema=$(jq -r '.schemaVersion // "unknown"' "$state_path" 2>/dev/null || true)
        agent_id=$(jq -r '.agentId // "unknown"' "$state_path" 2>/dev/null || true)
        services=$(jq -r 'if .services then (.services | length) else 0 end' "$state_path" 2>/dev/null || echo 0)
        if [ -n "$schema" ]; then
            echo "  Schema Version:  $schema"
            echo "  Agent ID:        $agent_id"
            echo "  Cached Services: $services defined in checkpoint"
        else
            echo "  State Parse:     [WARN] Could not parse agent-state.json as JSON"
        fi
    else
        echo "  State Parse:     [INFO] Install jq to read the checkpoint contents."
    fi
else
    echo "  State File:      [NONE] No agent-state.json found in $state_dir"
fi

token=${TM_TRADING_LOCAL_API_TOKEN:-}
echo
echo "--- [Live Service Snapshots] ---"
if [ -z "$token" ]; then
    echo "  [INFO] TM_TRADING_LOCAL_API_TOKEN is not set; skipping authenticated /api/v1/services query."
elif [ "$liveness_ok" = "1" ]; then
    tm_get_service_snapshots "$effective_api_url" "$token" "" 1
    if [ "$tm_snapshot_result" = "reported" ]; then
        tm_show_service_snapshots "$tm_service_json" "scripts/dev.sh --recover-worker <service-instance-id>"
    else
        echo "  [INFO] No active service snapshots returned by API ($tm_snapshot_result)."
    fi
else
    echo "  [INFO] Management API is not live; skipping authenticated /api/v1/services query."
fi

echo "=========================================================="
exit 0
