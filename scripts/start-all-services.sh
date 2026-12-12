#!/usr/bin/env bash
# ==============================================================================
# TM Trading Desktop & Services - Launcher (POSIX)
# Supports: Linux (x86_64, aarch64), macOS (Intel, Apple Silicon)
#
# Startup order (docs/TM-TRADING-RUST-UPGRADE-IMPLEMENTATION-BRIEF-2026-12-07.md §3.5):
# load and validate configuration -> preflight -> start the Management API against
# MongoDB -> wait for GET /api/v1/health -> start the Host Agent -> wait for its
# service snapshots -> launch the Desktop. Shutdown is the reverse, through
# stop-all-services.sh.
#
# Every helper from scripts/lib is called directly, never through a command
# substitution: these helpers report through variables only, so capturing their
# stdout would discard the result.
# ==============================================================================

set -euo pipefail

# 1. Resolve paths
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [ -f "${SCRIPT_DIR}/lib/runtime.sh" ]; then
  SCRIPTS_DIR="${SCRIPT_DIR}"
  ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
elif [ -f "${SCRIPT_DIR}/scripts/lib/runtime.sh" ]; then
  SCRIPTS_DIR="${SCRIPT_DIR}/scripts"
  ROOT_DIR="${SCRIPT_DIR}"
else
  SCRIPTS_DIR="${SCRIPT_DIR}/scripts"
  ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
fi

# Source canonical libraries
# shellcheck source=scripts/lib/load-env.sh
. "${SCRIPTS_DIR}/lib/load-env.sh"
# shellcheck source=scripts/lib/runtime.sh
. "${SCRIPTS_DIR}/lib/runtime.sh"
# shellcheck source=scripts/lib/preflight.sh
. "${SCRIPTS_DIR}/lib/preflight.sh"

EXIT_CONFIG="${TM_ENV_EXIT_CONFIGURATION}"
EXIT_ERROR="${TM_RUNTIME_EXIT_ERROR}"

usage() {
  cat <<'EOF'
Usage: scripts/start-all-services.sh [options]

  --env-file <path>          Configuration file to load instead of searching for .env
  --api-url <url>            Management API base URL to use for readiness checks
  --no-desktop               Start the services without launching the Desktop
  --allow-degraded-start     Keep the services running when the Agent reports no snapshots
  -h, --help                 Show this help

Exit codes: 0 success, 1 runtime failure, 78 configuration problem.
EOF
}

env_file=""
api_url_override=""
with_desktop=1
allow_degraded_start=0

while [ $# -gt 0 ]; do
  case "$1" in
    --env-file)
      env_file=${2:-}
      [ -n "$env_file" ] || { echo "[ERROR] --env-file requires a path." >&2; exit "$EXIT_CONFIG"; }
      shift 2
      ;;
    --api-url)
      api_url_override=${2:-}
      [ -n "$api_url_override" ] || { echo "[ERROR] --api-url requires a URL." >&2; exit "$EXIT_CONFIG"; }
      shift 2
      ;;
    --no-desktop)
      with_desktop=0
      shift
      ;;
    --allow-degraded-start)
      allow_degraded_start=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "[ERROR] Unknown argument: $1" >&2
      usage >&2
      exit 1
      ;;
  esac
done

# 2. Locate binaries and directories
if [ -d "${ROOT_DIR}/bin" ] && [ -f "${ROOT_DIR}/bin/tm-trading-management-api" ]; then
  BIN_DIR="${ROOT_DIR}/bin"
elif [ -d "${ROOT_DIR}/target/release" ] && [ -f "${ROOT_DIR}/target/release/tm-trading-management-api" ]; then
  BIN_DIR="${ROOT_DIR}/target/release"
elif [ -d "${ROOT_DIR}/target/debug" ] && [ -f "${ROOT_DIR}/target/debug/tm-trading-management-api" ]; then
  BIN_DIR="${ROOT_DIR}/target/debug"
else
  BIN_DIR="${ROOT_DIR}/bin"
