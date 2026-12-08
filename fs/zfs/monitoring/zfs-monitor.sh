#!/bin/bash
# ZFS Monitoring Script
# Monitors ZFS pool health, scrubs, capacity, and performance

set -euo pipefail

# Configuration
CONFIG_FILE="/etc/zfs/monitor.conf"
LOG_FILE="/var/log/zfs-monitor.log"
STATE_DIR="/var/lib/zfs-monitor"

# Default thresholds
CAPACITY_WARN=80
CAPACITY_CRIT=90
FRAGMENTATION_WARN=50
FRAGMENTATION_CRIT=75
SCRUB_AGE_WARN=30  # days
SCRUB_AGE_CRIT=60  # days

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
    capacity            Check pool capacity
    health              Check pool health status
    scrub               Check scrub status
    performance         Check performance metrics
    fragmentation       Check fragmentation
    events              Check ZFS events/errors
    report              Generate full report
    daemon              Run as monitoring daemon

Options:
    -c, --config FILE   Config file (default: $CONFIG_FILE)
    -w, --warn N        Warning threshold (capacity %)
    -C, --crit N        Critical threshold (capacity %)
    -o, --output FORMAT Output format: text, json, prometheus
    -v, --verbose       Verbose output
    -h, --help          Show help

Examples:
    $0 check
    $0 capacity -w 75 -C 85
    $0 report -o json
    $0 daemon
EOF
}

# Load configuration
load_config() {
    if [[ -f "$CONFIG_FILE" ]]; then
        source "$CONFIG_FILE"
    fi
    mkdir -p "$STATE_DIR"
}

# Get pool list
get_pools() {
    zpool list -H -o name 2>/dev/null
}

# Check pool capacity
check_capacity() {
    local pool="$1"
    local warn_thresh="${2:-$CAPACITY_WARN}"
    local crit_thresh="${3:-$CAPACITY_CRIT}"

    local capacity=$(zpool list -H -o capacity "$pool" | sed 's/%//')
    local size=$(zpool list -H -o size "$pool")
    local alloc=$(zpool list -H -o alloc "$pool")
    local free=$(zpool list -H -o free "$pool")

    local status="OK"
    local message=""

    if [[ $capacity -ge $crit_thresh ]]; then
        status="CRITICAL"
        message="Pool $pool at ${capacity}% capacity (critical: ${crit_thresh}%)"
    elif [[ $capacity -ge $warn_thresh ]]; then
        status="WARNING"
        message="Pool $pool at ${capacity}% capacity (warning: ${warn_thresh}%)"
    else
        message="Pool $pool at ${capacity}% capacity"
    fi

    echo "$status|$message|capacity=$capacity%;$warn_thresh;$crit_thresh size=$size alloc=$alloc free=$free"
}

# Check pool health
check_health() {
    local pool="$1"

    local health=$(zpool list -H -o health "$pool")
    local status=$(zpool status -x "$pool" 2>&1 | head -1)

    local message=""
    local nagios_status="OK"

    case "$health" in
        ONLINE)
            message="Pool $pool is ONLINE"
            ;;
        DEGRADED)
            message="Pool $pool is DEGRADED: $status"
            nagios_status="WARNING"
            ;;
        FAULTED|OFFLINE|UNAVAIL|REMOVED)
            message="Pool $pool is $health: $status"
            nagios_status="CRITICAL"
            ;;
        *)
            message="Pool $pool health unknown: $health"
            nagios_status="UNKNOWN"
            ;;
    esac

    echo "$nagios_status|$message|health=$health"
}

# Check scrub status
check_scrub() {
    local pool="$1"
    local warn_days="${2:-$SCRUB_AGE_WARN}"
    local crit_days="${3:-$SCRUB_AGE_CRIT}"

    local status_output=$(zpool status "$pool" 2>/dev/null)
    local scrub_line=$(echo "$status_output" | grep -E "scrub|resilver" | head -1)

    if [[ -z "$scrub_line" ]]; then
        # No active scrub, check last scrub
        local last_scrub=$(echo "$status_output" | grep -A2 "scan:" | tail -1 | awk '{print $1,$2,$3,$4}')
        if [[ -n "$last_scrub" && "$last_scrub" != "none" ]]; then
            local scrub_date=$(date -d "$last_scrub" +%s 2>/dev/null || echo 0)
            local now=$(date +%s)
            local days=$(( (now - scrub_date) / 86400 ))

            local nagios_status="OK"
            local message="Last scrub on $pool: $last_scrub (${days} days ago)"

            if [[ $days -ge $crit_days ]]; then
                nagios_status="CRITICAL"
                message="Pool $pool: No scrub for ${days} days (critical: ${crit_days})"
            elif [[ $days -ge $warn_days ]]; then
                nagios_status="WARNING"
                message="Pool $pool: No scrub for ${days} days (warning: ${warn_days})"
            fi

            echo "$nagios_status|$message|scrub_age=$days;$warn_days;$crit_days"
        else
            echo "UNKNOWN|Pool $pool: No scrub history found|scrub_age=-1"
        fi
    else
        # Active scrub
        local progress=$(echo "$scrub_line" | grep -oE '[0-9.]+%' | head -1)
        local message="Pool $pool: Scrub in progress ($progress)"
        echo "OK|$message|scrub_active=1"
    fi
}

