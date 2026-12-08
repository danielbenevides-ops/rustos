#!/bin/bash
# Btrfs Monitoring Script
# Monitors btrfs filesystem health, space, scrub status, and performance

set -euo pipefail

# Configuration
CONFIG_FILE="/etc/btrfs/monitor.conf"
LOG_FILE="/var/log/btrfs-monitor.log"
STATE_DIR="/var/lib/btrfs-monitor"

# Default thresholds
USAGE_WARN=80
USAGE_CRIT=90
SCRUB_AGE_WARN=30
SCRUB_AGE_CRIT=60
ERROR_THRESHOLD=0

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log() { echo -e "[$(date '+%Y-%m-%d %H:%M:%S')] [$1] $2"; }
info() { log "INFO" "$1"; }
warn() { log "WARN" "${YELLOW}$1${NC}"; }
error() { log "ERROR" "${RED}$1${NC}"; }
success() { log "OK" "${GREEN}$1${NC}"; }

usage() {
    cat <<EOF
Usage: $0 [OPTIONS] <command>

Commands:
    check               Run all health checks (default)
    usage               Check filesystem usage
    health              Check filesystem health
    scrub               Check scrub status
    devices             Check device stats
    errors              Check error counters
    performance         Check performance metrics
    report              Generate full report
    daemon              Run as monitoring daemon

Options:
    -c, --config FILE   Config file (default: $CONFIG_FILE)
    -w, --warn N        Warning threshold (usage %)
    -C, --crit N        Critical threshold (usage %)
    -o, --output FORMAT Output format: text, json, prometheus
    -v, --verbose       Verbose output
    -h, --help          Show help

Examples:
    $0 check
    $0 usage -w 75 -C 85
    $0 report -o json
    $0 daemon
EOF
}

load_config() {
    if [[ -f "$CONFIG_FILE" ]]; then
        source "$CONFIG_FILE"
    fi
    mkdir -p "$STATE_DIR"
}

get_mountpoints() {
    findmnt -t btrfs -n -o TARGET 2>/dev/null | sort -u
}

check_usage() {
    local mountpoint="$1"
    local warn_thresh="${2:-$USAGE_WARN}"
    local crit_thresh="${3:-$USAGE_CRIT}"

    # Get usage from btrfs filesystem usage
    local usage_output=$(btrfs filesystem usage -b "$mountpoint" 2>/dev/null)
    local device_size=$(echo "$usage_output" | awk '/Device size:/ {print $3}')
    local device_allocated=$(echo "$usage_output" | awk '/Device allocated:/ {print $3}')
    local device_unallocated=$(echo "$usage_output" | awk '/Device unallocated:/ {print $3}')
    local device_missing=$(echo "$usage_output" | awk '/Device missing:/ {print $3}')
    local used=$(echo "$usage_output" | awk '/Used:/ {print $2}')
    local free=$(echo "$usage_output" | awk '/Free \(estimated\):/ {print $3}')
    local free_min=$(echo "$usage_output" | awk '/Free \(estimated\):/ {print $5}')

    # Calculate usage percentage
    local usage_pct=0
    if [[ $device_size -gt 0 ]]; then
        usage_pct=$(( (device_allocated * 100) / device_size ))
    fi

    local status="OK"
    local message=""

    if [[ $usage_pct -ge $crit_thresh ]]; then
        status="CRITICAL"
        message="Filesystem $mountpoint at ${usage_pct}% allocated (critical: ${crit_thresh}%)"
    elif [[ $usage_pct -ge $warn_thresh ]]; then
        status="WARNING"
        message="Filesystem $mountpoint at ${usage_pct}% allocated (warning: ${warn_thresh}%)"
    else
        message="Filesystem $mountpoint at ${usage_pct}% allocated"
    fi

    echo "$status|$message|usage_pct=$usage_pct%;$warn_thresh;$crit_thresh device_size=$device_size device_allocated=$device_allocated used=$used free=$free"
}

