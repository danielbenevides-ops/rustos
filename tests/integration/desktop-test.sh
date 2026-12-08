#!/bin/bash
# RUSTOS Desktop Environment Integration Test Script
# Run this script inside QEMU after boot and niri startup to verify desktop components

set -euo pipefail

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

PASS_COUNT=0
FAIL_COUNT=0
TESTS=()

log_info() {
    echo -e "${YELLOW}[INFO]${NC} $1"
}

log_pass() {
    echo -e "${GREEN}[PASS]${NC} $1"
    ((PASS_COUNT++))
    TESTS+=("PASS: $1")
}

log_fail() {
    echo -e "${RED}[FAIL]${NC} $1"
    ((FAIL_COUNT++))
    TESTS+=("FAIL: $1")
}

test_niri_starts() {
    log_info "Testing: niri compositor starts"
    if pidof niri >/dev/null 2>&1; then
        log_pass "niri process is running"
        return 0
    else
        log_fail "niri process not found"
        return 1
    fi
}

test_waybar_renders() {
    log_info "Testing: waybar status bar"
    if pidof waybar >/dev/null 2>&1; then
        log_pass "waybar process is running"
        
        # Check waybar modules
        sleep 1
        if pgrep -f "waybar.*cpu" >/dev/null 2>&1; then
            log_pass "waybar CPU module active"
        fi
        if pgrep -f "waybar.*memory" >/dev/null 2>&1; then
            log_pass "waybar memory module active"
        fi
        if pgrep -f "waybar.*network" >/dev/null 2>&1; then
            log_pass "waybar network module active"
        fi
        if pgrep -f "waybar.*pulseaudio" >/dev/null 2>&1; then
            log_pass "waybar audio module active"
        fi
        if pgrep -f "waybar.*clock" >/dev/null 2>&1; then
            log_pass "waybar clock module active"
        fi
        return 0
    else
        log_fail "waybar process not found"
        return 1
    fi
}

test_foot_opens() {
    log_info "Testing: foot terminal launches"
    foot -e true &
    sleep 2
    if pidof foot >/dev/null 2>&1; then
        log_pass "foot terminal launches successfully"
        pkill foot 2>/dev/null || true
        return 0
    else
        log_fail "foot terminal failed to launch"
        return 1
    fi
}

test_yamiwall_displays() {
    log_info "Testing: yamiwall animated wallpaper"
    if pidof yamiwall >/dev/null 2>&1 || pidof yamiwall-wayland >/dev/null 2>&1; then
        log_pass "yamiwall process is running"
        return 0
    else
        log_fail "yamiwall process not found"
        return 1
    fi
}

test_waybar_audio_visualizer() {
    log_info "Testing: waybar audio visualizer with PipeWire"
    
    # Check PipeWire
    if pactl info 2>/dev/null | grep -q "Server Name.*PulseAudio"; then
        log_pass "PipeWire/PulseAudio is running"
    else
        log_fail "PipeWire/PulseAudio not running"
        return 1
    fi
    
    # Check waybar
    if ! pidof waybar >/dev/null 2>&1; then
        log_fail "waybar not running"
        return 1
    fi
    
    # Check audio visualizer module exists in waybar config
    if grep -q "custom/audio-visualizer" ~/.config/waybar/config.jsonc 2>/dev/null; then
        log_pass "waybar audio-visualizer module configured"
    else
        log_fail "waybar audio-visualizer module not configured"
        return 1
    fi
    
    # Check audio visualizer script exists
    if [[ -f ~/.local/bin/waybar-audio-visualizer ]]; then
        log_pass "waybar-audio-visualizer script exists"
    else
        log_fail "waybar-audio-visualizer script not found"
        return 1
    fi
    
    return 0
}

test_foot_transparency() {
    log_info "Testing: foot terminal transparency/blur"
    
    # Check foot config for transparency settings
    if grep -q "background-alpha" ~/.config/foot/foot.ini 2>/dev/null; then
        log_pass "foot transparency config found (background-alpha)"
    elif grep -q "alpha" ~/.config/foot/foot.ini 2>/dev/null; then
        log_pass "foot transparency config found (alpha)"
    else
        # Check niri config for window blur
        if grep -q "background-alpha\|blur-radius" ~/.config/niri/config.kdl 2>/dev/null; then
            log_pass "niri window blur/transparency configured (used by foot)"
        else
            log_fail "No transparency/blur config found for foot"
            return 1
        fi
    fi
    
    # Launch foot and verify it runs
    foot -e sh -c 'echo "transparency test"; sleep 3' &
    sleep 2
    if pidof foot >/dev/null 2>&1; then
        log_pass "foot launches with transparency config"
        pkill foot 2>/dev/null || true
        return 0
    else
        log_fail "foot failed to launch"
        return 1
    fi
}

