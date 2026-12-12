#!/usr/bin/env bash
# Tests for scripts/lib/load-env.sh. Run with: bash scripts/tests/load-env.sh
set -u

repo_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
# shellcheck source=scripts/lib/load-env.sh
. "$repo_root/scripts/lib/load-env.sh"

fixtures=$(mktemp -d)
# A second tree holds the cases that must see no .env in any ancestor.
isolated=$(mktemp -d)
trap 'rm -rf "$fixtures" "$isolated"' EXIT

failures=0
checks=0

report() {
    checks=$((checks + 1))
    if [ "$2" = "$3" ]; then
        echo "PASS  $1"
    else
        echo "FAIL  $1"
        echo "      expected: [$2]"
        echo "      observed: [$3]"
        failures=$((failures + 1))
    fi
}

# Loading must happen in the current shell, because tm_load_env exports into it.
# Every case therefore starts by clearing all names any fixture can define.
run_case() {
    unset TM_TRADING_API_URL EXPORTED_NAME SPACED_NAME QUOTED SINGLE_QUOTED RAW
    unset NO_INLINE DUPLICATED TM_TRADING_LOCALE A NO_TRAILING BLANK_NAME
    unset TOKEN_NAME PRESENT_TOKEN SUMMARY_TOKEN
    case "$1" in '') : ;; *) export "$1" ;; esac
    TM_ENV_QUIET=1
    tm_load_env "$fixtures" "$2"
}

# 1 - Blank lines, comment lines, and an export prefix are handled.
cat > "$fixtures/basic.env" <<'EOF'
# A leading comment

TM_TRADING_API_URL=http://127.0.0.1:8787
   # An indented comment
export EXPORTED_NAME=kept
  SPACED_NAME  =  padded value
EOF
run_case '' basic.env
report "comment and blank lines skipped, export prefix removed" \
    "http://127.0.0.1:8787|kept|padded value" \
    "${TM_TRADING_API_URL-}|${EXPORTED_NAME-}|${SPACED_NAME-}"

# 2 - Only the first '=' is a delimiter, and quotes are removed as one pair.
cat > "$fixtures/values.env" <<'EOF'
QUOTED="quoted value with = inside"
SINGLE_QUOTED='single quoted'
RAW=a=b=c
EOF
run_case '' values.env
report "first '=' only, quoted pair removed" \
    "quoted value with = inside|single quoted|a=b=c" \
    "${QUOTED-}|${SINGLE_QUOTED-}|${RAW-}"

# 3 - A '#' inside a value is literal: a secret is never truncated.
cat > "$fixtures/inline.env" <<'EOF'
NO_INLINE=first#second
EOF
run_case '' inline.env
report "no inline-comment truncation" "first#second" "${NO_INLINE-}"

# 4 - A repeated name keeps the last definition.
cat > "$fixtures/dup.env" <<'EOF'
DUPLICATED=first
DUPLICATED=second
EOF
run_case '' dup.env
report "duplicate name keeps the last definition" "second" "${DUPLICATED-}"

# 5 - The process environment wins over the file and is left untouched.
run_case 'TM_TRADING_API_URL=from-process' basic.env
report "process environment shadows the file" "from-process" "${TM_TRADING_API_URL-}"

# 6 - A missing-delimiter line fails with its line number and exits 78.
cat > "$fixtures/nodelim.env" <<'EOF'
TM_TRADING_LOCALE=vi
this line has no delimiter
EOF
observed=$(run_case '' nodelim.env 2>&1; echo "rc=$?")
report "missing delimiter reported by line number" \
    "[ERROR] Configuration file '$fixtures/nodelim.env' line 2 : missing '=' delimiter.
rc=78" "$observed"

# 7 - An empty name fails with its line number.
cat > "$fixtures/emptyname.env" <<'EOF'
=value with no name
EOF
observed=$(run_case '' emptyname.env 2>&1; echo "rc=$?")
report "empty variable name reported by line number" \
    "[ERROR] Configuration file '$fixtures/emptyname.env' line 1 : empty variable name.
rc=78" "$observed"

