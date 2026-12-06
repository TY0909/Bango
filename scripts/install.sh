#!/usr/bin/env sh
# Installs or updates Bango on Linux from GitHub Releases, sets up the desktop
# launcher/icon for any XDG-compliant desktop environment, and installs the
# `bango` CLI wrapper (`bango`, `bango update`, `bango --version`, `bango uninstall`).
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/TY0909/Bango/main/scripts/install.sh | sh
#
# Environment variables:
#   BANGO_VERSION      Release tag to install, e.g. v0.2.0 (default: latest)
#   BANGO_INSTALL_DIR  Where Bango is installed (default: ~/.local/share/bango)
#   BANGO_BIN_DIR      Where the `bango` command is placed (default: ~/.local/bin)
set -eu

REPO="TY0909/Bango"
APP_ID="app.bango.desktop"
INSTALL_DIR="${BANGO_INSTALL_DIR:-$HOME/.local/share/bango}"
BIN_DIR="${BANGO_BIN_DIR:-$HOME/.local/bin}"
APPS_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICONS_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/256x256/apps"
VERSION="${BANGO_VERSION:-latest}"

info() { printf '==> %s\n' "$*"; }
warn() { printf 'warning: %s\n' "$*" >&2; }
fail() { printf 'error: %s\n' "$*" >&2; exit 1; }

[ "$(uname -s)" = "Linux" ] || fail "This installer is for Linux. Download macOS (.dmg) or Windows (-setup.exe) from https://github.com/$REPO/releases"

command -v curl >/dev/null 2>&1 || fail "curl is required"
command -v tar >/dev/null 2>&1 || fail "tar is required"

case "$(uname -m)" in
  x86_64|amd64) ARCH="x86_64" ;;
  aarch64|arm64) ARCH="aarch64" ;;
  *) fail "Unsupported architecture: $(uname -m)" ;;
esac

check_gtk4() {
  has_gtk4=0
  if command -v ldconfig >/dev/null 2>&1 && ldconfig -p 2>/dev/null | grep -q 'libgtk-4\.so\.1'; then
    has_gtk4=1
  elif [ -e /usr/lib/libgtk-4.so.1 ] || [ -e /usr/lib64/libgtk-4.so.1 ] || [ -e /usr/lib/x86_64-linux-gnu/libgtk-4.so.1 ] || [ -e /usr/lib/aarch64-linux-gnu/libgtk-4.so.1 ]; then
    has_gtk4=1
  fi
  if [ "$has_gtk4" -eq 0 ]; then
    warn "GTK 4 (libgtk-4.so.1, 4.14+) was not detected on this system."
    warn "Bango requires GTK 4 to display its window. Install it with your package manager:"
    warn "  Ubuntu / Debian:  sudo apt install libgtk-4-1"
    warn "  Fedora:           sudo dnf install gtk4"
    warn "  Arch Linux:       sudo pacman -S gtk4"
    warn "  openSUSE:         sudo zypper install libgtk-4-1"
  fi
}

check_gtk4

if [ "$VERSION" = "latest" ]; then
  info "Checking latest release of $REPO..."
  redirect_url="$(curl -fsSI -o /dev/null -w '%{redirect_url}' "https://github.com/$REPO/releases/latest" 2>/dev/null || true)"
  case "$redirect_url" in
    */releases/tag/?*) VERSION="${redirect_url##*/releases/tag/}" ;;
    *) fail "Could not determine latest release tag from GitHub" ;;
  esac
fi

VER_NUM="${VERSION#v}"
BASE_URL="https://github.com/$REPO/releases/download/$VERSION"

WORK_DIR="$(mktemp -d)"
cleanup() { rm -rf "$WORK_DIR"; }
trap cleanup EXIT INT TERM

ASSET="Bango-${VER_NUM}-linux-${ARCH}.tar.gz"
ARCHIVE="$WORK_DIR/$ASSET"

info "Downloading Bango $VERSION ($ARCH)..."
if ! curl -fsSL "$BASE_URL/$ASSET" -o "$ARCHIVE" 2>/dev/null; then
  # Backward compatibility with v0.1.0 asset naming
  if [ "$ARCH" = "x86_64" ]; then
    ASSET="Bango-${VERSION}-linux-x64.tar.gz"
    ARCHIVE="$WORK_DIR/$ASSET"
    curl -fsSL "$BASE_URL/$ASSET" -o "$ARCHIVE" || fail "Failed to download $BASE_URL/$ASSET"
  else
    fail "No Linux $ARCH release archive found for $VERSION"
  fi
fi

if curl -fsSL "$BASE_URL/SHA256SUMS.txt" -o "$WORK_DIR/SHA256SUMS.txt" 2>/dev/null; then
  expected="$(awk -v name="$ASSET" '$2 == name || $2 == ("*" name) { print $1; exit }' "$WORK_DIR/SHA256SUMS.txt")"
  if [ -n "$expected" ]; then
    if command -v sha256sum >/dev/null 2>&1; then
      actual="$(sha256sum "$ARCHIVE" | awk '{ print $1 }')"
    elif command -v shasum >/dev/null 2>&1; then
      actual="$(shasum -a 256 "$ARCHIVE" | awk '{ print $1 }')"
    else
      actual=""
    fi
    if [ -n "$actual" ]; then
      [ "$actual" = "$expected" ] || fail "SHA-256 mismatch for $ASSET (expected $expected, got $actual)"
      info "SHA-256 verified."
    fi
  fi
