#!/bin/sh
# MeshForge macOS & Linux 1-Command Installer
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/Davissss2/MeshForge/main/install.sh | sh
# Optional env vars:
#   MESHFORGE_VERSION=latest   (or tag like v0.5.0)
#   MESHFORGE_PROFILE=all      (all|core|ui|sfx|roblox)
#   MESHFORGE_NO_SETUP=1       (skip automatic MCP setup)

set -eu

REPO="Davissss2/MeshForge"
VERSION="${MESHFORGE_VERSION:-latest}"
PROFILE="${MESHFORGE_PROFILE:-all}"
NO_SETUP="${MESHFORGE_NO_SETUP:-0}"

OS="$(uname -s)"
ARCH="$(uname -m)"

case "${OS}:${ARCH}" in
  Linux:x86_64|Linux:amd64)
    ASSET="meshforge-linux-x64"
    ;;
  Darwin:arm64|Darwin:aarch64)
    ASSET="meshforge-macos-arm64"
    ;;
  *)
    echo "No prebuilt release binary for ${OS}/${ARCH}." >&2
    echo "Build locally from source (Rust 1.75+, 3 tiny crates):" >&2
    echo "  cargo install --git https://github.com/${REPO}" >&2
    echo "  meshforge setup" >&2
    exit 1
    ;;
esac

if [ "$VERSION" = "latest" ]; then
  BASE_URL="https://github.com/${REPO}/releases/latest/download"
else
  BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
fi

INSTALL_DIR="${HOME}/.local/bin"
BIN_PATH="${INSTALL_DIR}/meshforge"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT INT TERM

echo ""
echo "============================================================"
echo "  MeshForge Installer (${OS} ${ARCH})"
echo "============================================================"
echo "  Source : https://github.com/${REPO}"
echo "  Target : ${BIN_PATH}"
echo ""

echo "[1/4] Downloading ${ASSET} (${VERSION})..."
curl -fsSL "${BASE_URL}/${ASSET}" -o "${TMP_DIR}/${ASSET}"

echo "[2/4] Verifying SHA-256 checksum against SHA256SUMS.txt..."
curl -fsSL "${BASE_URL}/SHA256SUMS.txt" -o "${TMP_DIR}/SHA256SUMS.txt"
EXPECTED="$(awk -v a="$ASSET" '$2 == a || $2 == "*"a { print $1; exit }' "${TMP_DIR}/SHA256SUMS.txt")"
if [ -z "$EXPECTED" ]; then
  echo "Checksum entry for ${ASSET} not found in SHA256SUMS.txt" >&2
  exit 1
fi

if command -v sha256sum >/dev/null 2>&1; then
  ACTUAL="$(sha256sum "${TMP_DIR}/${ASSET}" | awk '{ print $1 }')"
elif command -v shasum >/dev/null 2>&1; then
  ACTUAL="$(shasum -a 256 "${TMP_DIR}/${ASSET}" | awk '{ print $1 }')"
else
  echo "Neither sha256sum nor shasum found; cannot verify download." >&2
  exit 1
fi

if [ "$ACTUAL" != "$EXPECTED" ]; then
  echo "SHA-256 mismatch! Expected ${EXPECTED}, got ${ACTUAL}" >&2
  exit 1
fi
echo "      SHA-256 verified: ${ACTUAL}"

echo "[3/4] Installing to ${INSTALL_DIR}..."
mkdir -p "${INSTALL_DIR}"
chmod +x "${TMP_DIR}/${ASSET}"
mv -f "${TMP_DIR}/${ASSET}" "${BIN_PATH}"

PATH_LINE='export PATH="$HOME/.local/bin:$PATH"'
case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *)
    for RC in "${HOME}/.zshrc" "${HOME}/.bashrc" "${HOME}/.profile"; do
      if [ -f "$RC" ]; then
        if ! grep -Fq '.local/bin' "$RC"; then
          printf '\n# MeshForge CLI\n%s\n' "$PATH_LINE" >> "$RC"
          echo "      Added ~/.local/bin to ${RC}"
        fi
      fi
    done
    export PATH="${INSTALL_DIR}:${PATH}"
    ;;
esac

if [ "$NO_SETUP" != "1" ]; then
  echo "[4/4] Auto-configuring MCP for detected AI editors (profile=${PROFILE})..."
  "${BIN_PATH}" setup --auto --no-copy --no-path --profile "${PROFILE}"
else
  echo "[4/4] Skipping MCP auto-setup (MESHFORGE_NO_SETUP=1)."
fi

echo ""
echo "MeshForge installed successfully!"
echo "  Verify anytime : meshforge doctor"
echo "  Update anytime : meshforge update (auto-updates silently in background every 12h)"
echo "  Reconfigure MCP: meshforge setup"
echo "  Build from src : cargo install --git https://github.com/${REPO}"
echo ""
