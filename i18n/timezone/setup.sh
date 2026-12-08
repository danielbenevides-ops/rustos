#!/bin/bash
# Timezone Setup Script for rustOS
# Configures tzdata and system timezone

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log() {
    echo -e "${BLUE}[timezone-setup]${NC} $*"
}

success() {
    echo -e "${GREEN}[timezone-setup]${NC} $*"
}

warn() {
    echo -e "${YELLOW}[timezone-setup]${NC} $*"
}

error() {
    echo -e "${RED}[timezone-setup]${NC} $*" >&2
}

# Configuration
TZDATA_DIR="/usr/share/zoneinfo"
LOCALTIME_FILE="/etc/localtime"
TIMEZONE_FILE="/etc/timezone"
DEFAULT_TZ="UTC"

# Detect distribution
detect_distro() {
    if [[ -f /etc/os-release ]]; then
        . /etc/os-release
        echo "$ID"
    elif [[ -f /etc/void-release ]]; then
        echo "void"
    else
        echo "unknown"
    fi
}

# Install tzdata
install_tzdata() {
    local distro
    distro=$(detect_distro)
    
    log "Installing tzdata for $distro..."
    
    case "$distro" in
        void)
            xbps-install -Sy tzdata
            ;;
        arch)
            pacman -Sy --noconfirm tzdata
            ;;
        debian|ubuntu)
            apt-get update
            apt-get install -y tzdata
            ;;
        fedora)
            dnf install -y tzdata
            ;;
        alpine)
            apk add tzdata
            ;;
        *)
            warn "Unknown distribution, skipping package installation"
            ;;
    esac
}

# Set system timezone
set_timezone() {
    local tz="${1:-$DEFAULT_TZ}"
    
    log "Setting timezone to $tz"
    
    # Validate timezone
    if [[ ! -f "$TZDATA_DIR/$tz" ]]; then
        error "Timezone not found: $tz"
        return 1
    fi
    
    # Set /etc/localtime
    ln -sf "$TZDATA_DIR/$tz" "$LOCALTIME_FILE"
    
    # Set /etc/timezone
    echo "$tz" > "$TIMEZONE_FILE"
    
    # Update hwclock if needed
    if command -v hwclock &> /dev/null; then
        hwclock --systohc --utc 2>/dev/null || true
    fi
    
    success "Timezone set to $tz"
}

# Detect timezone automatically
detect_timezone() {
    log "Attempting automatic timezone detection..."
    
    # Try timedatectl
    if command -v timedatectl &> /dev/null; then
        local tz
        tz=$(timedatectl show --property=Timezone --value 2>/dev/null || true)
        if [[ -n "$tz" && -f "$TZDATA_DIR/$tz" ]]; then
            log "Detected via timedatectl: $tz"
            echo "$tz"
            return 0
        fi
    fi
    
    # Try systemd-timedated
    if command -v systemd-timedated &> /dev/null; then
        # systemd-timedated is a daemon, not a CLI tool
        :
    fi
    
    # Try geolocation via IP
    if command -v curl &> /dev/null; then
        local tz
        tz=$(curl -s --max-time 5 "https://ipapi.co/timezone" 2>/dev/null || true)
        if [[ -n "$tz" && -f "$TZDATA_DIR/$tz" ]]; then
            log "Detected via IP geolocation: $tz"
            echo "$tz"
            return 0
        fi
        
        # Try alternative
        tz=$(curl -s --max-time 5 "https://worldtimeapi.org/api/ip" 2>/dev/null | grep -oP '"timezone":\s*"\K[^"]+' || true)
        if [[ -n "$tz" && -f "$TZDATA_DIR/$tz" ]]; then
            log "Detected via worldtimeapi: $tz"
            echo "$tz"
            return 0
        fi
    fi
    
    # Try /etc/timezone if exists
    if [[ -f "$TIMEZONE_FILE" ]]; then
        local tz
        tz=$(cat "$TIMEZONE_FILE" | tr -d '\n\r')
        if [[ -n "$tz" && -f "$TZDATA_DIR/$tz" ]]; then
            log "Found in /etc/timezone: $tz"
            echo "$tz"
            return 0
        fi
    fi
    
    # Try /etc/localtime symlink
    if [[ -L "$LOCALTIME_FILE" ]]; then
        local target
        target=$(readlink "$LOCALTIME_FILE")
        if [[ "$target" == "$TZDATA_DIR/"* ]]; then
            local tz="${target#$TZDATA_DIR/}"
            if [[ -f "$TZDATA_DIR/$tz" ]]; then
                log "Found via /etc/localtime symlink: $tz"
                echo "$tz"
                return 0
            fi
        fi
    fi
    
    # Try to match /etc/localtime content
    if [[ -f "$LOCALTIME_FILE" ]]; then
        for tzfile in "$TZDATA_DIR"/*; do
            if [[ -f "$tzfile" ]] && cmp -s "$LOCALTIME_FILE" "$tzfile" 2>/dev/null; then
                local tz="${tzfile#$TZDATA_DIR/}"
                log "Found by comparing /etc/localtime: $tz"
                echo "$tz"
                return 0
            fi
        done
        
        # Check subdirectories
        for region in "$TZDATA_DIR"/*/; do
            if [[ -d "$region" ]]; then
                for tzfile in "$region"*; do
                    if [[ -f "$tzfile" ]] && cmp -s "$LOCALTIME_FILE" "$tzfile" 2>/dev/null; then
                        local tz="${tzfile#$TZDATA_DIR/}"
                        log "Found by comparing /etc/localtime (subdir): $tz"
                        echo "$tz"
                        return 0
                    fi
                done
            fi
        done
    fi
    
    warn "Could not detect timezone automatically"
    return 1
}