fi

EXTRACT_DIR="$WORK_DIR/extract"
mkdir -p "$EXTRACT_DIR"
tar -xzf "$ARCHIVE" -C "$EXTRACT_DIR"

if [ -x "$EXTRACT_DIR/Bango/Bango" ]; then
  SRC_DIR="$EXTRACT_DIR/Bango"
elif [ -x "$EXTRACT_DIR/Bango" ]; then
  SRC_DIR="$EXTRACT_DIR"
else
  fail "Archive did not contain a Bango executable"
fi

info "Installing to $INSTALL_DIR..."
mkdir -p "$(dirname "$INSTALL_DIR")" "$BIN_DIR" "$APPS_DIR" "$ICONS_DIR"
rm -rf "${INSTALL_DIR}.old"
if [ -e "$INSTALL_DIR" ]; then
  mv "$INSTALL_DIR" "${INSTALL_DIR}.old"
fi
mv "$SRC_DIR" "$INSTALL_DIR"
rm -rf "${INSTALL_DIR}.old"
chmod +x "$INSTALL_DIR/Bango"
printf '%s\n' "$VERSION" > "$INSTALL_DIR/.version"

# Install icon for XDG desktop menus
if [ -f "$INSTALL_DIR/$APP_ID.png" ]; then
  cp "$INSTALL_DIR/$APP_ID.png" "$ICONS_DIR/$APP_ID.png"
elif [ -f "$INSTALL_DIR/nsh/assets/icon.png" ]; then
  cp "$INSTALL_DIR/nsh/assets/icon.png" "$ICONS_DIR/$APP_ID.png"
fi

# Install CLI wrapper (`bango`, `bango update`, `bango --version`, `bango uninstall`)
cat > "$BIN_DIR/bango" <<EOF
#!/usr/bin/env sh
set -eu

REPO="$REPO"
APP_ID="$APP_ID"
INSTALL_DIR="$INSTALL_DIR"
BIN_DIR="$BIN_DIR"
APPS_DIR="$APPS_DIR"
ICONS_DIR="$ICONS_DIR"

case "\${1:-}" in
  update|--update)
    shift || true
    exec sh -c 'curl -fsSL "https://raw.githubusercontent.com/$REPO/main/scripts/install.sh" | BANGO_INSTALL_DIR="'"\$INSTALL_DIR"'" BANGO_BIN_DIR="'"\$BIN_DIR"'" sh'
    ;;
  version|--version|-V)
    if [ -f "\$INSTALL_DIR/.version" ]; then
      printf 'Bango %s\n' "\$(cat "\$INSTALL_DIR/.version")"
    else
      printf 'Bango (unknown version)\n'
    fi
    exit 0
    ;;
  uninstall|--uninstall)
    rm -rf "\$INSTALL_DIR" "\$APPS_DIR/\$APP_ID.desktop" "\$ICONS_DIR/\$APP_ID.png" "\$BIN_DIR/bango"
    if command -v update-desktop-database >/dev/null 2>&1; then
      update-desktop-database "\$APPS_DIR" 2>/dev/null || true
    fi
    printf 'Bango has been uninstalled. User data and downloads were kept.\n'
    exit 0
    ;;
  help|--help|-h)
    cat <<'HELP'
Bango - Cross-platform anime tracker & BitTorrent auto-downloader

Usage:
  bango [magnet-uri | file.torrent]   Launch Bango
  bango update                        Update Bango to the latest GitHub release
  bango --version                     Print installed version
  bango uninstall                     Uninstall Bango (keeps user data & downloads)
HELP
    exit 0
    ;;
  *)
    exec "\$INSTALL_DIR/Bango" "\$@"
    ;;
esac
EOF
chmod +x "$BIN_DIR/bango"

# Install XDG desktop entry so Bango shows up in every Linux desktop launcher
cat > "$APPS_DIR/$APP_ID.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Bango
Comment=Lightweight anime tracker and BitTorrent auto-downloader
Exec=$BIN_DIR/bango %U
Icon=$APP_ID
Terminal=false
Categories=AudioVideo;Video;Network;
StartupWMClass=$APP_ID
MimeType=x-scheme-handler/magnet;application/x-bittorrent;
EOF

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APPS_DIR" 2>/dev/null || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor" 2>/dev/null || true
fi

info "Installed Bango $VERSION successfully!"
printf '  App:     %s\n' "$INSTALL_DIR"
printf '  Command: %s/bango\n' "$BIN_DIR"
printf '  Menu:    %s/%s.desktop\n' "$APPS_DIR" "$APP_ID"

case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *)
    printf '\nAdd %s to your PATH to run `bango` from the terminal:\n' "$BIN_DIR"
    printf '  export PATH="%s:$PATH"\n' "$BIN_DIR"
    ;;
esac
