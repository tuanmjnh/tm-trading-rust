#!/usr/bin/env bash
# Starts the local development stack: management API, Host Agent, and Desktop.
#
# Configuration comes from the process environment first, then the repository
# .env file parsed by scripts/lib/load-env.sh. A flag overrides a value only
# when it is passed explicitly. Secrets are never hard-coded here and are never
# printed. Cleanup stops only the processes this run started, by process ID.

set -eo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

. "$REPO_ROOT/scripts/lib/load-env.sh"
. "$REPO_ROOT/scripts/lib/runtime.sh"

EXIT_ERROR=$TM_RUNTIME_EXIT_ERROR

env_file=""
api_url_override=""
locale_override=""
worker_dir_override=""
state_dir_override=""
recover_worker=""
with_backend=1
watch=0
clean=0
skip_build=0
allow_degraded_start=0

while [ $# -gt 0 ]; do
    case "$1" in
        --env-file) env_file=${2:-}; shift 2 ;;
        --api-url) api_url_override=${2:-}; shift 2 ;;
        --locale) locale_override=${2:-}; shift 2 ;;
        --worker-dir) worker_dir_override=${2:-}; shift 2 ;;
        --state-dir) state_dir_override=${2:-}; shift 2 ;;
        --recover-worker) recover_worker=${2:-}; shift 2 ;;
        --desktop-only) with_backend=0; shift ;;
        --watch) watch=1; shift ;;
        --clean) clean=1; shift ;;
        --skip-build) skip_build=1; shift ;;
        --allow-degraded-start) allow_degraded_start=1; shift ;;
        -h|--help)
            cat <<'HELPTXT'
Usage: scripts/dev.sh [flags]

  --env-file PATH          Explicit .env path instead of the upward search.
  --api-url URL            Management API origin, e.g. http://127.0.0.1:8787.
  --locale en|vi           UI locale override.
  --worker-dir DIR         Host Agent worker executable directory.
  --state-dir DIR          Host Agent checkpoint directory (kept between runs).
  --recover-worker ID      Post a restart operation for one service and exit.
  --desktop-only           Skip the API and Host Agent.
  --watch                  Rebuild and restart the Desktop on source changes.
  --clean                  Run cargo clean before building.
  --skip-build             Use the binaries already in target/debug.
  --allow-degraded-start   Start the Desktop even when startup is not healthy.
HELPTXT
            exit 0
            ;;
        *)
            echo "[ERROR] Unknown argument: $1" >&2
            echo "[INFO] Run: scripts/dev.sh --help" >&2
            exit $EXIT_ERROR
            ;;
    esac
done

api_pid=""
agent_pid=""
desktop_pid=""
api_already_running=0

cleanup() {
    echo "[INFO] Shutting down this development run (PID-scoped)."
    tm_stop_process "$desktop_pid" "Desktop"
    if [ -n "$agent_pid" ]; then
        # The Agent drains its workers through the worker control channel when it
        # closes on its own, so stop the Agent before the API.
        tm_stop_process "$agent_pid" "Host Agent"
        echo "[INFO] Worker exit state: ${TM_AGENT_STATE_DIR:-target/debug/data/agent}/agent-state.json or target/logs/agent.err.log"
    fi
    tm_stop_process "$api_pid" "management API"
    if [ "$api_already_running" = "1" ]; then
        echo "[INFO] Left the pre-existing management API running."
    fi
}
trap cleanup EXIT INT TERM

log_directory="$REPO_ROOT/target/logs"
tm_prepare_log_directory "$log_directory"

searched_file=""
searched_file=$(tm_env_locate_file "$REPO_ROOT") || searched_file=""
tm_load_env "$REPO_ROOT" "$env_file" || exit $?
if [ -z "$env_file" ] && [ -z "$searched_file" ]; then
    echo "[INFO] No .env file found. Using the process environment and crate defaults."
fi

if [ -n "$locale_override" ]; then
    case "$(printf '%s' "$locale_override" | tr '[:upper:]' '[:lower:]')" in
        en | en-us) export TM_TRADING_LOCALE="en" ;;
        vi | vi-vn) export TM_TRADING_LOCALE="vi" ;;
        *)
            echo "[ERROR] --locale must be 'en' or 'vi'. Got '$locale_override'." >&2
            exit $TM_ENV_EXIT_CONFIGURATION
            ;;
    esac
fi

tm_set_default TM_TRADING_LOCALE "vi"
tm_set_default TM_LOG_FORMAT "compact"
tm_set_default RUST_LOG "info,tm_trading_desktop=info"
tm_set_default TM_TRADING_STORE "mongodb"

# Developer conveniences, not deployment defaults: applied only when .env and the
# process environment both left the name unset. Source-of-truth flags, symbol
# lists, owner scope and database settings come from .env so one policy applies
# to the API, the Agent, and every worker.
if [ "$with_backend" = "1" ]; then
    tm_set_default TM_STORAGE_ALLOW_INSECURE_DEV "1"
    tm_set_default TM_TRADING_MARKET_WORKER_ENABLED "1"
    tm_set_default TM_TRADING_RESEARCH_WORKER_ENABLED "1"
    tm_set_default TM_TRADING_NEWS_WORKER_ENABLED "1"
    tm_set_default TM_TRADING_AI_WORKER_ENABLED "1"
    tm_set_default TM_TRADING_NOTIFICATION_WORKER_ENABLED "1"