check_health() {
    local mountpoint="$1"

    # Check if filesystem is mounted and accessible
    if ! findmnt -t btrfs -n "$mountpoint" >/dev/null 2>&1; then
        echo "CRITICAL|Filesystem $mountpoint not mounted|mounted=0"
        return
    fi

    # Check for read-only or error state
    local mount_opts=$(findmnt -n -o OPTIONS "$mountpoint" 2>/dev/null)
    if [[ "$mount_opts" == *"ro"* ]]; then
        echo "WARNING|Filesystem $mountpoint mounted read-only|mounted=1 readonly=1"
        return
    fi

    # Try to run a simple command
    if btrfs filesystem usage "$mountpoint" >/dev/null 2>&1; then
        echo "OK|Filesystem $mountpoint is healthy|mounted=1 readonly=0"
    else
        echo "CRITICAL|Filesystem $mountpoint reports errors|mounted=1 error=1"
    fi
}

check_scrub() {
    local mountpoint="$1"
    local warn_days="${2:-$SCRUB_AGE_WARN}"
    local crit_days="${3:-$SCRUB_AGE_CRIT}"

    local scrub_status=$(btrfs scrub status "$mountpoint" 2>/dev/null)

    if [[ -z "$scrub_status" ]]; then
        echo "UNKNOWN|No scrub status for $mountpoint|scrub_active=0"
        return
    fi

    if echo "$scrub_status" | grep -q "running"; then
        local progress=$(echo "$scrub_status" | grep -oE '[0-9.]+%' | head -1)
        echo "OK|Scrub running on $mountpoint ($progress)|scrub_active=1"
        return
    fi

    # Parse last scrub time
    local last_scrub_line=$(echo "$scrub_status" | grep -i "last.*scrub" | head -1)
    if [[ -n "$last_scrub_line" ]]; then
        # Try to parse date
        local scrub_date_str=$(echo "$last_scrub_line" | sed 's/.*on //' | sed 's/ .*//')
        local scrub_date=$(date -d "$scrub_date_str" +%s 2>/dev/null || echo 0)
        local now=$(date +%s)
        local days=$(( (now - scrub_date) / 86400 ))

        local status="OK"
        local message="Last scrub on $mountpoint: $scrub_date_str (${days} days ago)"

        if [[ $days -ge $crit_days ]]; then
            status="CRITICAL"
            message="No scrub on $mountpoint for ${days} days (critical: ${crit_days})"
        elif [[ $days -ge $warn_days ]]; then
            status="WARNING"
            message="No scrub on $mountpoint for ${days} days (warning: ${warn_days})"
        fi

        echo "$status|$message|scrub_age=$days;$warn_days;$crit_days"
    else
        echo "WARNING|No scrub history found for $mountpoint|scrub_age=-1"
    fi
}

check_devices() {
    local mountpoint="$1"

    local device_stats=$(btrfs device stats "$mountpoint" 2>/dev/null)
    local total_errors=0

    while IFS= read -r line; do
        if [[ "$line" =~ \[([0-9]+)\] ]]; then
            local errors="${BASH_REMATCH[1]}"
            total_errors=$((total_errors + errors))
        fi
    done <<< "$device_stats"

    local status="OK"
    local message="Device stats for $mountpoint: $total_errors total errors"

    if [[ $total_errors -gt $ERROR_THRESHOLD ]]; then
        status="CRITICAL"
        message="Device errors detected on $mountpoint: $total_errors errors"
    fi

    echo "$status|$message|device_errors=$total_errors"
}

check_errors() {
    local mountpoint="$1"

    # Check kernel logs for btrfs errors
    local kernel_errors=$(dmesg -T -l err,crit,alert,emerg 2>/dev/null | grep -i btrfs | grep -i "$mountpoint" | wc -l)

    # Check btrfs specific error counters
    local csum_errors=$(btrfs device stats "$mountpoint" 2>/dev/null | grep -i csum | awk '{sum+=$2} END {print sum+0}')
    local read_errors=$(btrfs device stats "$mountpoint" 2>/dev/null | grep -i read | awk '{sum+=$2} END {print sum+0}')
    local write_errors=$(btrfs device stats "$mountpoint" 2>/dev/null | grep -i write | awk '{sum+=$2} END {print sum+0}')

    local total_errors=$((csum_errors + read_errors + write_errors + kernel_errors))

    local status="OK"
    local message="Error counters for $mountpoint: csum=$csum_errors read=$read_errors write=$write_errors kernel=$kernel_errors"

    if [[ $total_errors -gt 0 ]]; then
        status="CRITICAL"
        message="Errors detected on $mountpoint: $total_errors total"
    fi

    echo "$status|$message|csum=$csum_errors read=$read_errors write=$write_errors kernel=$kernel_errors"
}

