#!/usr/bin/env bash
# ==============================================================================
# TM Trading Desktop Control Center - Launcher (POSIX)
# Connects Desktop UI to an already-running Management API server.
# ==============================================================================

set -euo pipefail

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

# shellcheck source=scripts/lib/load-env.sh
. "${SCRIPTS_DIR}/lib/load-env.sh"
# shellcheck source=scripts/lib/runtime.sh
. "${SCRIPTS_DIR}/lib/runtime.sh"
# shellcheck source=scripts/lib/preflight.sh
. "${SCRIPTS_DIR}/lib/preflight.sh"

EXIT_CONFIG="${TM_ENV_EXIT_CONFIGURATION}"
EXIT_ERROR="${TM_RUNTIME_EXIT_ERROR}"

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
Usage: scripts/start-desktop-only.sh [--env-file <path>] [--api-url <url>]

Starts only the Desktop Control Center against an already-running Management API.
Exit codes: 0 success, 1 runtime failure, 78 configuration problem.
USAGE
      exit 0
      ;;
    *)
      echo "[ERROR] Unknown argument: $1" >&2
      exit 1
      ;;
  esac
done

# Locate binaries
if [ -d "${ROOT_DIR}/bin" ] && [ -f "${ROOT_DIR}/bin/tm-trading-desktop" ]; then
  BIN_DIR="${ROOT_DIR}/bin"
elif [ -d "${ROOT_DIR}/target/release" ] && [ -f "${ROOT_DIR}/target/release/tm-trading-desktop" ]; then
  BIN_DIR="${ROOT_DIR}/target/release"
elif [ -d "${ROOT_DIR}/target/debug" ] && [ -f "${ROOT_DIR}/target/debug/tm-trading-desktop" ]; then
  BIN_DIR="${ROOT_DIR}/target/debug"
else
  BIN_DIR="${ROOT_DIR}/bin"
fi

DESKTOP_EXE="${BIN_DIR}/tm-trading-desktop"
if [ ! -f "${DESKTOP_EXE}" ]; then
  echo "[ERROR] Desktop executable not found: ${DESKTOP_EXE}" >&2
  exit "${EXIT_ERROR}"
fi

# Load configuration
tm_prepare_log_directory "${ROOT_DIR}/logs"
if [ -n "$env_file" ]; then
  if tm_load_env "${ROOT_DIR}" "$env_file"; then
    echo "[INFO] Loaded environment configuration from ${tm_current_file}."
  else
    exit $?
  fi
else
  tm_load_env "${ROOT_DIR}" ""
fi

tm_set_default "TM_TRADING_API_URL" "http://127.0.0.1:8787"
tm_set_default "TM_TRADING_LOCAL_API_SUBJECT" "local-operator"
tm_set_default "TM_LOG_FORMAT" "compact"
tm_set_default "RUST_LOG" "info,tm_trading_desktop=info"
tm_set_default "TM_TRADING_LOCALE" "vi"

if [ -n "$api_url_override" ]; then
  export TM_TRADING_API_URL="$api_url_override"
fi
EFFECTIVE_API_URL="${TM_TRADING_API_URL}"

# Verify local API token. Names only are reported; values never are.
tm_assert_env_required --context "start-desktop-only" TM_TRADING_LOCAL_API_TOKEN || exit "${EXIT_CONFIG}"

# Liveness only: a responsive API is not a ready API, and readiness is not this launcher's question.
tm_http_request GET "${EFFECTIVE_API_URL}/api/v1/health/liveness" ""
if [ "${tm_http_status}" = "200" ]; then
  echo "[INFO] Connected to Management API at ${EFFECTIVE_API_URL}"
else
  echo "[WARN] Management API at ${EFFECTIVE_API_URL} did not respond to the liveness probe (HTTP ${tm_http_status})."
  echo "       Desktop will start, but operations may fail until the API is online."
fi

echo "[INFO] Launching TM Trading Desktop Control Center..."
exec "${DESKTOP_EXE}"