fi

if [ -n "$api_url_override" ]; then
    export TM_TRADING_API_URL="$api_url_override"
fi
api_url=$(tm_env_value TM_TRADING_API_URL "http://127.0.0.1:8787")
api_url=${api_url%/}

if ! command -v curl >/dev/null 2>&1; then
    echo "[ERROR] curl is required to check API health and service state." >&2
    exit $EXIT_ERROR
fi

if [ -n "$recover_worker" ]; then
    recover_token=$(tm_env_value TM_TRADING_LOCAL_API_TOKEN "")
    if [ -z "$recover_token" ]; then
        echo "[ERROR] TM_TRADING_LOCAL_API_TOKEN is not set. Define it in .env to recover a worker." >&2
        exit $TM_ENV_EXIT_CONFIGURATION
    fi
    idempotency_key=""
    if [ -r /proc/sys/kernel/random/uuid ]; then
        idempotency_key=$(cat /proc/sys/kernel/random/uuid)
    else
        idempotency_key="dev-recover-$$-$(date +%s)"
    fi
    tm_http_request POST "$api_url/api/v1/services/$recover_worker/operations" \
        "{\"service_instance_id\":\"$recover_worker\",\"action\":\"restart\"}" \
        --header "Authorization: Bearer $recover_token" \
        --header "Idempotency-Key: $idempotency_key"
    if [ "$tm_http_status" != "202" ] && [ "$tm_http_status" != "200" ]; then
        echo "[ERROR] Restart request for $recover_worker failed (HTTP $tm_http_status). $tm_http_body" >&2
        echo "[INFO] The API must already be running. Start it with scripts/dev.sh first." >&2
        trap - EXIT INT TERM
        exit $EXIT_ERROR
    fi
    operation_id=$(printf '%s' "$tm_http_body" | sed -n 's/.*"operation_id"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p')
    echo "[OK] Restart operation $operation_id accepted for $recover_worker."
    attempted=0
    recovery_status=""
    while [ $attempted -lt 30 ]; do
        tm_http_request GET "$api_url/api/v1/operations/$operation_id" "" --header "Authorization: Bearer $recover_token"
        if [ "$tm_http_status" = "200" ]; then
            recovery_status=$(printf '%s' "$tm_http_body" | sed -n 's/.*"status"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p')
            echo "[INFO] status=$recovery_status"
            case "$recovery_status" in
                succeeded)
                    trap - EXIT INT TERM
                    exit 0
                    ;;
                failed | cancelled | expired)
                    trap - EXIT INT TERM
                    exit $EXIT_ERROR
                    ;;
            esac
        fi
        sleep 1
        attempted=$((attempted + 1))
    done
    echo "[WARN] Operation $operation_id did not reach a terminal status in time."
    trap - EXIT INT TERM
    exit $EXIT_ERROR
fi

required_names=(TM_TRADING_LOCAL_API_TOKEN)
if [ "$with_backend" = "1" ]; then
    required_names+=(TM_TRADING_AGENT_TOKEN)
fi
tm_assert_env_required "${required_names[@]}" \
    --context "the local development stack" || exit $?

if [ "$with_backend" = "1" ]; then
    store=$(tm_env_value TM_TRADING_STORE "mongodb")
    if [ "$store" != "mongodb" ]; then
        echo "[ERROR] TM_TRADING_STORE is '$store'. This development flow requires 'mongodb' and never falls back to memory." >&2
        echo "[INFO] Set TM_TRADING_STORE=mongodb in .env." >&2
        exit $TM_ENV_EXIT_CONFIGURATION
    fi
    if [ -z "$(tm_env_value TM_DATABASE_URI "")" ]; then
        echo "[INFO] TM_DATABASE_URI is not set; the API will use its crate default."
    fi
fi

if [ "$clean" = "1" ]; then
    echo "[INFO] Running cargo clean"
    cargo clean || {
        echo "[ERROR] cargo clean failed." >&2
        trap - EXIT INT TERM
        exit $EXIT_ERROR
    }
fi

if [ "$skip_build" = "1" ]; then
    echo "[INFO] Skipping build (--skip-build)."
else
    echo "[INFO] Building workspace binaries"
    cargo build --workspace --bins || {
        echo "[ERROR] cargo build --workspace --bins failed." >&2
        trap - EXIT INT TERM
        exit $EXIT_ERROR
    }
fi

debug_dir="$REPO_ROOT/target/debug"
tm_check_binary_inventory "$debug_dir"
if [ -n "$tm_missing_binaries" ]; then
    echo "[ERROR] Expected executables are missing from target/debug:${tm_missing_binaries}" >&2
    echo "[INFO] Remove --skip-build or run: cargo build --workspace --bins" >&2
    trap - EXIT INT TERM
    exit $EXIT_ERROR
fi