# List available timezones
list_timezones() {
    log "Available timezones:"
    
    # Major regions
    for region in "$TZDATA_DIR"/*/; do
        if [[ -d "$region" ]]; then
            local region_name="${region%/}"
            region_name="${region_name##*/}"
            echo "  $region_name/"
        fi
    done
    
    # Special zones
    for zone in "$TZDATA_DIR"/*; do
        if [[ -f "$zone" ]]; then
            local zone_name="${zone##*/}"
            echo "  $zone_name"
        fi
    done
}

# Show current timezone
show_timezone() {
    log "Current timezone configuration:"
    
    if [[ -f "$TIMEZONE_FILE" ]]; then
        echo "  /etc/timezone: $(cat "$TIMEZONE_FILE")"
    fi
    
    if [[ -L "$LOCALTIME_FILE" ]]; then
        echo "  /etc/localtime: $(readlink "$LOCALTIME_FILE")"
    elif [[ -f "$LOCALTIME_FILE" ]]; then
        echo "  /etc/localtime: (file)"
    fi
    
    if command -v timedatectl &> /dev/null; then
        timedatectl | grep -E "(Time zone|Local time|Universal time)"
    fi
    
    echo "  TZ environment: ${TZ:-not set}"
}

# Configure NTP
configure_ntp() {
    log "Configuring NTP..."
    
    local ntp_conf="/etc/systemd/timesyncd.conf"
    local chrony_conf="/etc/chrony.conf"
    
    # systemd-timesyncd
    if [[ -f "$ntp_conf" ]] || command -v systemd-timesyncd &> /dev/null; then
        mkdir -p "$(dirname "$ntp_conf")"
        cat > "$ntp_conf" << 'EOF'
[Time]
NTP=time.cloudflare.com time.google.com time.apple.com pool.ntp.org
FallbackNTP=0.pool.ntp.org 1.pool.ntp.org 2.pool.ntp.org 3.pool.ntp.org
RootDistanceMaxSec=5
PollIntervalMinSec=32
PollIntervalMaxSec=2048
EOF
        log "Configured systemd-timesyncd"
        
        if systemctl is-active --quiet systemd-timesyncd 2>/dev/null; then
            systemctl restart systemd-timesyncd
        fi
    fi
    
    # chrony
    if [[ -f "$chrony_conf" ]] || command -v chronyd &> /dev/null; then
        cat > "$chrony_conf" << 'EOF'
# rustOS chrony configuration
pool time.cloudflare.com iburst
pool time.google.com iburst
pool time.apple.com iburst
pool pool.ntp.org iburst

driftfile /var/lib/chrony/drift
makestep 1.0 3
rtcsync
logdir /var/log/chrony
EOF
        log "Configured chrony"
        
        if systemctl is-active --quiet chronyd 2>/dev/null; then
            systemctl restart chronyd
        fi
    fi
    
    success "NTP configured"
}