# Check fragmentation
check_fragmentation() {
    local pool="$1"
    local warn_thresh="${2:-$FRAGMENTATION_WARN}"
    local crit_thresh="${3:-$FRAGMENTATION_CRIT}"

    # Get fragmentation from zpool list (if available) or estimate
    local frag=$(zpool list -H -o fragmentation "$pool" 2>/dev/null | sed 's/%//')

    if [[ -z "$frag" || "$frag" == "-" ]]; then
        echo "UNKNOWN|Pool $pool: Fragmentation data not available|fragmentation=-1"
        return
    fi

    local nagios_status="OK"
    local message="Pool $pool fragmentation: ${frag}%"

    if [[ $frag -ge $crit_thresh ]]; then
        nagios_status="CRITICAL"
        message="Pool $pool fragmentation: ${frag}% (critical: ${crit_thresh}%)"
    elif [[ $frag -ge $warn_thresh ]]; then
        nagios_status="WARNING"
        message="Pool $pool fragmentation: ${frag}% (warning: ${warn_thresh}%)"
    fi

    echo "$nagios_status|$message|fragmentation=$frag%;$warn_thresh;$crit_thresh"
}

# Check ZFS events/errors
check_events() {
    local pool="$1"

    # Check for errors in zpool status
    local status_output=$(zpool status -v "$pool" 2>/dev/null)
    local errors=$(echo "$status_output" | grep -c "CKSUM\|READ\|WRITE" || true)

    local nagios_status="OK"
    local message="Pool $pool: No errors detected"

    if [[ $errors -gt 0 ]]; then
        nagios_status="CRITICAL"
        message="Pool $pool: $errors checksum/read/write errors detected"
    fi

    # Check dmesg for ZFS errors
    local kernel_errors=$(dmesg -T -l err,crit,alert,emerg 2>/dev/null | grep -i zfs | wc -l)
    if [[ $kernel_errors -gt 0 ]]; then
        if [[ "$nagios_status" == "OK" ]]; then
            nagios_status="WARNING"
        fi
        message="$message; $kernel_errors kernel ZFS errors in dmesg"
    fi

    echo "$nagios_status|$message|errors=$errors kernel_errors=$kernel_errors"
}

# Check performance (IOPS, latency)
check_performance() {
    local pool="$1"

    # Use zpool iostat for basic performance metrics
    local iostat=$(zpool iostat "$pool" 1 2 2>/dev/null | tail -1)
    if [[ -z "$iostat" ]]; then
        echo "UNKNOWN|Pool $pool: Unable to get performance data|iops=0 latency=0"
        return
    fi

    local read_iops=$(echo "$iostat" | awk '{print $3}')
    local write_iops=$(echo "$iostat" | awk '{print $4}')
    local read_bw=$(echo "$iostat" | awk '{print $5}')
    local write_bw=$(echo "$iostat" | awk '{print $6}')

    echo "OK|Pool $pool: Read IOPS=$read_iops Write IOPS=$write_iops Read BW=$read_bw Write BW=$write_bw|read_iops=$read_iops write_iops=$write_iops read_bw=$read_bw write_bw=$write_bw"
}

# Run all checks
run_all_checks() {
    local pools=($(get_pools))
    local overall_status="OK"
    local results=()

    for pool in "${pools[@]}"; do
        info "Checking pool: $pool"

        local checks=(
            "$(check_health "$pool")"
            "$(check_capacity "$pool")"
            "$(check_scrub "$pool")"
            "$(check_fragmentation "$pool")"
            "$(check_events "$pool")"
            "$(check_performance "$pool")"
        )

        for check in "${checks[@]}"; do
            local status="${check%%|*}"
            local message="${check#*|}"
            message="${message%%|*}"
            results+=("$pool: $status - $message")

            # Update overall status
            case "$status" in
                CRITICAL) overall_status="CRITICAL" ;;
                WARNING) [[ "$overall_status" != "CRITICAL" ]] && overall_status="WARNING" ;;
                UNKNOWN) [[ "$overall_status" == "OK" ]] && overall_status="UNKNOWN" ;;
            esac
        done
    done

    # Output results
    for result in "${results[@]}"; do
        echo "$result"
    done

    echo "OVERALL: $overall_status"
    return 0
}

