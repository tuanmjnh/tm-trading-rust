#!/usr/bin/env bash
# POSIX-compatible counterpart of scripts/lib/load-env.ps1.
#
# This is the only .env parser used by non-Windows scripts in this repository.
# Launchers source this file instead of writing their own parser, so the same
# file and the same rules apply whether the stack is started from a terminal,
# a CI job, or a double-clicked launcher.
#
# Documented parsing policy (identical to the PowerShell loader):
#   - Blank lines and lines whose first non-whitespace character is '#' are ignored.
#   - A leading 'export ' prefix is accepted and removed.
#   - Only the first '=' on a line is a delimiter, so any later '=' stays in the value.
#   - The name and the value are trimmed of surrounding whitespace.
#   - A value is trimmed. A single pair of matching surrounding quotes is removed.
#     Interior quotes, spaces, '#' and '=' are literal: there is no inline-comment rule,
#     so a secret may contain '#' without being silently truncated.
#   - A variable name must match ^[A-Za-z_][A-Za-z0-9_]*$. An empty name, a missing
#     delimiter, or an invalid name fails with the 1-based line number.
#   - A repeated name keeps the last definition and reports both line numbers by name.
#   - The whole file is validated before anything is exported, so a malformed line
#     leaves the process environment untouched.
#   - Values are never written to a stream. Errors name a variable, never its value.
#
# Documented precedence:
#   process environment > .env file > safe default supplied by the caller.
#
# Usage:
#   . scripts/lib/load-env.sh
#   tm_load_env "$repo_root"
#   tm_env_value TM_TRADING_API_URL 'http://127.0.0.1:8787'

# Configuration errors use the same exit code as the worker EX_CONFIG convention.
TM_ENV_EXIT_CONFIGURATION=78

tm_trim() {
    local value=$1
    printf '%s' "$value" | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//'
}

tm_is_valid_env_name() {
    local candidate=$1
    case "$candidate" in
        [A-Za-z_]*) : ;;
        *) return 1 ;;
    esac
    local remainder=${candidate//[A-Za-z0-9_]/}
    [ -z "$remainder" ]
}

tm_is_secret_env_name() {
    local candidate=$1
    case "$candidate" in
        *TOKEN | *SECRET | *PASSWORD | *PASSPHRASE | *CREDENTIAL | *AUTH | *APIKEY | *API_KEY | *KEY | *DSN | *URI)
            return 0
            ;;
    esac
    case "$candidate" in
        *[[:lower:]]*) : ;;
        *) return 1 ;;
    esac
    local lowered
    lowered=$(printf '%s' "$candidate" | tr '[:upper:]' '[:lower:]')
    case "$lowered" in
        *token | *secret | *password | *passphrase | *credential | *auth | *apikey | *api_key | *key | *dsn | *uri)
            return 0
            ;;
    esac
    return 1
}

tm_env_locate_file() {
    local walk=${1:-$PWD}
    local parent
    while [ -n "$walk" ]; do
        if [ -f "$walk/.env" ]; then
            printf '%s' "$walk/.env"
            return 0
        fi
        parent=$(dirname "$walk")
        if [ -z "$parent" ] || [ "$parent" = "$walk" ]; then
            break
        fi
        walk=$parent
    done
    return 1
}

# Records one definition while parsing, keeping the last definition and remembering where it came from.
# Names and line numbers only: no value is stored here.
tm_record_definition() {
    local name=$1
    local definition_line=$2
    local previous_line=""
    local entry
    for entry in $tm_env_origins; do
        case "$entry" in
            "$name@"*) previous_line=${entry#"$name@"} ;;
        esac
    done

    if [ -n "$previous_line" ]; then
        tm_duplicate_names="$tm_duplicate_names $name@$previous_line@$definition_line"
    else
        tm_seen_names="$tm_seen_names $name"
    fi
    tm_env_origins="$tm_env_origins $name@$definition_line"
}