check_performance() {
    local mountpoint="$1"

    # Use btrfs filesystem usage for basic stats
    local usage_output=$(btrfs filesystem usage -b "$mountpoint" 2>/dev/null)

    echo "OK|Performance data for $mountpoint|device_size=$(echo "$usage_output" | awk '/Device size:/ {print $3}') device_allocated=$(echo "$usage_output" | awk '/Device allocated:/ {print $3}') used=$(echo "$usage_output" | awk '/Used:/ {print $2}')"
}

run_all_checks() {
    local mountpoints=($(get_mountpoints))
    local overall_status="OK"
    local results=()

    if [[ ${#mountpoints[@]} -eq 0 ]]; then
        warn "No btrfs filesystems mounted"
        return 0
    fi

    for mp in "${mountpoints[@]}"; do
        info "Checking filesystem: $mp"

        local checks=(
            "$(check_health "$mp")"
            "$(check_usage "$mp")"
            "$(check_scrub "$mp")"
            "$(check_devices "$mp")"
            "$(check_errors "$mp")"
            "$(check_performance "$mp")"
        )

        for check in "${checks[@]}"; do
            local status="${check%%|*}"
            local message="${check#*|}"
            message="${message%%|*}"
            results+=("$mp: $status - $message")

            case "$status" in
                CRITICAL) overall_status="CRITICAL" ;;
                WARNING) [[ "$overall_status" != "CRITICAL" ]] && overall_status="WARNING" ;;
                UNKNOWN) [[ "$overall_status" == "OK" ]] && overall_status="UNKNOWN" ;;
            esac
        done
    done

    for result in "${results[@]}"; do
        echo "$result"
    done

    echo "OVERALL: $overall_status"
}

generate_json_report() {
    local mountpoints=($(get_mountpoints))
    local json="{"
    json+="\"timestamp\": \"$(date -Iseconds)\","
    json+="\"filesystems\": {"

    local first=true
    for mp in "${mountpoints[@]}"; do
        [[ "$first" == "true" ]] || json+=","
        first=false

        json+="\"$mp\": {"

        local checks=(
            "health:$(check_health "$mp")"
            "usage:$(check_usage "$mp")"
            "scrub:$(check_scrub "$mp")"
            "devices:$(check_devices "$mp")"
            "errors:$(check_errors "$mp")"
            "performance:$(check_performance "$mp")"
        )

        local first_check=true
        for check in "${checks[@]}"; do
            [[ "$first_check" == "true" ]] || json+=","
            first_check=false

            local name="${check%%:*}"
            local data="${check#*:}"
            local status="${data%%|*}"
            data="${data#*|}"
            local message="${data%%|*}"
            local perf="${data#*|}"

            json+="\"$name\": {"
            json+="\"status\": \"$status\","
            json+="\"message\": \"$message\","
            json+="\"perfdata\": \"$perf\""
            json+="}"
        done

        json+="}"
    done

    json+="}}"
    echo "$json"
}