fi

DATA_DIR="${ROOT_DIR}/data"
mkdir -p "${DATA_DIR}"

# tm_prepare_log_directory sets TM_LOG_DIRECTORY and the HTTP body scratch file; it
# prints nothing, so the value is read from the variable it sets.
tm_prepare_log_directory "${ROOT_DIR}/logs"
LOG_DIR="${TM_LOG_DIRECTORY}"

# 3. Load configuration before resolving anything that reads it
if [ -n "$env_file" ]; then
  tm_load_env "$ROOT_DIR" "$env_file" || exit $?
else
  tm_load_env "$ROOT_DIR" "" || exit $?
fi

tm_agent_directories "" "" "${BIN_DIR}" "${DATA_DIR}/agent"
STATE_DIR="${tm_agent_state_dir}"
mkdir -p "${STATE_DIR}"

echo "=========================================================="
echo "  TM Trading Desktop & Services - Launcher"
echo "=========================================================="
echo "[INFO] Root directory:   ${ROOT_DIR}"
echo "[INFO] Binary directory: ${BIN_DIR}"
echo "[INFO] Log directory:    ${LOG_DIR}"
echo "[INFO] State directory:  ${STATE_DIR}"

# Set safe defaults. An exported process value or a .env definition always wins.
tm_set_default "TM_TRADING_API_BIND" "127.0.0.1:8787"
tm_set_default "TM_TRADING_API_URL" "http://127.0.0.1:8787"
tm_set_default "TM_TRADING_LOCAL_API_SUBJECT" "local-operator"
tm_set_default "TM_TRADING_STORE" "mongodb"
tm_set_default "TM_DATABASE_URI" "mongodb://127.0.0.1:27017"
tm_set_default "TM_DATABASE_NAME" "tm-trading-rust"
tm_set_default "TM_LOG_FORMAT" "compact"
tm_set_default "RUST_LOG" "info,tm_trading_desktop=info"
tm_set_default "TM_TRADING_LOCALE" "vi"

if [ -n "$api_url_override" ]; then
  export TM_TRADING_API_URL="$api_url_override"
fi
EFFECTIVE_API_URL="${TM_TRADING_API_URL}"

# Validate required tokens. Names only are reported; values never are.
if ! tm_assert_env_required --context "start-all-services" \
    TM_TRADING_LOCAL_API_TOKEN TM_TRADING_AGENT_TOKEN; then
  echo "[INFO] Copy .env.example to .env and configure the required tokens." >&2
  exit "$EXIT_CONFIG"
fi

# Validate storage setting
if [ "${TM_TRADING_STORE}" != "mongodb" ]; then
  echo "[ERROR] TM_TRADING_STORE is '${TM_TRADING_STORE}'. Packaged runtime requires 'mongodb'." >&2
  exit "$EXIT_CONFIG"
fi

# 4. Preflight verification
echo ""
echo "[1/5] Running runtime preflight checks..."
# tm_run_preflight never exits; a caller decides whether a WARN is acceptable.
tm_run_preflight "${BIN_DIR}" "${DATA_DIR}" "${LOG_DIR}" "${with_desktop}"
if [ "${tm_preflight_fail_count}" -gt 0 ]; then
  echo "[ERROR] Preflight checks failed. Fix the issues above before starting." >&2
  exit "$EXIT_ERROR"
fi
echo "[PASS] Preflight checks passed."