# Generate JSON report
generate_json_report() {
    local pools=($(get_pools))
    local json="{"
    json+="\"timestamp\": \"$(date -Iseconds)\","
    json+="\"pools\": {"

    local first_pool=true
    for pool in "${pools[@]}"; do
        [[ "$first_pool" == "true" ]] || json+=","
        first_pool=false

        json+="\"$pool\": {"

        local checks=(
            "health:$(check_health "$pool")"
            "capacity:$(check_capacity "$pool")"
            "scrub:$(check_scrub "$pool")"
            "fragmentation:$(check_fragmentation "$pool")"
            "events:$(check_events "$pool")"
            "performance:$(check_performance "$pool")"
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

# Generate Prometheus metrics
generate_prometheus() {
    local pools=($(get_pools))

    for pool in "${pools[@]}"; do
        # Health
        local health=$(zpool list -H -o health "$pool")
        local health_val=0
        case "$health" in
            ONLINE) health_val=0 ;;
            DEGRADED) health_val=1 ;;
            *) health_val=2 ;;
        esac
        echo "zfs_pool_health{pool=\"$pool\"} $health_val"

        # Capacity
        local capacity=$(zpool list -H -o capacity "$pool" | sed 's/%//')
        echo "zfs_pool_capacity_percent{pool=\"$pool\"} $capacity"

        local size=$(zpool list -H -o size "$pool" | sed 's/[A-Z]//g')
        local alloc=$(zpool list -H -o alloc "$pool" | sed 's/[A-Z]//g')
        local free=$(zpool list -H -o free "$pool" | sed 's/[A-Z]//g')
        echo "zfs_pool_size_bytes{pool=\"$pool\"} $size"
        echo "zfs_pool_allocated_bytes{pool=\"$pool\"} $alloc"
        echo "zfs_pool_free_bytes{pool=\"$pool\"} $free"

        # Fragmentation
        local frag=$(zpool list -H -o fragmentation "$pool" 2>/dev/null | sed 's/%//' || echo 0)
        echo "zfs_pool_fragmentation_percent{pool=\"$pool\"} $frag"

        # Scrub age
        local status_output=$(zpool status "$pool" 2>/dev/null)
        local last_scrub=$(echo "$status_output" | grep -A2 "scan:" | tail -1 | awk '{print $1,$2,$3,$4}')
        if [[ -n "$last_scrub" && "$last_scrub" != "none" ]]; then
            local scrub_date=$(date -d "$last_scrub" +%s 2>/dev/null || echo 0)
            local now=$(date +%s)
            local days=$(( (now - scrub_date) / 86400 ))
            echo "zfs_pool_scrub_age_days{pool=\"$pool\"} $days"
        fi

        # Errors
        local errors=$(echo "$status_output" | grep -c "CKSUM\|READ\|WRITE" || echo 0)
        echo "zfs_pool_errors_total{pool=\"$pool\"} $errors"
    done
}

# Daemon mode
run_daemon() {
    local interval="${MONITOR_INTERVAL:-300}"  # 5 minutes default

    info "Starting ZFS monitoring daemon (interval: ${interval}s)"

    while true; do
        run_all_checks
        sleep "$interval"
    done
}

# Main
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
            check|capacity|health|scrub|performance|fragmentation|events|report|daemon)
                command="$1"; shift; break ;;
            *) error "Unknown option: $1"; usage; exit 1 ;;
        esac
    done

    load_config

    # Override thresholds if provided
    [[ -n "$warn_thresh" ]] && CAPACITY_WARN="$warn_thresh"
    [[ -n "$crit_thresh" ]] && CAPACITY_CRIT="$crit_thresh"

    case "$command" in
        check)
            run_all_checks
            ;;
        capacity)
            for pool in $(get_pools); do
                check_capacity "$pool" "$CAPACITY_WARN" "$CAPACITY_CRIT"
            done
            ;;
        health)
            for pool in $(get_pools); do
                check_health "$pool"
            done
            ;;
        scrub)
            for pool in $(get_pools); do
                check_scrub "$pool"
            done
            ;;
        performance)
            for pool in $(get_pools); do
                check_performance "$pool"
            done
            ;;
        fragmentation)
            for pool in $(get_pools); do
                check_fragmentation "$pool"
            done
            ;;
        events)
            for pool in $(get_pools); do
                check_events "$pool"
            done
            ;;
        report)
            case "$output_format" in
                json) generate_json_report ;;
                prometheus) generate_prometheus ;;
                *) run_all_checks ;;
            esac
            ;;
        daemon)
            run_daemon
            ;;
        *)
            error "Unknown command: $command"
            usage
            exit 1
            ;;
    esac
}

main "$@"