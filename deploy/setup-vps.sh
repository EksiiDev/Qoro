#!/usr/bin/env bash
set -euo pipefail

# Qoro VPS Idempotent Setup Script (Ubuntu / Debian)
# Usage: sudo QORO_DOMAIN=voice.example.com bash setup-vps.sh

if [[ $EUID -ne 0 ]]; then
  echo "Run as root: sudo QORO_DOMAIN=your.domain.com bash $0"
  exit 1
fi

QORO_DOMAIN="${QORO_DOMAIN:-}"
if [[ -z "$QORO_DOMAIN" ]]; then
  read -rp "Enter domain/subdomain pointing to this VPS (e.g. voice.example.com): " QORO_DOMAIN
fi

if [[ -z "$QORO_DOMAIN" ]] || ! [[ "$QORO_DOMAIN" =~ ^[a-zA-Z0-9.-]+$ ]]; then
  echo "Invalid or empty domain. Provide a valid hostname (e.g. voice.example.com)."
  exit 1
fi

apt-get update
apt-get install -y --no-install-recommends curl ca-certificates gnupg lsb-release ufw openssl debian-keyring debian-archive-keyring apt-transport-https

# Install Caddy if missing
if ! command -v caddy >/dev/null 2>&1; then
  curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/gpg.key' | gpg --dearmor -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg
  curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt' | tee /etc/apt/sources.list.d/caddy-stable.list >/dev/null
  apt-get update
  apt-get install -y caddy
fi

# Create qoro system user
if ! id -u qoro >/dev/null 2>&1; then
  useradd --system --no-create-home --shell /usr/sbin/nologin qoro
fi

mkdir -p /etc/qoro /var/www/qoro-sidestore
chmod 755 /etc/qoro

# Least-privilege split:
# - /etc/qoro/qoro.env  (root:qoro  640) holds QORO_SERVER_SECRET and relay settings
# - /etc/qoro/caddy.env (root:caddy 640) holds only QORO_DOMAIN & QORO_SIDESTORE_TOKEN
ENV_FILE="/etc/qoro/qoro.env"
CADDY_ENV_FILE="/etc/qoro/caddy.env"

if [[ ! -f "$ENV_FILE" ]]; then
  SERVER_SECRET="$(openssl rand -hex 24)"
  cat > "$ENV_FILE" <<EOF
QORO_SERVER_SECRET=${SERVER_SECRET}
QORO_HTTP_BIND=127.0.0.1:8080
QORO_UDP_BIND=0.0.0.0:443
QORO_MAX_PEERS_PER_ROOM=8
QORO_SESSION_TIMEOUT_SECS=120
RUST_LOG=info
EOF
  chown root:qoro "$ENV_FILE"
  chmod 640 "$ENV_FILE"
fi

if [[ ! -f "$CADDY_ENV_FILE" ]]; then
  LEGACY_TOKEN=""
  if grep -q '^QORO_SIDESTORE_TOKEN=' "$ENV_FILE" 2>/dev/null; then
    LEGACY_TOKEN="$(awk -F= '/^QORO_SIDESTORE_TOKEN=/{print $2; exit}' "$ENV_FILE")"
  fi
  SIDESTORE_TOKEN="${LEGACY_TOKEN:-$(openssl rand -hex 16)}"
  cat > "$CADDY_ENV_FILE" <<EOF
QORO_DOMAIN=${QORO_DOMAIN}
QORO_SIDESTORE_TOKEN=${SIDESTORE_TOKEN}
EOF
else
  sed -i "s/^QORO_DOMAIN=.*/QORO_DOMAIN=${QORO_DOMAIN}/" "$CADDY_ENV_FILE"
fi
chown root:caddy "$CADDY_ENV_FILE" 2>/dev/null || chown root:root "$CADDY_ENV_FILE"
chmod 640 "$CADDY_ENV_FILE"

# Safe key extraction without sourcing untrusted shell commands
QORO_SERVER_SECRET="$(awk -F= '/^QORO_SERVER_SECRET=/{print $2; exit}' "$ENV_FILE")"
QORO_SIDESTORE_TOKEN="$(awk -F= '/^QORO_SIDESTORE_TOKEN=/{print $2; exit}' "$CADDY_ENV_FILE")"

# Ensure Caddy receives only domain + SideStore token (never QORO_SERVER_SECRET)
mkdir -p /etc/systemd/system/caddy.service.d
cat > /etc/systemd/system/caddy.service.d/qoro-env.conf <<EOF
[Service]
EnvironmentFile=/etc/qoro/caddy.env
EOF

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

if [[ -f "$REPO_ROOT/Cargo.toml" ]] && command -v cargo >/dev/null 2>&1; then
  echo "Building qoro-server in release mode..."
  (cd "$REPO_ROOT" && cargo build --release --locked -p qoro-server)
  install -m 755 "$REPO_ROOT/target/release/qoro-server" /usr/local/bin/qoro-server
elif [[ ! -x /usr/local/bin/qoro-server ]]; then
  echo "WARNING: /usr/local/bin/qoro-server not found and cargo is not installed."
  echo "Build with 'cargo build --release --locked -p qoro-server' or install Rust and re-run."
fi

cp "$SCRIPT_DIR/Caddyfile" /etc/caddy/Caddyfile
cp "$SCRIPT_DIR/qoro-server.service" /etc/systemd/system/qoro-server.service

APPS_JSON="/var/www/qoro-sidestore/apps.json"
if [[ ! -f "$APPS_JSON" ]]; then
  cat > "$APPS_JSON" <<EOF
{
  "name": "Qoro Private Source",
  "identifier": "com.qoro.voice.source",
  "subtitle": "Ultra-lightweight gaming voice chat",
  "apps": [
    {
      "name": "Qoro",
      "bundleIdentifier": "com.qoro.voice",
      "developerName": "Qoro",
      "subtitle": "Gecikmesiz & isinmasiz oyun sesi",
      "localizedDescription": "Ultra-hafif mobil oyun ses programi.",
      "versions": []
    }
  ]
}
EOF
fi
chown -R caddy:caddy /var/www/qoro-sidestore || true

# Firewall rules (TCP 22, 80, 443 + UDP 443)
ufw allow 22/tcp
ufw allow 80/tcp
ufw allow 443/tcp
ufw allow 443/udp
ufw --force enable

systemctl daemon-reload
systemctl enable caddy
systemctl restart caddy

if [[ -x /usr/local/bin/qoro-server ]]; then
  systemctl enable qoro-server
  systemctl restart qoro-server
fi

echo ""
echo "========================================================="
echo "Qoro VPS Setup Complete!"
echo "Control URL (WSS): wss://${QORO_DOMAIN}/ws"
echo "UDP Relay Port   : 443"
echo "Server Secret    : ${QORO_SERVER_SECRET}"
echo "Sample Invite    : qoro://join?host=${QORO_DOMAIN}:443&secret=${QORO_SERVER_SECRET}&room=ODAKODU"
echo "SideStore URL    : https://${QORO_DOMAIN}/${QORO_SIDESTORE_TOKEN}/apps.json"
echo "========================================================="