# Check MongoDB connectivity. A TCP probe answers reachability only; it is never used
# as a readiness signal, and a probe the machine cannot make is reported UNKNOWN.
mongo_uri=$(tm_env_value TM_DATABASE_URI "")
if [ -n "$mongo_uri" ]; then
  if tm_uri_endpoint "$mongo_uri"; then
    # mongodb:// with no port means the driver default, not an unknown endpoint.
    mongo_port="${tm_uri_port:-27017}"
    if tm_tcp_endpoint "${tm_uri_host}" "${mongo_port}" 3; then
      echo "  [PASS] MongoDB reachable at ${tm_uri_host}:${mongo_port}"
    else
      case "${tm_tcp_result}" in
        refused)
          echo "  [WARN] MongoDB at ${tm_uri_host}:${mongo_port} refused the connection."
          ;;
        timeout)
          echo "  [WARN] MongoDB at ${tm_uri_host}:${mongo_port} did not answer in time."
          ;;
        *)
          echo "  [UNKNOWN] MongoDB reachability at ${tm_uri_host}:${mongo_port} could not be probed on this host."
          ;;
      esac
      echo "          The Management API confirms storage readiness on startup."
    fi
  else
    echo "  [UNKNOWN] TM_DATABASE_URI has no host to probe."
  fi
fi

# 5. Start or connect to Management API
echo ""
echo "[2/5] Checking Management API..."
API_EXE="${BIN_DIR}/tm-trading-management-api"
api_preexisting=false
API_PID=""

tm_http_request GET "${EFFECTIVE_API_URL}/api/v1/health/liveness" ""
if [ "${tm_http_status}" = "200" ]; then
  api_preexisting=true
  echo "[INFO] Management API is already running at ${EFFECTIVE_API_URL} (HTTP 200)"
else
  if [ ! -f "${API_EXE}" ]; then
    echo "[ERROR] Management API executable not found: ${API_EXE}" >&2
    exit "$EXIT_ERROR"
  fi
  echo "[INFO] Starting Management API in background..."
  # The API reads its store choice from TM_TRADING_STORE, already exported above; it
  # takes no command-line arguments.
  tm_start_owned_process "${API_EXE}" api "${LOG_DIR}"
  API_PID="${tm_started_pid}"
  echo "[INFO] Management API started with PID ${API_PID}"

  echo "[INFO] Waiting for API readiness at ${EFFECTIVE_API_URL}/api/v1/health..."
  if ! tm_wait_api_health "${EFFECTIVE_API_URL}" "${API_PID}" 40; then
    if [ "${tm_health_result}" = "exited" ]; then
      echo "[ERROR] The Management API exited before it became ready." >&2
    else
      echo "[ERROR] The Management API is not ready (HTTP ${tm_health_status})." >&2
      if [ "${tm_health_liveness_ok}" = "1" ]; then
        echo "[ERROR] The process is alive but its storage is not ready, so this run is not a success." >&2
        echo "[ERROR] Check that MongoDB answers the host and port named by TM_DATABASE_URI." >&2
      fi
      if [ -n "${tm_health_body}" ]; then
        echo "[INFO] Response: ${tm_health_body}"
      fi
    fi
    echo "[ERROR] Inspect log output at: ${LOG_DIR}/api.err.log" >&2
    tm_stop_process "${API_PID}" "Management API"
    exit "$EXIT_ERROR"
  fi
  echo "[PASS] Management API is healthy (HTTP 200)"
fi

# 6. Start Host Agent
echo ""
echo "[3/5] Starting Host Agent..."
AGENT_EXE="${BIN_DIR}/tm-trading-agent"
if [ ! -f "${AGENT_EXE}" ]; then
  echo "[ERROR] Host Agent executable not found: ${AGENT_EXE}" >&2
  if [ -n "${API_PID}" ]; then
    tm_stop_process "${API_PID}" "Management API"
  fi
  exit "$EXIT_ERROR"
fi
export TM_WORKER_DIR="${tm_agent_worker_dir}"
export TM_AGENT_STATE_DIR="${STATE_DIR}"

tm_start_owned_process "${AGENT_EXE}" agent "${LOG_DIR}" --api-url "${EFFECTIVE_API_URL}" --start all
AGENT_PID="${tm_started_pid}"
echo "[INFO] Host Agent started with PID ${AGENT_PID}"