generate_prometheus() {
    local mountpoints=($(get_mountpoints))

    for mp in "${mountpoints[@]}"; do
        local mp_safe=$(echo "$mp" | sed 's|/|_|g' | sed 's|^_||')

        # Mounted status
        local mounted=1
        findmnt -t btrfs -n "$mp" >/dev/null 2>&1 || mounted=0
        echo "btrfs_mounted{filesystem=\"$mp_safe\"} $mounted"

        # Usage
        local usage_output=$(btrfs filesystem usage -b "$mp" 2>/dev/null)
        local device_size=$(echo "$usage_output" | awk '/Device size:/ {print $3}')
        local device_allocated=$(echo "$usage_output" | awk '/Device allocated:/ {print $3}')
        local used=$(echo "$usage_output" | awk '/Used:/ {print $2}')
        local free=$(echo "$usage_output" | awk '/Free \(estimated\):/ {print $3}')

        local usage_pct=0
        [[ $device_size -gt 0 ]] && usage_pct=$(( (device_allocated * 100) / device_size ))

        echo "btrfs_usage_percent{filesystem=\"$mp_safe\"} $usage_pct"
        echo "btrfs_device_size_bytes{filesystem=\"$mp_safe\"} $device_size"
        echo "btrfs_device_allocated_bytes{filesystem=\"$mp_safe\"} $device_allocated"
        echo "btrfs_used_bytes{filesystem=\"$mp_safe\"} $used"
        echo "btrfs_free_bytes{filesystem=\"$mp_safe\"} $free"

        # Device errors
        local device_stats=$(btrfs device stats "$mp" 2>/dev/null)
        local total_errors=0
        while IFS= read -r line; do
            if [[ "$line" =~ \[([0-9]+)\] ]]; then
                total_errors=$((total_errors + ${BASH_REMATCH[1]}))
            fi
        done <<< "$device_stats"
        echo "btrfs_device_errors_total{filesystem=\"$mp_safe\"} $total_errors"

        # Scrub age
        local scrub_status=$(btrfs scrub status "$mp" 2>/dev/null)
        if echo "$scrub_status" | grep -q "running"; then
            echo "btrfs_scrub_active{filesystem=\"$mp_safe\"} 1"
        else
            echo "btrfs_scrub_active{filesystem=\"$mp_safe\"} 0"
            local last_scrub_line=$(echo "$scrub_status" | grep -i "last.*scrub" | head -1)
            if [[ -n "$last_scrub_line" ]]; then
                local scrub_date_str=$(echo "$last_scrub_line" | sed 's/.*on //' | sed 's/ .*//')
                local scrub_date=$(date -d "$scrub_date_str" +%s 2>/dev/null || echo 0)
                local now=$(date +%s)
                local days=$(( (now - scrub_date) / 86400 ))
                echo "btrfs_scrub_age_days{filesystem=\"$mp_safe\"} $days"
            fi
        fi
    done
}

run_daemon() {
    local interval="${MONITOR_INTERVAL:-300}"

    info "Starting btrfs monitoring daemon (interval: ${interval}s)"

    while true; do
        run_all_checks
        sleep "$interval"
    done
}

main() {
    local command="check"
    local warn_thresh=""
    local crit_thresh=""
    local output_format="text"
    local verbose=false

    while [[ $# -gt 0 ]]; do
        case $1 in
            -c|--config) CONFIG_FILE="$2"; shift 2 ;;
            -w|--warn) warn_thresh="$2"; shift 2 ;;
            -C|--crit) crit_thresh="$2"; shift 2 ;;
            -o|--output) output_format="$2"; shift 2 ;;
            -v|--verbose) verbose=true; shift ;;
            -h|--help) usage; exit 0 ;;
            check|usage|health|scrub|devices|errors|performance|report|daemon)
                command="$1"; shift; break ;;
            *) error "Unknown option: $1"; usage; exit 1 ;;
        esac
    done

    load_config

    [[ -n "$warn_thresh" ]] && USAGE_WARN="$warn_thresh"
    [[ -n "$crit_thresh" ]] && USAGE_CRIT="$crit_thresh"

    case "$command" in
        check) run_all_checks ;;
        usage)
            for mp in $(get_mountpoints); do check_usage "$mp"; done
            ;;
        health)
            for mp in $(get_mountpoints); do check_health "$mp"; done
            ;;
        scrub)
            for mp in $(get_mountpoints); do check_scrub "$mp"; done
            ;;
        devices)
            for mp in $(get_mountpoints); do check_devices "$mp"; done
            ;;
        errors)
            for mp in $(get_mountpoints); do check_errors "$mp"; done
            ;;
        performance)
            for mp in $(get_mountpoints); do check_performance "$mp"; done
            ;;
        report)
            case "$output_format" in
                json) generate_json_report ;;
                prometheus) generate_prometheus ;;
                *) run_all_checks ;;
            esac
            ;;
        daemon) run_daemon ;;
        *) error "Unknown command: $command"; usage; exit 1 ;;
    esac
}

main "$@"