# Shared preflight checks for the TM Trading Rust launchers on POSIX shells.
#
# Source this file after scripts/lib/load-env.sh and scripts/lib/runtime.sh:
#
#   . "$REPO_ROOT/scripts/lib/load-env.sh"
#   . "$REPO_ROOT/scripts/lib/runtime.sh"
#   . "$REPO_ROOT/scripts/lib/preflight.sh"
#
# start-all-services.sh, status-services.sh and the doctor read the same answers
# about the same machine from here, so a prerequisite cannot be reported one way
# by the launcher and another way by the diagnostic.
#
# A preflight is not a readiness signal. Nothing here decides whether a service
# is ready; GET /api/v1/health does. A preflight names a prerequisite before a
# process starts, so a failure points at the prerequisite instead of at a process.
#
# Diagnostics never carry a secret. A connection URI is reported as host and port,
# with the userinfo between the scheme and the host dropped rather than masked.
#
# Each check reports PASS, WARN, FAIL or UNKNOWN. UNKNOWN is reported when the
# shell cannot ask the question at all, which is a different answer from a failed
# check and is never collapsed into one.

# The Edge Update client key WebView2 registers itself under, mirrored from
# scripts/lib/preflight.ps1 and apps/desktop/src/webview2_check.rs so every
# implementation agrees on what "installed" means.
TM_WEBVIEW2_CLIENT_KEY='{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
TM_WEBVIEW2_REGISTRY_KEYS="HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\$TM_WEBVIEW2_CLIENT_KEY HKLM\\SOFTWARE\\Microsoft\\EdgeUpdate\\Clients\\$TM_WEBVIEW2_CLIENT_KEY HKCU\\Software\\Microsoft\\EdgeUpdate\\Clients\\$TM_WEBVIEW2_CLIENT_KEY"
TM_MINIMUM_WEBVIEW2_MAJOR=100

tm_preflight_row() {
  local status=$1 check=$2 detail=$3
  tm_preflight_rows="$tm_preflight_rows$status|$check|$detail
"
  if [ "$status" = "FAIL" ]; then
    tm_preflight_fail_count=$((tm_preflight_fail_count + 1))
  fi
  echo "[$status] $check${detail:+ - $detail}"
}

tm_check_webview2() {
  local key value version
  tm_webview2_available=0
  command -v reg >/dev/null 2>&1 || return 1
  tm_webview2_available=1
  for key in $TM_WEBVIEW2_REGISTRY_KEYS; do
    value=$(reg query "$key" //v pv 2>/dev/null | sed -n 's/^[[:space:]]*pv[[:space:]]*REG_SZ[[:space:]]*//p')
    if [ -n "$value" ]; then
      tm_webview2_version=$(printf '%s' "$value" | tr -d '[:space:]')
      return 0
    fi
  done
  tm_webview2_version=""
  return 1
}

tm_version_major() {
  local version=$1
  printf '%s' "$version" | sed -n 's/^\([0-9][0-9]*\).*/\1/p'
}

# Confirms the account running the launcher can create and write this directory.
# The probe file is removed again, so a writability check never leaves state
# behind. The directory itself is kept, because the launcher needs it anyway.
tm_check_directory_writable() {
  local directory=$1 probe
  mkdir -p "$directory" 2>/dev/null || return 1
  probe="$directory/.write-probe"
  if ! printf 'probe' >"$probe" 2>/dev/null; then
    return 1
  fi
  rm -f "$probe" 2>/dev/null
  return 0
}

# Splits a connection URI into scheme, host and port, matching Get-TmUriEndpoint.
# Everything between the scheme and the host is discarded, because that is where a
# MongoDB URI carries its credential. Replica-set and multi-host URIs report the
# first host. Sets tm_uri_scheme, tm_uri_host and tm_uri_port; an empty URI clears
# all three.
tm_uri_endpoint() {
  local uri=$1 rest authority host_list first host_name port=""
  tm_uri_scheme=""
  tm_uri_host=""
  tm_uri_port=""
  rest=$(printf '%s' "$uri" | tr -d '[:space:]')
  [ -n "$rest" ] || return 1

  tm_uri_scheme=$(printf '%s' "$rest" | sed -n 's#^\([A-Za-z][A-Za-z0-9+.-]*\)://.*#\1#p')
  rest=$(printf '%s' "$rest" | sed 's#^[A-Za-z][A-Za-z0-9+.-]*://##')

  authority=$(printf '%s' "$rest" | sed 's#[/?#].*##')
  host_list=${authority##*@}
  first=${host_list%%,*}

  case "$first" in
  '['*)
    host_name=$(printf '%s' "$first" | sed -n 's/^\(\[[^]]*\]\).*/\1/p')
    port=$(printf '%s' "$first" | sed -n 's/^\[[^]]*\]:\(.*\)$/\1/p')
    ;;
  *)
    host_name=${first%%:*}
    port=$(printf '%s' "$first" | sed -n 's/^[^:]*:\(.*\)$/\1/p')
    ;;
  esac
  tm_uri_host=$host_name
  tm_uri_port=$port
  [ -n "$tm_uri_host" ] || return 1
  return 0
}