# Echoes one raw line without its blank/comment/export decoration, or nothing when the
# line carries no assignment. The caller owns the line number and the first-line flag.
tm_normalize_line() {
    local work=${1%$'\r'}
    if [ "$2" = "1" ]; then
        work=${work#$'\xef\xbb\xbf'}
    fi
    work=$(tm_trim "$work")
    [ -z "$work" ] && return 0
    case "$work" in
        '#'*) return 0 ;;
    esac
    local prefix
    prefix=$(printf '%s' "$work" | cut -c1-7)
    case "$prefix" in
        [Ee][Xx][Pp][Oo][Rr][Tt]" ") work=$(tm_trim "${work#???????}") ;;
    esac
    printf '%s' "$work"
}

# Parses one normalized NAME=value line into tm_parsed_name and tm_parsed_value.
# On malformed input it reports the 1-based line number and returns the exit code.
tm_parse_assignment() {
    local line=$1
    local line_number=$2
    case "$line" in
        *=*) : ;;
        *)
            tm_configuration_failure "Configuration file '$tm_current_file' line $line_number : missing '=' delimiter."
            return $TM_ENV_EXIT_CONFIGURATION
            ;;
    esac

    local name
    name=$(tm_trim "${line%%=*}")
    if [ -z "$name" ]; then
        tm_configuration_failure "Configuration file '$tm_current_file' line $line_number : empty variable name."
        return $TM_ENV_EXIT_CONFIGURATION
    fi
    if ! tm_is_valid_env_name "$name"; then
        tm_configuration_failure "Configuration file '$tm_current_file' line $line_number : invalid variable name '$name'."
        return $TM_ENV_EXIT_CONFIGURATION
    fi

    local value
    value=$(tm_trim "${line#*=}")
    case "$value" in
        \"*\" | \'*\')
            value=${value#?}
            value=${value%?}
            ;;
    esac

    tm_parsed_name=$name
    tm_parsed_value=$value
    return 0
}

