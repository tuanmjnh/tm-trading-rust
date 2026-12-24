#!/usr/bin/env bash
# ==============================================================================
# TM Trading Rust - Universal Multi-Platform Build & Packaging Script
# Supports: Linux (x86_64, aarch64), macOS (Intel, Apple Silicon), and Windows (MSYS/Git Bash)
#
# The packaged launcher is the same file the repository runs. Copying instead of
# generating inline keeps one implementation of startup order, health waiting, and
# PID-scoped shutdown for both the source tree and the released package.
# ==============================================================================

set -euo pipefail

# Determine repository root
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

echo "=========================================================="
echo "  TM Trading Rust - Universal Build & Packaging Tool"
echo "=========================================================="

# 1. Detect Operating System and Architecture
OS_NAME="$(uname -s | tr '[:upper:]' '[:lower:]')"
ARCH_NAME="$(uname -m)"

case "${ARCH_NAME}" in
  x86_64|amd64)
    ARCH_NORMALIZED="x64"
    ;;
  aarch64|arm64)
    ARCH_NORMALIZED="arm64"
    ;;
  *)
    ARCH_NORMALIZED="${ARCH_NAME}"
    ;;
esac

case "${OS_NAME}" in
  linux*)
    PLATFORM="linux-${ARCH_NORMALIZED}"
    EXE_EXT=""
    ARCHIVE_EXT="tar.gz"
    ;;
  darwin*)
    PLATFORM="macos-${ARCH_NORMALIZED}"
    EXE_EXT=""
    ARCHIVE_EXT="tar.gz"
    ;;
  msys*|mingw*|cygwin*)
    PLATFORM="windows-${ARCH_NORMALIZED}"
    EXE_EXT=".exe"
    ARCHIVE_EXT="zip"
    ;;
  *)
    PLATFORM="${OS_NAME}-${ARCH_NORMALIZED}"
    EXE_EXT=""
    ARCHIVE_EXT="tar.gz"
    ;;
esac

echo "Detected host platform: ${PLATFORM} (${OS_NAME} / ${ARCH_NAME})"

# 2. Extract version from Cargo.toml
VERSION=$(grep -m1 '^version' Cargo.toml | sed -E 's/.*version.*=.*"([^"]+)".*/\1/' || echo "0.1.0")
if [ -z "${VERSION}" ]; then
  VERSION="0.1.0"
fi
echo "Target release version: v${VERSION}"

# 3. Build release binaries
SKIP_BUILD="${1:-}"
echo "[1/5] Compiling release binaries (cargo build --workspace --release)..."
if [ "${SKIP_BUILD}" != "--skip-build" ]; then
  cargo build --workspace --release
else
  echo "[1/5] Skipping build step (--skip-build specified)..."
fi

# 4. Prepare staging directory
DIST_DIR="${REPO_ROOT}/dist"
STAGE_DIR="${DIST_DIR}/tm-trading-${PLATFORM}"
ARCHIVE_NAME="tm-trading-${PLATFORM}-v${VERSION}.${ARCHIVE_EXT}"
ARCHIVE_PATH="${DIST_DIR}/${ARCHIVE_NAME}"
SHA_PATH="${DIST_DIR}/${ARCHIVE_NAME}.sha256"

rm -rf "${STAGE_DIR}"
mkdir -p "${STAGE_DIR}/bin"
mkdir -p "${STAGE_DIR}/data/agent"
mkdir -p "${STAGE_DIR}/logs"
mkdir -p "${STAGE_DIR}/scripts/lib"

# 5. Collect executables. A missing release binary is a package failure, not a
#    warning-and-continue: every worker and service must ship together.
echo "[2/5] Collecting release binaries into staging directory..."
BINARIES=(
  "tm-trading-desktop"
  "tm-trading-management-api"
  "tm-trading-agent"
  "tm-trading-market-worker"
  "tm-trading-news-worker"
  "tm-trading-ai-worker"
  "tm-trading-notification-worker"
  "tm-trading-research-worker"
  "tm-trading-sample-worker"
)

TARGET_RELEASE="${REPO_ROOT}/target/release"
for BIN in "${BINARIES[@]}"; do
  BIN_FILE="${BIN}${EXE_EXT}"
  SRC_PATH="${TARGET_RELEASE}/${BIN_FILE}"
  if [ -f "${SRC_PATH}" ]; then
    cp "${SRC_PATH}" "${STAGE_DIR}/bin/"
    chmod +x "${STAGE_DIR}/bin/${BIN_FILE}"
    echo "  + Included: ${BIN_FILE}"
  else
    echo "  [ERROR] Required binary missing from release folder: ${BIN_FILE}" >&2
    exit 1
  fi
done

# 6. Add configuration template, README, and the canonical launchers.
echo "[3/5] Adding configuration template, README, and launch scripts..."

CANONICAL_ENV_EXAMPLE="${REPO_ROOT}/.env.example"
if [ ! -f "${CANONICAL_ENV_EXAMPLE}" ]; then
  echo "  [ERROR] Canonical configuration template not found: ${CANONICAL_ENV_EXAMPLE}" >&2
  exit 1
fi
cp "${CANONICAL_ENV_EXAMPLE}" "${STAGE_DIR}/.env.example"
echo "  + Copied canonical .env.example"

cat << EOF > "${STAGE_DIR}/README.txt"
========================================================================
  TM Trading Desktop Control Center & Services (${PLATFORM})
  Version: v${VERSION}
========================================================================

SYSTEM PREREQUISITES:
  - Windows: Windows 10/11 x64 (GPUI native renderer; no WebView2 required).
  - Linux: webkit2gtk-4.1 / gtk3 packages installed.
  - macOS: macOS 11+ (Big Sur or newer).