if [ "$with_backend" = "1" ]; then
    tm_http_request GET "$api_url/api/v1/health/liveness"
    if [ "$tm_http_status" = "200" ]; then
        api_already_running=1
        echo "[OK] A management API is already answering on $api_url."
    else
        echo "[INFO] Starting the management API on $api_url"
        tm_start_owned_process "$debug_dir/tm-trading-management-api" api "$log_directory"
        api_pid=$tm_started_pid

        if ! tm_wait_api_health "$api_url" "$api_pid"; then
            if [ "$tm_health_result" = "exited" ]; then
                echo "[ERROR] The management API exited before it became ready." >&2
            else
                echo "[ERROR] The management API is not healthy on $api_url/api/v1/health (HTTP $tm_health_status)." >&2
                if [ "$tm_health_liveness_ok" = "1" ]; then
                    echo "[ERROR] The process is alive but its storage is not ready, so this run is not a success." >&2
                fi
                if [ -n "$tm_health_body" ]; then
                    echo "[INFO] Response: $tm_health_body"
                fi
            fi
            tm_stop_process "$api_pid" "management API"
            api_pid=""
            echo "[INFO] Log: $log_directory/api.err.log" >&2
            echo "[INFO] Check that MongoDB is reachable and that TM_DATABASE_URI and TM_STORAGE_ALLOW_INSECURE_DEV match it." >&2
            trap - EXIT INT TERM
            exit $EXIT_ERROR
        fi
        echo "[OK] The management API is healthy (PID $api_pid)."
    fi

    tm_agent_directories "$worker_dir_override" "$state_dir_override" "$debug_dir" "$debug_dir/data/agent"
    worker_dir=$tm_agent_worker_dir
    state_dir=$tm_agent_state_dir
    if [ ! -d "$worker_dir" ]; then
        echo "[ERROR] Worker directory does not exist: $worker_dir" >&2
        trap - EXIT INT TERM
        exit $EXIT_ERROR
    fi
    mkdir -p "$state_dir"
    export TM_WORKER_DIR="$worker_dir"
    export TM_AGENT_STATE_DIR="$state_dir"
    echo "[INFO] Agent worker directory: $worker_dir"
    echo "[INFO] Agent state directory: $state_dir (kept between runs)"

    echo "[INFO] Starting the Host Agent"
    tm_start_owned_process "$debug_dir/tm-trading-agent" agent "$log_directory" \
        --api-url "$api_url" --start all
    agent_pid=$tm_started_pid

    user_token=$(tm_env_value TM_TRADING_LOCAL_API_TOKEN "")
    if ! tm_get_service_snapshots "$api_url" "$user_token" "$agent_pid"; then
        echo "[ERROR] The Agent did not report service snapshots on $api_url/api/v1/services." >&2
        if [ "$tm_snapshot_result" = "agent-exited" ]; then
            echo "[ERROR] The Host Agent exited before it reported service state." >&2
        else
            echo "[ERROR] The service request returned HTTP $tm_snapshot_status." >&2
        fi
        echo "[INFO] Agent log: $log_directory/agent.err.log" >&2
        if [ "$allow_degraded_start" != "1" ]; then
            tm_stop_process "$agent_pid" "Host Agent"
            agent_pid=""
            tm_stop_process "$api_pid" "management API"
            api_pid=""
            echo "[INFO] Pass --allow-degraded-start to launch the Desktop anyway." >&2
            trap - EXIT INT TERM
            exit $EXIT_ERROR
        fi
        echo "[WARN] Continuing in degraded mode because --allow-degraded-start was passed."
    else
        tm_show_service_snapshots
    fi
fi

echo "[INFO] Starting the Desktop (locale '$(tm_env_value TM_TRADING_LOCALE "en")')"
desktop_root="$REPO_ROOT/apps/desktop"

if [ "$watch" = "1" ]; then
    if command -v dx >/dev/null 2>&1; then
        echo "[INFO] Watching with 'dx serve --platform desktop'"
        (cd "$desktop_root" && dx serve --platform desktop) &
        desktop_pid=$!
        wait "$desktop_pid" || true
        desktop_pid=""
    elif cargo watch --version >/dev/null 2>&1; then
        echo "[INFO] Watching with 'cargo watch -x run -p tm-trading-desktop'"
        cargo watch -x "run -p tm-trading-desktop" -w "apps/desktop"
    else
        echo "[WARN] Neither dx nor cargo-watch is installed; running the Desktop without watch."
        tm_start_owned_process "$debug_dir/tm-trading-desktop" desktop "$log_directory"
        desktop_pid=$tm_started_pid
        echo "[OK] Desktop started (PID $desktop_pid). Log: $log_directory/desktop.err.log"
        wait "$desktop_pid" || true
        desktop_pid=""
    fi
else
    tm_start_owned_process "$debug_dir/tm-trading-desktop" desktop "$log_directory"
    desktop_pid=$tm_started_pid
    echo "[OK] Desktop started (PID $desktop_pid). Log: $log_directory/desktop.err.log"
    wait "$desktop_pid" || true
    desktop_pid=""
fi

trap - EXIT INT TERM
exit 0
