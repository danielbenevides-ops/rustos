#!/bin/bash
# runit-timer daemon
# Parses timer configs and runs services on schedule

set -euo pipefail

TIMER_DIR="/etc/runit-timers"
SERVICE_DIR="/etc/sv"
LOG_DIR="/var/log/runit-timers"

mkdir -p "$LOG_DIR"

echo "runit-timer daemon started, watching $TIMER_DIR"

# Parse cron schedule
parse_cron() {
    local cron="$1"
    local now_min=$(date +%M)
    local now_hour=$(date +%H)
    local now_day=$(date +%d)
    local now_month=$(date +%m)
    local now_dow=$(date +%u)  # 1-7 (Mon-Sun)
    
    # Simple cron parser (supports basic patterns)
    # Format: minute hour day month dow
    read -r minute hour day month dow <<< "$cron"
    
    match_min=false
    match_hour=false
    match_day=false
    match_month=false
    match_dow=false
    
    check_field() {
        local field="$1"
        local value="$2"
        local name="$3"
        
        if [[ "$field" == "*" ]]; then
            return 0
        fi
        
        # Handle ranges (e.g., 1-5)
        if [[ "$field" == *-* ]]; then
            IFS='-' read -r start end <<< "$field"
            if [[ "$value" -ge "$start" && "$value" -le "$end" ]]; then
                return 0
            fi
            return 1
        fi
        
        # Handle lists (e.g., 1,3,5)
        if [[ "$field" == *,* ]]; then
            IFS=',' read -ra VALUES <<< "$field"
            for v in "${VALUES[@]}"; do
                if [[ "$v" == "$value" ]]; then
                    return 0
                fi
            done
            return 1
        fi
        
        # Handle steps (e.g., */5)
        if [[ "$field" == */* ]]; then
            IFS='/' read -r base step <<< "$field"
            if [[ "$base" == "*" ]]; then
                if [[ "$value" -eq 0 ]] || [[ $((value % step)) -eq 0 ]]; then
                    return 0
                fi
                return 1
            fi
        fi
        
        # Exact match
        if [[ "$field" == "$value" ]]; then
            return 0
        fi
        
        return 1
    }
    
    check_field "$minute" "$now_min" "minute" && match_min=true
    check_field "$hour" "$now_hour" "hour" && match_hour=true
    check_field "$day" "$now_day" "day" && match_day=true
    check_field "$month" "$now_month" "month" && match_month=true
    check_field "$dow" "$now_dow" "dow" && match_dow=true
    
    if $match_min && $match_hour && $match_day && $match_month && $match_dow; then
        return 0
    fi
    return 1
}

# Track last run times to avoid duplicate runs
declare -A LAST_RUN

# Main loop
while true; do
    for TIMER_FILE in "$TIMER_DIR"/*.timer; do
        [[ -f "$TIMER_FILE" ]] || continue
        
        # Parse timer config
        SERVICE=""
        SCHEDULE=""
        USER="root"
        GROUP="root"
        ENV_FILE=""
        RUN_ON_START="false"
        
        while IFS='=' read -r key value; do
            key=$(echo "$key" | xargs)
            value=$(echo "$value" | xargs)
            case "$key" in
                SERVICE) SERVICE="$value" ;;
                SCHEDULE) SCHEDULE="$value" ;;
                USER) USER="$value" ;;
                GROUP) GROUP="$value" ;;
                ENV_FILE) ENV_FILE="$value" ;;
                RUN_ON_START) RUN_ON_START="$value" ;;
            esac
        done < "$TIMER_FILE"
        
        [[ -n "$SERVICE" && -n "$SCHEDULE" ]] || continue
        
        # Check if it's time to run
        if parse_cron "$SCHEDULE"; then
            # Check if already run this minute
            RUN_KEY="${SERVICE}-$(date +%Y%m%d%H%M)"
            if [[ "${LAST_RUN[$RUN_KEY]}" == "1" ]]; then
                continue
            fi
            
            echo "[$(date)] Triggering $SERVICE (schedule: $SCHEDULE)"
            
            # Run the service
            if [[ -d "$SERVICE_DIR/$SERVICE" ]]; then
                # Source environment
                [[ -f "$ENV_FILE" ]] && source "$ENV_FILE"
                
                # Run as specified user
                if [[ "$USER" == "root" ]]; then
                    sv once "$SERVICE" >> "$LOG_DIR/${SERVICE}.log" 2>&1 &
                else
                    runuser -u "$USER" -- sv once "$SERVICE" >> "$LOG_DIR/${SERVICE}.log" 2>&1 &
                fi
                
                LAST_RUN[$RUN_KEY]=1
            else
                echo "[$(date)] ERROR: Service $SERVICE not found in $SERVICE_DIR"
            fi
        fi
    done
    
    # Clean old run keys (keep last hour)
    CURRENT_MIN=$(date +%Y%m%d%H%M)
    for KEY in "${!LAST_RUN[@]}"; do
        KEY_MIN=${KEY##*-}
        if [[ $((CURRENT_MIN - KEY_MIN)) -gt 60 ]]; then
            unset LAST_RUN[$KEY]
        fi
    done
    
    sleep 30  # Check every 30 seconds
done