# 8 - An invalid name fails with its line number, never its value.
cat > "$fixtures/badname.env" <<'EOF'
TM_TRADING_LOCALE=vi
BAD NAME=value
EOF
observed=$(run_case '' badname.env 2>&1; echo "rc=$?")
report "invalid variable name reported by line number" \
    "[ERROR] Configuration file '$fixtures/badname.env' line 2 : invalid variable name 'BAD NAME'.
rc=78" "$observed"

# 9 - A single-character name is valid.
printf 'A=alpha\n' > "$fixtures/short.env"
run_case '' short.env
report "single-character variable name accepted" "alpha" "${A-}"

# 10 - A CRLF file parses, and a UTF-8 BOM on the first line does not poison the name.
printf '\xef\xbb\xbfTM_TRADING_LOCALE=vi\r\nSPACED_NAME=ok\r\n' > "$fixtures/crlf.env"
run_case '' crlf.env
report "UTF-8 BOM and CRLF tolerated" "vi|ok" "${TM_TRADING_LOCALE-}|${SPACED_NAME-}"

# 11 - A file with no trailing newline on its last line is still parsed.
printf 'NO_TRAILING=yes' > "$fixtures/noeol.env"
run_case '' noeol.env
report "last line without a newline parsed" "yes" "${NO_TRAILING-}"

# 12 - An explicit file that does not exist fails by path.
observed=$(run_case '' nope.env 2>&1; echo "rc=$?")
report "missing explicit file reported by path" \
    "[ERROR] Configuration file not found: $fixtures/nope.env
rc=78" "$observed"

# 13 - An implicit search finds the nearest .env by walking upward from the start directory.
mkdir -p "$fixtures/nested/deeper"
printf 'TM_TRADING_LOCALE=nn\n' > "$fixtures/.env"
unset TM_TRADING_LOCALE
TM_ENV_QUIET=1
tm_load_env "$fixtures/nested/deeper"
report "nearest .env found by walking upward" "nn" "${TM_TRADING_LOCALE-}"

# The miss must be searched from a tree that holds no .env at all, otherwise the
# walk finds the fixture .env created above and the case proves nothing.
mkdir -p "$isolated/emptydir"
observed=$(tm_load_env "$isolated/emptydir" 2>&1; echo "rc=$?")
report "no .env anywhere is not an error" "rc=0" "$observed"

# 14 - tm_env_value applies the caller default for a blank value.
printf 'BLANK_NAME=\nTM_TRADING_LOCALE=vi\n' > "$fixtures/blank.env"
run_case '' blank.env
report "blank value falls back to the caller default" \
    "fallback-value|vi" \
    "$(tm_env_value BLANK_NAME 'fallback-value')|$(tm_env_value TM_TRADING_LOCALE 'de')"

# 15 - A blank value from the file still counts as missing.
printf 'TOKEN_NAME=\n' > "$fixtures/secrets.env"
run_case '' secrets.env
observed=$(tm_assert_env_required TOKEN_NAME --context 'local startup' 2>&1; echo "rc=$?")
report "blank value reported as missing" \
    "[ERROR] TOKEN_NAME is not set. Define it in .env for local startup.
rc=78" "$observed"

# 15b - Required-name checks report names only, never values, and exit 78.
printf 'PRESENT_TOKEN=not-printed\n' > "$fixtures/present.env"
run_case '' present.env
observed=$(tm_assert_env_required PRESENT_TOKEN 2>&1; echo "rc=$?")
report "present required name passes and reveals nothing" "rc=0" "$observed"

# 16 - The summary prints [set] for credential-shaped names.
printf 'SUMMARY_TOKEN=not-printed\nTM_TRADING_LOCALE=vi\n' > "$fixtures/summary.env"
run_case '' summary.env
observed=$(tm_env_summary SUMMARY_TOKEN TM_TRADING_LOCALE MISSING_NAME)
report "summary redacts credential-shaped values" \
    "  SUMMARY_TOKEN = [set]
  TM_TRADING_LOCALE = vi
  MISSING_NAME = [not set]" "$observed"

echo
if [ "$failures" -eq 0 ]; then
    echo "PASS  load-env.sh: $checks checks passed"
    exit 0
fi
echo "FAIL  load-env.sh: $failures of $checks checks failed"
exit 1