# Reports whether a TCP endpoint accepts a connection within the window. Sets
# tm_tcp_available to 0 when this machine has no way to ask at all, so a missing
# capability reports UNKNOWN instead of a refusal, and sets tm_tcp_result to
# reachable, refused, or timeout: a connection that was refused and one that never
# answered are different answers. bash is named explicitly because /dev/tcp is a bash
# feature rather than a POSIX one. MongoDB accepting a socket does not mean the API is
# ready, and no caller here uses this as a readiness signal.
tm_tcp_endpoint() {
  local host=$1 port=$2 window=${3:-3} pid waited rc
  tm_tcp_available=1
  tm_tcp_result=""
  [ -n "$host" ] || return 1
  case "$port" in
  '' | 0 | *[!0-9]*) return 1 ;;
  esac
  if ! command -v bash >/dev/null 2>&1; then
    tm_tcp_available=0
    return 1
  fi

  if command -v timeout >/dev/null 2>&1; then
    rc=0
    timeout "$window" bash -c 'exec 3<>"/dev/tcp/$1/$2"' _ "$host" "$port" 2>/dev/null || rc=$?
    case "$rc" in
    0) tm_tcp_result="reachable" ;;
    124) tm_tcp_result="timeout" ;;
    *) tm_tcp_result="refused" ;;
    esac
    [ "$tm_tcp_result" = "reachable" ] || return 1
    return 0
  fi

  # Without a timeout command the probe is polled here. The whole probe is a command
  # substitution so that a probe which had to be abandoned does not leave the shell's
  # own job message in the launcher output.
  tm_tcp_result=$(
    (bash -c 'exec 3<>"/dev/tcp/$1/$2"' _ "$host" "$port" 2>/dev/null && exit 0) &
    pid=$!
    waited=0
    while kill -0 "$pid" 2>/dev/null && [ "$waited" -lt "$window" ]; do
      sleep 1
      waited=$((waited + 1))
    done
    if kill -0 "$pid" 2>/dev/null; then
      kill -TERM "$pid" 2>/dev/null
      sleep 1
      kill -0 "$pid" 2>/dev/null && kill -KILL "$pid" 2>/dev/null
      echo timeout
    else
      rc=0
      wait "$pid" 2>/dev/null || rc=$?
      if [ "$rc" -eq 0 ]; then echo reachable; else echo refused; fi
    fi
  ) 2>/dev/null
  case "$tm_tcp_result" in
  reachable) return 0 ;;
  refused | timeout) return 1 ;;
  esac
  tm_tcp_available=0
  return 1
}

# Runs the prerequisite checks every process start shares. Sets tm_preflight_rows
# to one "STATUS|CHECK|DETAIL" line per check, prints each row as it is produced,
# and sets tm_preflight_fail_count to the number of FAIL rows. A caller decides
# whether a WARN is acceptable, so this never exits.
#
# Usage: tm_run_preflight <bin-directory> <data-directory> <log-directory> [needs-desktop]
tm_run_preflight() {
  local bin_directory=$1 data_directory=$2 log_directory=$3 needs_desktop=${4:-1}
  local missing major directory
  tm_preflight_rows=""
  tm_preflight_fail_count=0

  # package.sh sets EXE_EXT for a Windows package; a POSIX run has no extension.
  tm_check_binary_inventory "$bin_directory" "${EXE_EXT:-}"
  if [ -z "${tm_missing_binaries// /}" ]; then
    tm_preflight_row PASS "Binary inventory" "${#TM_BINARY_NAMES[@]} of ${#TM_BINARY_NAMES[@]} executables in $bin_directory"
  else
    # shellcheck disable=SC2086  # tm_missing_binaries is intentionally a word list.
    set -- $tm_missing_binaries
    tm_preflight_row FAIL "Binary inventory" "$(( ${#TM_BINARY_NAMES[@]} - $# )) of ${#TM_BINARY_NAMES[@]} executables in $bin_directory. Missing: $*"
  fi

  if [ "$needs_desktop" = "1" ]; then
    if tm_check_webview2; then
      major=$(tm_version_major "$tm_webview2_version")
      if [ "${major:-0}" -lt "$TM_MINIMUM_WEBVIEW2_MAJOR" ]; then
        tm_preflight_row WARN "WebView2 runtime" "$tm_webview2_version is below the recommended major $TM_MINIMUM_WEBVIEW2_MAJOR"
      else
        tm_preflight_row PASS "WebView2 runtime" "$tm_webview2_version"
      fi
    elif [ "$tm_webview2_available" = "1" ]; then
      tm_preflight_row FAIL "WebView2 runtime" "Not registered. Install the Microsoft Edge WebView2 Evergreen Bootstrapper."
    else
      tm_preflight_row UNKNOWN "WebView2 runtime" "reg is not available in this shell, so the runtime cannot be verified here."
    fi
  fi

  for directory in "$data_directory" "$log_directory"; do
    if tm_check_directory_writable "$directory"; then
      tm_preflight_row PASS "Writable directory" "$directory"
    else
      tm_preflight_row FAIL "Writable directory" "Cannot create or write $directory"
    fi
  done

  return 0
}
