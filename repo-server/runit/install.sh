#!/bin/bash
# Installation script for repo-server runit service

set -e

SERVICE_NAME="repo-server"
SERVICE_DIR="/etc/runit/sv/$SERVICE_NAME"
BINARY_SOURCE="target/release/repo-server"
BINARY_DEST="/usr/local/bin/repo-server"
CONFIG_SOURCE="config.toml"
CONFIG_DEST="/etc/repo-server/config.toml"
USER="repo-server"
GROUP="repo-server"

echo "Installing $SERVICE_NAME runit service..."

# Check if running as root
if [[ $EUID -ne 0 ]]; then
   echo "This script must be run as root" 
   exit 1
fi

# Create user and group
if ! id "$USER" &>/dev/null; then
    echo "Creating user $USER..."
    useradd -r -s /bin/false -d /var/lib/repo-server -M "$USER"
fi

# Create directories
echo "Creating directories..."
mkdir -p /var/lib/repo-server/packages
mkdir -p /var/lib/repo-server/repodata
mkdir -p /var/lib/repo-server/gpg
mkdir -p /var/log/repo-server
mkdir -p /etc/repo-server

# Set permissions
chown -R "$USER:$GROUP" /var/lib/repo-server
chown -R "$USER:$GROUP" /var/log/repo-server
chown -R "$USER:$GROUP" /etc/repo-server

# Build the binary if it doesn't exist
if [[ ! -f "$BINARY_SOURCE" ]]; then
    echo "Building repo-server..."
    cargo build --release
fi

# Install binary
echo "Installing binary to $BINARY_DEST..."
cp "$BINARY_SOURCE" "$BINARY_DEST"
chmod 755 "$BINARY_DEST"

# Install config
if [[ ! -f "$CONFIG_DEST" ]]; then
    echo "Installing config to $CONFIG_DEST..."
    cp "$CONFIG_SOURCE" "$CONFIG_DEST"
    chown "$USER:$GROUP" "$CONFIG_DEST"
    chmod 644 "$CONFIG_DEST"
fi

# Install runit service
echo "Installing runit service to $SERVICE_DIR..."
mkdir -p "$SERVICE_DIR"
mkdir -p "$SERVICE_DIR/log"

cp run "$SERVICE_DIR/run"
cp log/run "$SERVICE_DIR/log/run"

chmod 755 "$SERVICE_DIR/run"
chmod 755 "$SERVICE_DIR/log/run"

# Enable service
echo "Enabling service..."
ln -sf "$SERVICE_DIR" "/etc/runit/runsvdir/default/$SERVICE_NAME"

# Start service
echo "Starting service..."
sv start "$SERVICE_NAME"

echo "Installation complete!"
echo "Service status: $(sv status $SERVICE_NAME)"
echo ""
echo "Useful commands:"
echo "  sv status $SERVICE_NAME     - Check service status"
echo "  sv start $SERVICE_NAME      - Start service"
echo "  sv stop $SERVICE_NAME       - Stop service"
echo "  sv restart $SERVICE_NAME    - Restart service"
echo "  sv log $SERVICE_NAME        - View logs"
echo "  tail -f /var/log/repo-server/current - Follow logs"