# 7. Wait for Agent heartbeat & service snapshots
echo ""
echo "[4/5] Waiting for Host Agent heartbeat and service readiness..."
user_token=$(tm_env_value TM_TRADING_LOCAL_API_TOKEN "")
snapshots_ok=0
if ! tm_get_service_snapshots "${EFFECTIVE_API_URL}" "${user_token}" "${AGENT_PID}" 40; then
  if [ "${tm_snapshot_result}" = "agent-exited" ]; then
    echo "[ERROR] The Host Agent exited before it reported service state." >&2
    echo "[ERROR] Inspect Agent log at: ${LOG_DIR}/agent.err.log" >&2
    tm_stop_process "${AGENT_PID}" "Host Agent"
    if [ -n "${API_PID}" ]; then
      tm_stop_process "${API_PID}" "Management API"
    fi
    exit "$EXIT_ERROR"
  elif [ "${tm_snapshot_result}" = "missing-token" ]; then
    echo "[ERROR] No user token is available to read service state." >&2
  else
    echo "[WARN] No service snapshots received (HTTP ${tm_snapshot_status})."
  fi
  if [ "${allow_degraded_start}" != "1" ]; then
    echo "[ERROR] Degraded startup is not permitted. Pass --allow-degraded-start to proceed anyway." >&2
    tm_stop_process "${AGENT_PID}" "Host Agent"
    if [ -n "${API_PID}" ]; then
      tm_stop_process "${API_PID}" "Management API"
    fi
    exit "$EXIT_ERROR"
  fi
  echo "[WARN] Continuing in degraded mode because --allow-degraded-start was passed."
else
  snapshots_ok=1
  tm_show_service_snapshots "$tm_service_json" "scripts/stop-all-services.sh && scripts/start-all-services.sh"
fi

# 8. Launch Desktop Control Center
DESKTOP_PID=""
if [ "${with_desktop}" = "1" ]; then
  echo ""
  echo "[5/5] Launching TM Trading Desktop Control Center..."
  DESKTOP_EXE="${BIN_DIR}/tm-trading-desktop"
  if [ -f "${DESKTOP_EXE}" ]; then
    tm_start_owned_process "${DESKTOP_EXE}" desktop "${LOG_DIR}"
    DESKTOP_PID="${tm_started_pid}"
    echo "[PASS] TM Trading Desktop Control Center launched (PID ${DESKTOP_PID})."
  else
    echo "[WARN] Desktop executable not found: ${DESKTOP_EXE}"
  fi
else
  echo ""
  echo "[5/5] Desktop launch skipped (--no-desktop specified)."
  echo "[PASS] All backend services are running in background."
fi

# Record the PIDs this installation started, in the schema stop-all-services.sh and
# status-services.sh read. Only processes this run owns are recorded.
pid_tmp="${DATA_DIR}/pids.json.tmp"
{
  printf '{\n'
  printf '  "started_at": "%s",\n' "$(date -u +"%Y-%m-%dT%H:%M:%SZ")"
  printf '  "api_url": "%s",\n' "${EFFECTIVE_API_URL}"
  printf '  "api": %s,\n' "${API_PID:-0}"
  printf '  "api_preexisting": %s,\n' "${api_preexisting}"
  printf '  "agent": %s,\n' "${AGENT_PID:-0}"
  printf '  "desktop": %s,\n' "${DESKTOP_PID:-0}"
  printf '  "workers": []\n'
  printf '}\n'
} > "${pid_tmp}"
mv "${pid_tmp}" "${DATA_DIR}/pids.json"

echo ""
if [ "${snapshots_ok}" = "1" ]; then
  echo "[OK] Services are running. Use scripts/stop-all-services.sh to shut them down."
else
  echo "[WARN] Services are running in degraded mode. Use scripts/status-services.sh to inspect them."
fi
echo "=========================================================="

# A launcher that returns while the Desktop still runs would leave the recorded PIDs
# behind the shell. Wait so Ctrl+C here still reaches the child processes.
if [ -n "${DESKTOP_PID}" ]; then
  wait "${DESKTOP_PID}" || true
fi
exit 0