# Create profile script
create_profile_script() {
    local file="/etc/profile.d/timezone.sh"
    
    log "Creating profile script: $file"
    
    cat > "$file" << 'EOF'
# rustOS timezone environment
# Source this file to set timezone environment variables

# Use /etc/timezone if available
if [[ -f /etc/timezone ]]; then
    export TZ=$(cat /etc/timezone)
fi

# Fallback to /etc/localtime
if [[ -z "$TZ" && -L /etc/localtime ]]; then
    local link=$(readlink /etc/localtime)
    if [[ "$link" == /usr/share/zoneinfo/* ]]; then
        export TZ="${link#/usr/share/zoneinfo/}"
    fi
fi

# Final fallback
export TZ="${TZ:-UTC}"
EOF
    
    success "Created $file"
}

# Validate timezone data
validate_tzdata() {
    log "Validating timezone data..."
    
    # Check zone.tab
    if [[ -f "$TZDATA_DIR/zone.tab" ]]; then
        log "zone.tab found"
    else
        warn "zone.tab not found"
    fi
    
    # Check zone1970.tab
    if [[ -f "$TZDATA_DIR/zone1970.tab" ]]; then
        log "zone1970.tab found"
    else
        warn "zone1970.tab not found"
    fi
    
    # Test zdump
    if command -v zdump &> /dev/null; then
        if zdump -v UTC 2>/dev/null | head -1 | grep -q "UTC"; then
            success "zdump works"
        else
            warn "zdump test failed"
        fi
    else
        warn "zdump not available"
    fi
    
    # Check common timezones
    local common_zones=("UTC" "America/New_York" "Europe/London" "Asia/Shanghai" "Asia/Tokyo")
    for tz in "${common_zones[@]}"; do
        if [[ -f "$TZDATA_DIR/$tz" ]]; then
            log "Found: $tz"
        else
            warn "Missing: $tz"
        fi
    done
    
    success "Timezone data validation complete"
}

# Create mkiso overlay
create_overlay() {
    log "Creating mkiso overlay for timezone..."
    
    local overlay_dir="$PROJECT_ROOT/i18n/mkiso-overlay"
    local tzdata_overlay="$overlay_dir/usr/share/zoneinfo"
    local etc_overlay="$overlay_dir/etc"
    
    mkdir -p "$tzdata_overlay"
    mkdir -p "$etc_overlay"
    
    # Copy entire zoneinfo (or just needed ones)
    if [[ -d "$TZDATA_DIR" ]]; then
        # Copy all for completeness
        cp -r "$TZDATA_DIR"/* "$tzdata_overlay/" 2>/dev/null || true
        log "Copied zoneinfo"
    fi
    
    # Copy config files
    if [[ -f "$LOCALTIME_FILE" ]]; then
        cp -L "$LOCALTIME_FILE" "$etc_overlay/localtime"
    fi
    
    if [[ -f "$TIMEZONE_FILE" ]]; then
        cp "$TIMEZONE_FILE" "$etc_overlay/timezone"
    fi
    
    cp "/etc/profile.d/timezone.sh" "$overlay_dir/etc/profile.d/timezone.sh"
    
    success "Timezone overlay created at $overlay_dir"
}

# Main
main() {
    local action="${1:-all}"
    local tz="${2:-}"
    
    case "$action" in
        install)
            install_tzdata
            ;;
        set)
            if [[ -z "$tz" ]]; then
                error "Timezone required for set action"
                exit 1
            fi
            set_timezone "$tz"
            ;;
        detect)
            local detected
            detected=$(detect_timezone) || detected="$DEFAULT_TZ"
            set_timezone "$detected"
            ;;
        list)
            list_timezones
            ;;
        show)
            show_timezone
            ;;
        ntp)
            configure_ntp
            ;;
        validate)
            validate_tzdata
            ;;
        overlay)
            create_overlay
            ;;
        all)
            install_tzdata
            if [[ -n "$tz" ]]; then
                set_timezone "$tz"
            else
                local detected
                detected=$(detect_timezone) || detected="$DEFAULT_TZ"
                set_timezone "$detected"
            fi
            configure_ntp
            create_profile_script
            validate_tzdata
            create_overlay
            ;;
        *)
            echo "Usage: $0 {install|set|detect|list|show|ntp|validate|overlay|all} [timezone]"
            exit 1
            ;;
    esac
}

main "$@"