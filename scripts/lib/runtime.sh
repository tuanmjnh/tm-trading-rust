# Shared runtime helpers for every TM Trading Rust launcher on POSIX shells.
#
# Source this file after scripts/lib/load-env.sh:
#
#   . "$REPO_ROOT/scripts/lib/load-env.sh"
#   . "$REPO_ROOT/scripts/lib/runtime.sh"
#
# scripts/dev.sh and any packaged start / stop / status launcher call these helpers so
# one implementation decides how a process is started, how readiness is awaited, and how
# a process is stopped.
#
# Two rules these helpers exist to enforce.
#
# Liveness and readiness are different questions. A running PID is not a ready service,
# so tm_wait_api_health reports the HTTP status of GET /api/v1/health. A port that accepts
# a TCP connection is not a readiness signal and is never used as one.
#
# Shutdown is PID-scoped and graceful first. tm_stop_process asks one process, identified
# by PID, to close on its own so the Host Agent can drain its workers through the worker
# control channel. Force termination is a logged last resort. No helper here kills a
# process by name, and no helper touches another installation's processes.
#
# Diagnostics never carry a secret. Messages name a variable, a path, or a status code.

TM_RUNTIME_EXIT_ERROR=1
TM_LOG_MAX_BYTES=5242880

# The worker executables the Host Agent resolves inside the worker directory, plus the
# three long-running processes. The dev launchers and the doctor read this list so their
# binary inventory cannot drift.
TM_BINARY_NAMES=(
    tm-trading-management-api
    tm-trading-agent
    tm-trading-desktop
    tm-trading-sample-worker
    tm-trading-market-worker
    tm-trading-research-worker
    tm-trading-news-worker
    tm-trading-ai-worker
    tm-trading-notification-worker
)

# Exports a value only when the name is still unset, so .env and the process environment
# always win over a launcher's convenience default.
tm_set_default() {
    local name=$1 value=$2
    local current=""
    eval "current=\${$name:-}"
    if [ -z "$current" ]; then
        export "$name=$value"
    fi
}

tm_prepare_log_directory() {
    local directory=$1
    mkdir -p "$directory"
    tm_http_body_file="$directory/.http-body"
    TM_LOG_DIRECTORY="$directory"
}

# Rotates <name>.log and <name>.err.log when either has reached the size limit. The
# rotated file keeps a timestamp suffix so the previous run stays readable.
tm_rotate_logs() {
    local name=$1
    local directory=${2:-$TM_LOG_DIRECTORY}
    local file
    for file in "$directory/$name.log" "$directory/$name.err.log"; do
        if [ -f "$file" ]; then
            local size
            size=$(wc -c <"$file" 2>/dev/null || echo 0)
            if [ "$size" -ge "$TM_LOG_MAX_BYTES" ]; then
                local rotated="$file.$(date +%Y%m%d%H%M%S)"
                mv "$file" "$rotated"
                echo "[INFO] Rotated $(basename "$file") to $(basename "$rotated")"
            fi
        fi
    done
}

# Sets tm_http_status (three digits) and tm_http_body. A transport failure reports 000.
# Extra curl arguments (such as an Authorization header) follow the body argument.
tm_http_request() {
    local method=$1 url=$2 body=$3
    shift 3
    tm_http_status=000
    tm_http_body=""
    local code
    if [ -n "$body" ]; then
        code=$(curl --silent --show-error --max-time 10 \
            --request "$method" \
            --header 'Content-Type: application/json' \
            "$@" \
            --data "$body" \
            --output "$tm_http_body_file" \
            --write-out '%{http_code}' "$url") || code=000
    else
        code=$(curl --silent --show-error --max-time 10 \
            --request "$method" \
            "$@" \
            --output "$tm_http_body_file" \
            --write-out '%{http_code}' "$url") || code=000
    fi
    tm_http_status=$code
    tm_http_body=$(cat "$tm_http_body_file" 2>/dev/null || true)
}

# Starts one owned process in the background with its output captured into the log
# directory, and sets tm_started_pid to its process ID.
tm_start_owned_process() {
    local executable=$1
    local name=$2
    local directory=${3:-$TM_LOG_DIRECTORY}
    shift 3
    tm_rotate_logs "$name" "$directory"
    "$executable" "$@" >"$directory/$name.log" 2>"$directory/$name.err.log" &
    tm_started_pid=$!
}

tm_pid_alive() {
    local pid=$1
    [ -n "$pid" ] || return 1
    kill -0 "$pid" 2>/dev/null
}

# Asks the process to close on its own. SIGTERM first so the API and Agent can run their
# graceful shutdown handlers; force only after the wait expires, and reported.
tm_stop_process() {
    local pid=$1 label=$2
    [ -z "$pid" ] && return 0
    if ! kill -0 "$pid" 2>/dev/null; then
        return 0
    fi
    echo "[INFO] Stopping $label ($pid)"
    kill -TERM "$pid" 2>/dev/null || true
    local waited=0
    while [ $waited -lt 20 ]; do
        if ! kill -0 "$pid" 2>/dev/null; then
            return 0
        fi
        sleep 0.5
        waited=$((waited + 1))
    done
    echo "[WARN] $label ($pid) did not close on its own; forcing termination."
    kill -KILL "$pid" 2>/dev/null || true
}