# Reads one environment file and exports the names it defines.
# A name already present in the process environment is reported as shadowed and left untouched.
tm_load_env() {
    local start_directory=${1:-$PWD}
    local explicit_file=${2:-}
    local candidate

    if [ -n "$explicit_file" ]; then
        case "$explicit_file" in
            /*) candidate=$explicit_file ;;
            *) candidate="$start_directory/$explicit_file" ;;
        esac
        if [ ! -f "$candidate" ]; then
            tm_configuration_failure "Configuration file not found: $candidate"
            return $TM_ENV_EXIT_CONFIGURATION
        fi
    else
        candidate=$(tm_env_locate_file "$start_directory") || return 0
    fi

    local line_number=0
    local is_first_line=1
    local parse_error=0
    local normalized=""
    tm_current_file=$candidate
    tm_seen_names=""
    tm_env_origins=""
    tm_duplicate_names=""

    # First pass: validate every line and record origins before exporting anything,
    # so a malformed file cannot leave a half-applied environment behind.
    while IFS= read -r raw_line || [ -n "$raw_line" ]; do
        line_number=$((line_number + 1))
        normalized=$(tm_normalize_line "$raw_line" "$is_first_line")
        is_first_line=0
        [ -z "$normalized" ] && continue
        if ! tm_parse_assignment "$normalized" "$line_number"; then
            parse_error=$TM_ENV_EXIT_CONFIGURATION
            break
        fi
        tm_record_definition "$tm_parsed_name" "$line_number"
    done <"$candidate"

    if [ "$parse_error" -ne 0 ]; then
        return "$parse_error"
    fi

    # Shadowing is decided against the untouched process environment: a name the
    # caller already carries wins over the file, even when the file repeats it.
    local shadowed_names=""
    local checked_name=""
    for checked_name in $tm_seen_names; do
        local already_set=""
        eval "already_set=\${$checked_name+x}"
        if [ -n "$already_set" ]; then
            shadowed_names="$shadowed_names $checked_name"
        fi
    done

    # Second pass: apply the definitions. Repeated names simply overwrite, so the
    # last definition in the file is the one that survives.
    line_number=0
    is_first_line=1
    while IFS= read -r raw_line || [ -n "$raw_line" ]; do
        line_number=$((line_number + 1))
        normalized=$(tm_normalize_line "$raw_line" "$is_first_line")
        is_first_line=0
        [ -z "$normalized" ] && continue
        tm_parse_assignment "$normalized" "$line_number" || return $TM_ENV_EXIT_CONFIGURATION
        case " $shadowed_names " in
            *" $tm_parsed_name "*) continue ;;
        esac
        export "$tm_parsed_name=$tm_parsed_value"
    done <"$candidate"

    local applied_count=0
    local applied_name=""
    for applied_name in $tm_seen_names; do
        case " $shadowed_names " in
            *" $applied_name "*) : ;;
            *) applied_count=$((applied_count + 1)) ;;
        esac
    done

    if [ "${TM_ENV_QUIET:-0}" != "1" ]; then
        echo "[OK] Loaded $applied_count configuration value(s) from $candidate"
        if [ -n "$tm_duplicate_names" ]; then
            local entry=""
            for entry in $tm_duplicate_names; do
                local dup_name=""
                local dup_replaced=""
                local dup_kept=""
                dup_name=$(printf '%s' "$entry" | cut -d'@' -f1)
                dup_replaced=$(printf '%s' "$entry" | cut -d'@' -f2)
                dup_kept=$(printf '%s' "$entry" | cut -d'@' -f3)
                echo "[WARN] $dup_name is defined twice (line $dup_replaced, kept line $dup_kept)."
            done
        fi
        if [ -n "$shadowed_names" ]; then
            local shadowed_display
            shadowed_display=$(printf '%s' "${shadowed_names# }" | sed 's/ /, /g')
            echo "[INFO] Kept the process environment for: $shadowed_display"
        fi
    fi
    return 0
}

tm_env_value() {
    local name=$1
    local fallback=${2:-}
    if ! tm_is_valid_env_name "$name"; then
        tm_configuration_failure "Invalid variable name '$name'." >&2
        return $TM_ENV_EXIT_CONFIGURATION
    fi
    local current=""
    eval "current=\${$name:-}"
    local trimmed
    trimmed=$(tm_trim "$current")
    if [ -z "$trimmed" ]; then
        printf '%s' "$fallback"
        return 0
    fi
    printf '%s' "$current"
}

tm_env_missing() {
    # Prints the missing names only. Values are never printed.
    local name=""
    for name in $*; do
        if ! tm_is_valid_env_name "$name"; then
            tm_configuration_failure "Invalid variable name '$name'."
            return $TM_ENV_EXIT_CONFIGURATION
        fi
        local current=""
        eval "current=\${$name:-}"
        local trimmed
        trimmed=$(tm_trim "$current")
        if [ -z "$trimmed" ]; then
            printf '%s\n' "$name"
        fi
    done
}

tm_assert_env_required() {
    local context="the requested run"
    local names=""
    local context_mode=0
    local argument=""
    for argument in "$@"; do
        if [ "$argument" = "--context" ]; then
            context_mode=1
            continue
        fi
        if [ "$context_mode" = "1" ]; then
            context=$argument
            context_mode=0
            continue
        fi
        names="$names $argument"
    done

    local missing
    missing=$(tm_env_missing $names)
    if [ -z "$missing" ]; then
        return 0
    fi
    local missing_name=""
    for missing_name in $missing; do
        echo "[ERROR] $missing_name is not set. Define it in .env for $context." >&2
    done
    return $TM_ENV_EXIT_CONFIGURATION
}

tm_env_summary() {
    local name=""
    for name in $*; do
        local value
        value=$(tm_env_value "$name" "")
        if [ -z "$value" ]; then
            printf '  %s = [not set]\n' "$name"
        elif tm_is_secret_env_name "$name"; then
            printf '  %s = [set]\n' "$name"
        else
            printf '  %s = %s\n' "$name" "$value"
        fi
    done
}

tm_configuration_failure() {
    echo "[ERROR] $1" >&2
    return $TM_ENV_EXIT_CONFIGURATION
}