test_keyboard_shortcuts() {
    log_info "Testing: keyboard shortcuts (Super+Return, Super+D)"
    
    # Check niri config for Super+Return (terminal)
    if grep -q 'Super+Return' ~/.config/niri/config.kdl 2>/dev/null || grep -q 'Super-Return' ~/.config/niri/config.kdl 2>/dev/null; then
        log_pass "Super+Return binding found in niri config"
    else
        log_fail "Super+Return binding not found in niri config"
        return 1
    fi
    
    # Check niri config for Super+D (launcher)
    if grep -q 'Super+D' ~/.config/niri/config.kdl 2>/dev/null || grep -q 'Super-D' ~/.config/niri/config.kdl 2>/dev/null; then
        log_pass "Super+D binding found in niri config"
    else
        log_fail "Super+D binding not found in niri config"
        return 1
    fi
    
    # Check fuzzel config exists
    if [[ -f ~/.config/fuzzel/fuzzel.ini ]]; then
        log_pass "fuzzel launcher config exists"
    else
        log_fail "fuzzel launcher config not found"
        return 1
    fi
    
    return 0
}

test_workspace_switching() {
    log_info "Testing: workspace switching (Super+1-9)"
    
    local count=0
    for i in {1..9}; do
        if grep -q "Super+${i}" ~/.config/niri/config.kdl 2>/dev/null || grep -q "Super-${i}" ~/.config/niri/config.kdl 2>/dev/null; then
            ((count++))
        fi
    done
    
    if [[ $count -eq 9 ]]; then
        log_pass "All 9 workspace bindings (Super+1-9) found"
        return 0
    else
        log_fail "Only $count/9 workspace bindings found"
        return 1
    fi
}

test_window_management() {
    log_info "Testing: window management (tiling, floating, fullscreen)"
    
    local missing=()
    
    if grep -q "toggle-floating" ~/.config/niri/config.kdl 2>/dev/null; then
        log_pass "Floating window toggle binding found"
    else
        log_fail "Floating window toggle binding not found"
        missing+=("floating")
    fi
    
    if grep -q "toggle-fullscreen" ~/.config/niri/config.kdl 2>/dev/null; then
        log_pass "Fullscreen toggle binding found"
    else
        log_fail "Fullscreen toggle binding not found"
        missing+=("fullscreen")
    fi
    
    # Check for tiling/layout (niri uses tiling by default)
    if grep -q "toggle-split\|focus-column\|move-column" ~/.config/niri/config.kdl 2>/dev/null; then
        log_pass "Tiling layout controls found"
    else
        log_fail "Tiling layout controls not found"
        missing+=("tiling")
    fi
    
    if [[ ${#missing[@]} -eq 0 ]]; then
        return 0
    else
        return 1
    fi
}

# Main test runner
main() {
    echo "=========================================="
    echo "  RUSTOS Desktop Integration Tests"
    echo "=========================================="
    echo ""
    
    # Run all tests
    test_niri_starts
    test_waybar_renders
    test_foot_opens
    test_yamiwall_displays
    test_waybar_audio_visualizer
    test_foot_transparency
    test_keyboard_shortcuts
    test_workspace_switching
    test_window_management
    
    echo ""
    echo "=========================================="
    echo "  Test Summary"
    echo "=========================================="
    echo -e "Passed: ${GREEN}$PASS_COUNT${NC}"
    echo -e "Failed: ${RED}$FAIL_COUNT${NC}"
    echo ""
    
    for test in "${TESTS[@]}"; do
        if [[ $test == PASS* ]]; then
            echo -e "  ${GREEN}✓${NC} ${test#PASS: }"
        else
            echo -e "  ${RED}✗${NC} ${test#FAIL: }"
        fi
    done
    
    echo ""
    if [[ $FAIL_COUNT -eq 0 ]]; then
        echo -e "${GREEN}All tests passed!${NC}"
        exit 0
    else
        echo -e "${RED}$FAIL_COUNT test(s) failed${NC}"
        exit 1
    fi
}

main "$@"