INSTALLED LAYOUT:
  bin/                  All release executables (desktop, management API,
                        agent, and every worker).
  data/agent/           Host Agent state directory.
  logs/                 Runtime logs written by the launchers.
  scripts/              The same launcher and library scripts the repository
                        runs; nothing is generated inline at package time.
  .env.example          Canonical configuration template, copied verbatim.

QUICK START:
  1. Copy '.env.example' to '.env' and set the required local tokens named in
     it. Values are never shipped with the release.
  2. Run './start-all-services.sh' (Windows: 'start-all-services.cmd') to
     launch the Management API, Host Agent, workers, and Desktop Control
     Center. Readiness is verified via the API health endpoint before the
     desktop opens.
  3. Or run './start-desktop-only.sh' to connect to an existing server.
  4. Inspect and stop the installation with 'status-services.sh' and
     'stop-all-services.sh'; 'doctor.sh' runs a read-only health audit.

LAUNCHER SCRIPTS (root of the package):
  start-all-services   Start Management API, agent, workers, and desktop.
  start-desktop-only   Start only the Desktop Control Center.
  status-services      Show desired, observed, and readiness state per service.
  stop-all-services    Gracefully stop the PIDs this installation started.
  doctor               Read-only health audit of the installation.
  Windows users run the matching '.cmd' wrappers.

EXIT CODES:
  78   Configuration error: a required value is missing or invalid. Fix .env
       and re-run; the services are not started on a configuration failure.
  0    Success.

SECURITY & PRODUCT BOUNDARY:
  - This system is strictly read-only and information-first.
  - Live order execution and broker trading credentials are intentionally
    omitted.
  - Management API binds strictly to loopback (127.0.0.1).
  - Shutdown is scoped to the PIDs recorded in data/pids.json for this
    installation; it never force-kills unrelated tm-trading processes.
========================================================================
EOF

CANONICAL_SCRIPTS="${REPO_ROOT}/scripts"
if [ ! -f "${CANONICAL_SCRIPTS}/lib/load-env.ps1" ]; then
  echo "  [ERROR] Canonical script library not found under ${CANONICAL_SCRIPTS}" >&2
  exit 1
fi

LIB_FILES=(
  "load-env.ps1"
  "load-env.sh"
  "runtime.ps1"
  "runtime.sh"
  "preflight.ps1"
  "preflight.sh"
)
for LIB in "${LIB_FILES[@]}"; do
  SRC="${CANONICAL_SCRIPTS}/lib/${LIB}"
  if [ -f "${SRC}" ]; then
    cp "${SRC}" "${STAGE_DIR}/scripts/lib/"
    echo "  + Copied scripts/lib/${LIB}"
  fi
done

LAUNCHER_FILES=(
  "start-all-services.ps1"
  "start-desktop-only.ps1"
  "stop-all-services.ps1"
  "status-services.ps1"
  "doctor.ps1"
  "dev.ps1"
  "start-all-services.sh"
  "start-desktop-only.sh"
  "stop-all-services.sh"
  "status-services.sh"
  "doctor.sh"
  "dev.sh"
)
for LAUNCHER in "${LAUNCHER_FILES[@]}"; do
  SRC="${CANONICAL_SCRIPTS}/${LAUNCHER}"
  if [ -f "${SRC}" ]; then
    cp "${SRC}" "${STAGE_DIR}/scripts/"
    echo "  + Copied scripts/${LAUNCHER}"
  fi
done

for SH in start-all-services.sh start-desktop-only.sh stop-all-services.sh status-services.sh doctor.sh dev.sh; do
  chmod +x "${STAGE_DIR}/scripts/${SH}"
done

if [[ "${PLATFORM}" == windows* ]]; then
  for WRAPPER in start-all-services.cmd start-desktop-only.cmd stop-all-services.cmd status-services.cmd doctor.cmd; do
    SRC="${CANONICAL_SCRIPTS}/${WRAPPER}"
    if [ -f "${SRC}" ]; then
      cp "${SRC}" "${STAGE_DIR}/"
      echo "  + Copied ${WRAPPER}"
    fi
  done
fi

# 7. Compress into archive
echo "[4/5] Packaging distribution archive (${ARCHIVE_NAME})..."
rm -f "${ARCHIVE_PATH}"

if [ "${ARCHIVE_EXT}" = "zip" ]; then
  if command -v zip >/dev/null 2>&1; then
    (cd "${STAGE_DIR}" && zip -q -r "${ARCHIVE_PATH}" .)
  else
    powershell.exe -Command "Compress-Archive -Path '${STAGE_DIR}/*' -DestinationPath '${ARCHIVE_PATH}' -Force"
  fi
else
  tar -czf "${ARCHIVE_PATH}" -C "${DIST_DIR}" "tm-trading-${PLATFORM}"
fi

# 8. Calculate SHA-256 Checksum
echo "[5/5] Calculating SHA-256 checksum..."
if command -v sha256sum >/dev/null 2>&1; then
  (cd "${DIST_DIR}" && sha256sum "${ARCHIVE_NAME}" > "${ARCHIVE_NAME}.sha256")
elif command -v shasum >/dev/null 2>&1; then
  (cd "${DIST_DIR}" && shasum -a 256 "${ARCHIVE_NAME}" > "${ARCHIVE_NAME}.sha256")
else
  powershell.exe -Command "(Get-FileHash -Path '${ARCHIVE_PATH}' -Algorithm SHA256).Hash + '  ${ARCHIVE_NAME}'" > "${SHA_PATH}"
fi

echo "=========================================================="
echo "  Packaging Complete!"
echo "  Platform: ${PLATFORM}"
echo "  Archive:  ${ARCHIVE_PATH}"
echo "  Checksum: ${SHA_PATH}"
echo "=========================================================="
