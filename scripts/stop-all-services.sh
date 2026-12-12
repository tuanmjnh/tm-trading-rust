#!/usr/bin/env bash
# Stops TM Trading services in the graceful shutdown order mandated by §3.5.
#
#   1. Stop the Desktop Control Center (unless --keep-desktop is given).
#   2. Signal the Host Agent to close so it drains its workers through the worker
#      control channel.
#   3. Confirm the worker fleet and the Host Agent have exited.
#   4. Stop the Management API.
#
# Shutdown is scoped to the PIDs recorded for this installation and to processes whose
# executable lives inside this installation's binary directory. No helper here kills a
# process by image name, so another checkout or another build of the same binaries on the
# same machine is left alone.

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

keep_desktop=0
force=0
for arg in "$@"; do
    case "$arg" in
        --keep-desktop) keep_desktop=1 ;;
        --force) force=1 ;;
        -h | --help)
            cat <<'USAGE'
Usage: scripts/stop-all-services.sh [--keep-desktop] [--force]

  --keep-desktop  Leave the Desktop Control Center running.
  --force         Terminate instead of waiting for a graceful close.
USAGE
            exit 0
            ;;
        *)
            echo "[ERROR] Unknown argument: $arg" >&2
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

echo "=========================================================="
echo "  Stopping TM Trading Services (Installation: $bin_dir)"
echo "=========================================================="

# Read the PIDs this installation recorded when it started the services.
tm_read_pids() {
    [ -f "$pid_file" ] || return 1
    if ! command -v jq >/dev/null 2>&1; then
        return 1
    fi
    tm_pid_api=$(jq -r '.api // empty' "$pid_file" 2>/dev/null || true)
    tm_pid_agent=$(jq -r '.agent // empty' "$pid_file" 2>/dev/null || true)
    tm_pid_desktop=$(jq -r '.desktop // empty' "$pid_file" 2>/dev/null || true)
    tm_pid_workers=$(jq -r '(.workers // []) | join(" ")' "$pid_file" 2>/dev/null || true)
    return 0
}

# Fallback discovery: processes whose executable path lives inside this bin directory.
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
    local role=$1 pattern=$2 recorded=$3
    local found=""
    local pid
    if [ -n "$recorded" ] && tm_pid_alive "$recorded"; then
        found="$recorded"
    fi
    for pid in $(tm_scan_role "$pattern"); do
        tm_pid_alive "$pid" || continue
        tm_in_list "$pid" "$found" && continue
        found="$found $pid"
    done
    printf '%s' "${found# }"
}

tm_read_pids || true

api_pids=$(tm_collect api "tm-trading-management-api" "${tm_pid_api:-}")
agent_pids=$(tm_collect agent "tm-trading-agent" "${tm_pid_agent:-}")
desktop_pids=$(tm_collect desktop "tm-trading-desktop" "${tm_pid_desktop:-}")
worker_pids=$(tm_collect worker "tm-trading-.*-worker" "${tm_pid_workers:-}")

all_pids="$api_pids $agent_pids $desktop_pids $worker_pids"
if [ -z "${all_pids// /}" ]; then
    echo "[INFO] No running TM Trading processes found from $bin_dir."
    [ -f "$pid_file" ] && rm -f "$pid_file"
    exit 0
fi

echo "[INFO] Discovered processes belonging to this installation:"
for pid in $api_pids; do echo "  - PID $pid: Management API"; done
for pid in $agent_pids; do echo "  - PID $pid: Host Agent"; done
for pid in $desktop_pids; do echo "  - PID $pid: Desktop Control Center"; done
for pid in $worker_pids; do echo "  - PID $pid: Worker"; done

tm_stop_role() {
    local label=$1
    local pids=$2
    local pid
    if [ -z "$pids" ]; then
        echo "  $label is not running."
        return 0
    fi
    for pid in $pids; do
        if [ "$force" = "1" ]; then
            echo "[INFO] Terminating $label ($pid)"
            kill -KILL "$pid" 2>/dev/null || true
        else
            tm_stop_process "$pid" "$label"
        fi
    done
}

echo
echo "[1/4] Stopping Desktop Control Center..."
if [ "$keep_desktop" = "1" ] && [ -n "$desktop_pids" ]; then
    echo "  Keeping Desktop Control Center running (--keep-desktop specified)."
else
    tm_stop_role "Desktop" "$desktop_pids"
fi

echo
echo "[2/4] Signaling Host Agent to stop and drain workers..."
tm_stop_role "Host Agent" "$agent_pids"

echo
echo "[3/4] Checking worker processes..."
workers_drained=0
for _ in $(seq 1 20); do
    remaining=$(tm_scan_role "tm-trading-.*-worker")
    if [ -z "$remaining" ]; then
        workers_drained=1
        break
    fi
    sleep 0.5
done

if [ "$workers_drained" = "1" ]; then
    echo "  [PASS] All worker processes exited cleanly."
else
    echo "  [WARN] Worker(s) did not exit within the drain window; terminating..."
    tm_stop_role "Worker" "$remaining"
fi

echo
echo "[4/4] Stopping Management API..."
tm_stop_role "Management API" "$api_pids"

[ -f "$pid_file" ] && rm -f "$pid_file"

still_alive=""
for pid in $all_pids; do
    tm_pid_alive "$pid" && still_alive="$still_alive $pid"
done

if [ -z "$still_alive" ]; then
    echo
    echo "[PASS] All TM Trading services have stopped."
else
    echo
    echo "[WARN] Processes still active:$still_alive"
fi

echo "=========================================================="
exit 0