# Names the executables missing from a build or package directory. An empty result means
# the inventory is complete. Sets tm_missing_binaries to a space-separated list.
tm_check_binary_inventory() {
    local directory=$1
    local extension=${2:-}
    tm_missing_binaries=""
    local name
    for name in "${TM_BINARY_NAMES[@]}"; do
        if [ ! -f "$directory/$name$extension" ]; then
            tm_missing_binaries="$tm_missing_binaries $name"
        fi
    done
}

# Resolves the two directories the Host Agent needs: the directory holding every worker
# executable, and the Agent state directory that must not live inside the bin directory
# and must survive between runs. Sets tm_agent_worker_dir and tm_agent_state_dir.
tm_agent_directories() {
    local worker_override=$1 state_override=$2
    local default_worker=$3 default_state=$4
    tm_agent_worker_dir=$worker_override
    if [ -z "$tm_agent_worker_dir" ]; then
        tm_agent_worker_dir=$(tm_env_value TM_WORKER_DIR "$default_worker")
    fi
    tm_agent_state_dir=$state_override
    if [ -z "$tm_agent_state_dir" ]; then
        tm_agent_state_dir=$(tm_env_value TM_AGENT_STATE_DIR "$default_state")
    fi
}

# Waits for GET /api/v1/health to return 200. Sets tm_health_result to "healthy",
# "exited", or "unhealthy", and tm_health_liveness_ok to 1 when
# GET /api/v1/health/liveness answers 200 while readiness does not.
tm_wait_api_health() {
    local api_url=$1 pid=${2:-} attempts=${3:-40}
    tm_health_status=000
    tm_health_body=""
    tm_health_liveness_ok=0
    tm_health_result="unhealthy"
    local attempted=0
    while [ $attempted -lt $attempts ]; do
        if [ -n "$pid" ] && ! kill -0 "$pid" 2>/dev/null; then
            tm_health_result="exited"
            return 1
        fi
        tm_http_request GET "$api_url/api/v1/health" ""
        tm_health_status=$tm_http_status
        tm_health_body=$tm_http_body
        if [ "$tm_http_status" = "200" ]; then
            tm_health_result="healthy"
            tm_health_liveness_ok=1
            return 0
        fi
        sleep 0.5
        attempted=$((attempted + 1))
    done
    tm_http_request GET "$api_url/api/v1/health/liveness" ""
    if [ "$tm_http_status" = "200" ]; then
        tm_health_liveness_ok=1
    fi
    return 1
}

# Reads the service snapshots the Host Agent reports through the management API into
# tm_service_json. Uses the local user token: an Agent token is a Principal::Agent and
# cannot read user capabilities. Sets tm_snapshot_result to "reported", "agent-exited",
# "missing-token", or "no-snapshots".
tm_get_service_snapshots() {
    local api_url=$1 token=$2 pid=${3:-} attempts=${4:-40}
    tm_snapshot_result="no-snapshots"
    tm_snapshot_status=000
    tm_service_json=""
    if [ -z "$token" ]; then
        tm_snapshot_result="missing-token"
        return 1
    fi
    local attempted=0
    while [ $attempted -lt $attempts ]; do
        if [ -n "$pid" ] && ! kill -0 "$pid" 2>/dev/null; then
            tm_snapshot_result="agent-exited"
            return 1
        fi
        tm_http_request GET "$api_url/api/v1/services" "" --header "Authorization: Bearer $token"
        tm_snapshot_status=$tm_http_status
        if [ "$tm_http_status" = "200" ] && printf '%s' "$tm_http_body" | grep -q 'service_instance_id'; then
            tm_service_json=$tm_http_body
            tm_snapshot_result="reported"
            return 0
        fi
        sleep 0.5
        attempted=$((attempted + 1))
    done
    return 1
}

# Prints one line per service snapshot. Desired state, observed state and readiness are
# shown separately on purpose: a running worker that is NotReady is not a healthy worker.
# Needs jq for the table; without it the snapshots are still known, only not itemised.
tm_show_service_snapshots() {
    local json=${1:-$tm_service_json}
    local recover_command=${2:-"scripts/dev.sh --recover-worker <service-instance-id>"}
    if ! command -v jq >/dev/null 2>&1; then
        echo "[INFO] Service snapshots received. Install jq for a per-service table."
        return 0
    fi
    printf '%s' "$json" | jq -r '.[] | "  \(.service_instance_id): desired=\(.desired_state) observed=\(.observed_state) readiness=\(.readiness) alive=\(.process_alive) restarts=\(.restart_count)\(if .retry_blocked then " retry_blocked=true" else "" end)"'
    printf '%s' "$json" | jq -r --arg recover "$recover_command" '[.[] | select(.retry_blocked == true) | .service_instance_id] | if length > 0 then "[WARN] Blocked workers: " + (join(", ")) + "\n[INFO] Recover one with: " + $recover else empty end'
}
