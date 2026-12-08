#!/usr/bin/env bash
#
# RUSTOS QEMU Integration Test Automation Script
#
# Comprehensive QEMU/KVM test automation for RUSTOS ISO testing.
# Boots ISO, runs test suite via serial console, captures screenshots via VNC,
# and generates JUnit XML reports for CI integration.
#
# Usage: ./qemu_test.sh <iso_path> [options]
#
# Options:
#   --uefi          Use UEFI boot mode (requires OVMF)
#   --bios          Use BIOS boot mode (default)
#   --desktop       Test desktop profile (starts niri, waybar, foot, yamiwall)
#   --timeout N     Boot timeout in seconds (default: 120)
#   --memory N      Memory in MB (default: 2048)
#   --cpus N        Number of CPUs (default: 2)
#   --vnc-display N VNC display number (default: 0)
#   --output-dir DIR Output directory for artifacts (default: ./test-results)
#   --no-kvm        Disable KVM acceleration
#   --debug         Enable debug output
#   --help          Show this help

set -euo pipefail

# Script configuration
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
DEFAULT_TIMEOUT=120
DEFAULT_MEMORY=2048
DEFAULT_CPUS=2
DEFAULT_VNC_DISPLAY=0
DEFAULT_OUTPUT_DIR="${PROJECT_ROOT}/test-results"

# Global variables
ISO_PATH=""
BOOT_MODE="bios"
TEST_DESKTOP=false
BOOT_TIMEOUT=$DEFAULT_TIMEOUT
MEMORY=$DEFAULT_MEMORY
CPUS=$DEFAULT_CPUS
VNC_DISPLAY=$DEFAULT_VNC_DISPLAY
OUTPUT_DIR=$DEFAULT_OUTPUT_DIR
USE_KVM=true
DEBUG=false

QEMU_PID=""
VNC_PID=""
SERIAL_LOG=""
SCREENSHOT_FILE=""
JUNIT_FILE=""
TEST_START_TIME=""
TEST_END_TIME=""

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Test results tracking
declare -A TEST_RESULTS
TOTAL_TESTS=0
PASSED_TESTS=0
FAILED_TESTS=0
SKIPPED_TESTS=0

# ============================================================================
# Utility Functions
# ============================================================================

log() {
    local level="$1"
    shift
    local msg="$*"
    local timestamp=$(date '+%Y-%m-%d %H:%M:%S')
    case "$level" in
        INFO)  echo -e "${GREEN}[INFO]${NC}  ${timestamp} $msg" ;;
        WARN)  echo -e "${YELLOW}[WARN]${NC}  ${timestamp} $msg" ;;
        ERROR) echo -e "${RED}[ERROR]${NC} ${timestamp} $msg" ;;
        DEBUG) [[ "$DEBUG" == "true" ]] && echo -e "${BLUE}[DEBUG]${NC} ${timestamp} $msg" ;;
    esac
}

die() {
    log ERROR "$*"
    cleanup
    exit 1
}

cleanup() {
    log DEBUG "Cleaning up processes..."
    exec 3>&- 2>/dev/null || true
    exec 4>&- 2>/dev/null || true
    [[ -n "$QEMU_PID" ]] && kill -TERM "$QEMU_PID" 2>/dev/null || true
    [[ -n "$VNC_PID" ]] && kill -TERM "$VNC_PID" 2>/dev/null || true
    wait "$QEMU_PID" 2>/dev/null || true
    wait "$VNC_PID" 2>/dev/null || true
    rm -f "${OUTPUT_DIR}/qemu_serial.in" "${OUTPUT_DIR}/qemu_serial.out" 2>/dev/null || true
}

trap cleanup EXIT INT TERM

# ============================================================================
# Argument Parsing
# ============================================================================

usage() {
    cat <<EOF
Usage: $0 <iso_path> [options]

Options:
  --uefi              Use UEFI boot mode (requires OVMF firmware)
  --bios              Use BIOS boot mode (default)
  --desktop           Test desktop profile (starts niri, waybar, foot, yamiwall)
  --timeout N         Boot timeout in seconds (default: $DEFAULT_TIMEOUT)
  --memory N          Memory in MB (default: $DEFAULT_MEMORY)
  --cpus N            Number of CPUs (default: $DEFAULT_CPUS)
  --vnc-display N     VNC display number (default: $DEFAULT_VNC_DISPLAY)
  --output-dir DIR    Output directory for artifacts (default: $DEFAULT_OUTPUT_DIR)
  --no-kvm            Disable KVM acceleration
  --debug             Enable debug output
  --help              Show this help

Examples:
  $0 rustos.iso
  $0 rustos.iso --uefi --desktop --timeout 180
  $0 rustos.iso --bios --output-dir /tmp/results --debug

Requirements:
  - QEMU with KVM support (Linux host)
  - OVMF firmware for UEFI mode (edk2-ovmf package)
  - x11vnc or tigervnc for screenshot capture
  - expect for serial console automation
EOF
    exit 0
}

parse_args() {
    if [[ $# -eq 0 ]]; then
        usage
    fi

    ISO_PATH="$1"
    shift

    while [[ $# -gt 0 ]]; do
        case "$1" in
            --uefi)       BOOT_MODE="uefi" ;;
            --bios)       BOOT_MODE="bios" ;;
            --desktop)    TEST_DESKTOP=true ;;
            --timeout)    BOOT_TIMEOUT="${2:-}"; shift ;;
            --memory)     MEMORY="${2:-}"; shift ;;
            --cpus)       CPUS="${2:-}"; shift ;;
            --vnc-display) VNC_DISPLAY="${2:-}"; shift ;;
            --output-dir) OUTPUT_DIR="${2:-}"; shift ;;
            --no-kvm)     USE_KVM=false ;;
            --debug)      DEBUG=true ;;
            --help)       usage ;;
            *)            die "Unknown option: $1" ;;
        esac
        shift
    done

    # Validate ISO path
    [[ -f "$ISO_PATH" ]] || die "ISO file not found: $ISO_PATH"
    ISO_PATH="$(realpath "$ISO_PATH")"

    # Validate numeric arguments
    [[ "$BOOT_TIMEOUT" =~ ^[0-9]+$ ]] || die "Invalid timeout: $BOOT_TIMEOUT"
    [[ "$MEMORY" =~ ^[0-9]+$ ]] || die "Invalid memory: $MEMORY"
    [[ "$CPUS" =~ ^[0-9]+$ ]] || die "Invalid CPU count: $CPUS"
    [[ "$VNC_DISPLAY" =~ ^[0-9]+$ ]] || die "Invalid VNC display: $VNC_DISPLAY"

    # Create output directory
    mkdir -p "$OUTPUT_DIR"

    # Set output file paths
    local iso_name=$(basename "$ISO_PATH" .iso)
    SERIAL_LOG="${OUTPUT_DIR}/${iso_name}_serial.log"
    SCREENSHOT_FILE="${OUTPUT_DIR}/${iso_name}_screenshot.png"
    JUNIT_FILE="${OUTPUT_DIR}/${iso_name}_junit.xml"
}

# ============================================================================
# Dependency Checks
# ============================================================================

check_dependencies() {
    log INFO "Checking dependencies..."

    local missing=()

    command -v qemu-system-x86_64 >/dev/null || missing+=("qemu-system-x86_64")
    command -v expect >/dev/null || missing+=("expect")
    command -v x11vnc >/dev/null || command -v vncviewer >/dev/null || missing+=("x11vnc or tigervnc")
    command -v xwd >/dev/null || missing+=("xwd (x11-apps)")
    command -v convert >/dev/null || missing+=("imagemagick")

    if [[ "$BOOT_MODE" == "uefi" ]]; then
        local ovmf_paths=(
            "/usr/share/edk2-ovmf/OVMF_CODE.fd"
            "/usr/share/OVMF/OVMF_CODE.fd"
            "/usr/share/ovmf/OVMF_CODE.fd"
            "/usr/local/share/edk2-ovmf/OVMF_CODE.fd"
        )
        local found=false
        for p in "${ovmf_paths[@]}"; do
            [[ -f "$p" ]] && found=true && break
        done
        $found || missing+=("OVMF firmware (edk2-ovmf)")
    fi

    if [[ ${#missing[@]} -gt 0 ]]; then
        log ERROR "Missing dependencies: ${missing[*]}"
        log ERROR "Install them with your package manager:"
        log ERROR "  Arch:    pacman -S qemu-base edk2-ovmf x11vnc imagemagick expect"
        log ERROR "  Debian:  apt install qemu-system-x86 ovmf x11vnc imagemagick expect"
        log ERROR "  Fedora:  dnf install qemu-system-x86 edk2-ovmf x11vnc ImageMagick expect"
        die "Please install missing dependencies"
    fi

    # Check KVM
    if [[ "$USE_KVM" == "true" ]]; then
        [[ -r /dev/kvm ]] || die "KVM not available (/dev/kvm missing or no permission)"
        log INFO "KVM acceleration: enabled"
    else
        log WARN "KVM acceleration: disabled (--no-kvm)"
    fi

    log INFO "All dependencies satisfied"
}

# ============================================================================
# QEMU Launch
# ============================================================================

build_qemu_cmd() {
    local cmd=("qemu-system-x86_64")

    # Machine and acceleration
    cmd+=("-machine" "q35,accel=kvm:tcg")
    [[ "$USE_KVM" == "true" ]] && cmd+=("-enable-kvm")
    cmd+=("-cpu" "host")

    # Memory and CPU
    cmd+=("-m" "${MEMORY}M")
    cmd+=("-smp" "${CPUS}")

    # Boot mode
    if [[ "$BOOT_MODE" == "uefi" ]]; then
        local ovmf_code=""
        for p in "/usr/share/edk2-ovmf/OVMF_CODE.fd" "/usr/share/OVMF/OVMF_CODE.fd" "/usr/share/ovmf/OVMF_CODE.fd"; do
            [[ -f "$p" ]] && ovmf_code="$p" && break
        done
        local ovmf_vars="${ovmf_code%_CODE.fd}_VARS.fd"
        [[ -f "$ovmf_vars" ]] || ovmf_vars="/tmp/OVMF_VARS_${$}.fd"
        cp -f "$ovmf_code" "$ovmf_vars" 2>/dev/null || true

        cmd+=("-drive" "if=pflash,format=raw,readonly=on,file=${ovmf_code}")
        cmd+=("-drive" "if=pflash,format=raw,file=${ovmf_vars}")
        cmd+=("-bios" "none")
    else
        cmd+=("-bios" "default")
    fi

    # ISO as CD-ROM
    cmd+=("-cdrom" "$ISO_PATH")

    # Serial console for automation (using named pipe)
    cmd+=("-serial" "pipe:${OUTPUT_DIR}/qemu_serial")
    cmd+=("-serial" "file:${SERIAL_LOG}")

    # VNC for screenshots
    cmd+=("-vnc" ":${VNC_DISPLAY}")

    # Network (user-mode with port forwarding)
    cmd+=("-netdev" "user,id=net0,hostfwd=tcp::2222-:22")
    cmd+=("-device" "virtio-net-pci,netdev=net0")

    # Display (headless but with VGA for VNC)
    cmd+=("-display" "none")
    cmd+=("-vga" "std")

    # RNG for faster boot
    cmd+=("-object" "rng-random,filename=/dev/urandom,id=rng0")
    cmd+=("-device" "virtio-rng-pci,rng=rng0")

    echo "${cmd[@]}"
}

launch_qemu() {
    log INFO "Launching QEMU (${BOOT_MODE} mode)..."
    local qemu_cmd=$(build_qemu_cmd)
    log DEBUG "QEMU command: $qemu_cmd"

    # Create named pipe for serial communication (QEMU creates the in/out pipes)
    rm -f "${OUTPUT_DIR}/qemu_serial.in" "${OUTPUT_DIR}/qemu_serial.out"

    # Launch QEMU
    eval "$qemu_cmd" &
    QEMU_PID=$!
    log DEBUG "QEMU PID: $QEMU_PID"

    # Wait for QEMU to create the pipes
    local max_wait=10
    local waited=0
    while [[ ! -p "${OUTPUT_DIR}/qemu_serial.in" || ! -p "${OUTPUT_DIR}/qemu_serial.out" ]]; do
        sleep 1
        waited=$((waited + 1))
        [[ $waited -ge $max_wait ]] && die "QEMU serial pipes not created after ${max_wait}s"
    done

    # Open the pipes for reading/writing
    exec 3<>"${OUTPUT_DIR}/qemu_serial.in"
    exec 4<>"${OUTPUT_DIR}/qemu_serial.out"

    # Give QEMU time to start
    sleep 3

    # Verify QEMU is running
    kill -0 "$QEMU_PID" 2>/dev/null || die "QEMU failed to start"

    # Start VNC viewer for screenshot capture
    launch_vnc_viewer
}

launch_vnc_viewer() {
    log DEBUG "Starting VNC viewer on display :${VNC_DISPLAY}..."
    # Use x11vnc to connect to QEMU's VNC server and keep it alive
    x11vnc -display ":${VNC_DISPLAY}" -forever -shared -quiet -bg -o "${OUTPUT_DIR}/vnc.log" 2>/dev/null &
    VNC_PID=$!
    sleep 2
}

# ============================================================================
# Boot Detection and Serial Interaction
# ============================================================================

wait_for_boot() {
    log INFO "Waiting for boot completion (timeout: ${BOOT_TIMEOUT}s)..."
    TEST_START_TIME=$(date -u +"%Y-%m-%dT%H:%M:%SZ")

    local expect_script=$(cat <<'EXPECT_EOF'
#!/usr/bin/expect -f

set timeout [lindex $argv 0]
set serial_log [lindex $argv 1]
set boot_mode [lindex $argv 2]

log_file -noappend $serial_log
log_user 0

spawn -open [open /dev/stdin r] [open /dev/stdout w]

# Wait for various boot stages
set stages {
    "kernel"       "Linux version"
    "initramfs"    "initramfs"
    "runit"        "runit"
    "udevd"        "udevd"
    "dhcpcd"       "dhcpcd"
    "login"        "login:"
}

set current_stage 0
set total_stages [llength $stages]

while {$current_stage < $total_stages} {
    set stage_name [lindex $stages [expr {$current_stage * 2}]]
    set stage_pattern [lindex $stages [expr {$current_stage * 2 + 1}]]

    expect {
        -re $stage_pattern {
            puts "STAGE_COMPLETE:$stage_name"
            incr current_stage
            exp_continue
        }
        timeout {
            puts "STAGE_TIMEOUT:$stage_name"
            exit 1
        }
        eof {
            puts "STAGE_EOF:$stage_name"
            exit 1
        }
    }
}

puts "BOOT_COMPLETE"
interact
EXPECT_EOF
)

    echo "$expect_script" > "${OUTPUT_DIR}/wait_boot.exp"
    chmod +x "${OUTPUT_DIR}/wait_boot.exp"

    # Run expect script with QEMU serial output
    # We pipe QEMU's stdout to expect
    timeout "$BOOT_TIMEOUT" expect "${OUTPUT_DIR}/wait_boot.exp" "$BOOT_TIMEOUT" "$SERIAL_LOG" "$BOOT_MODE" \
        < <(tail -f /dev/null & exec cat) \
        2>&1 | tee -a "$SERIAL_LOG" || {
        log ERROR "Boot timeout or failure"
        return 1
    }

    log INFO "Boot completed successfully"
    return 0
}

# Alternative: simpler boot wait using grep on serial log
wait_for_boot_simple() {
    log INFO "Waiting for login prompt (timeout: ${BOOT_TIMEOUT}s)..."
    local start_time=$(date +%s)
    local login_found=false

    while [[ $(($(date +%s) - start_time)) -lt $BOOT_TIMEOUT ]]; do
        if [[ -f "$SERIAL_LOG" ]] && grep -q "login:" "$SERIAL_LOG"; then
            login_found=true
            break
        fi
        sleep 1
    done

    if [[ "$login_found" == "true" ]]; then
        log INFO "Login prompt detected"
        return 0
    else
        log ERROR "Login prompt not found within ${BOOT_TIMEOUT}s"
        return 1
    fi
}

# Boot wait using serial pipe (more reliable)
wait_for_boot_pipe() {
    log INFO "Waiting for boot completion via serial pipe (timeout: ${BOOT_TIMEOUT}s)..."
    TEST_START_TIME=$(date -u +"%Y-%m-%dT%H:%M:%SZ")

    local stages=("kernel:Linux version" "initramfs:initramfs" "runit:runit" "udevd:udevd" "dhcpcd:dhcpcd" "login:login:")
    local start_time=$(date +%s)

    for stage in "${stages[@]}"; do
        local stage_name="${stage%%:*}"
        local stage_pattern="${stage#*:}"

        log DEBUG "Waiting for stage: $stage_name ($stage_pattern)"
        local found=false

        while [[ $(($(date +%s) - start_time)) -lt $BOOT_TIMEOUT ]]; do
            if [[ -f "$SERIAL_LOG" ]] && grep -q "$stage_pattern" "$SERIAL_LOG"; then
                log INFO "Stage complete: $stage_name"
                found=true
                break
            fi
            sleep 1
        done

        if [[ "$found" == "false" ]]; then
            log ERROR "Stage timeout: $stage_name"
            return 1
        fi
    done

    log INFO "Boot completed successfully"
    return 0
}

# ============================================================================
# Test Execution via Serial Console (using named pipe)
# ============================================================================

send_serial_cmd() {
    local cmd="$1"
    echo "$cmd" >&3
    sleep 0.5
}

read_serial_output() {
    local timeout="$1"
    local pattern="${2:-}"
    local output=""
    local start_time=$(date +%s)

    while [[ $(($(date +%s) - start_time)) -lt $timeout ]]; do
        if read -t 1 -r line <&4; then
            output+="$line\n"
            if [[ -n "$pattern" ]] && [[ "$line" =~ $pattern ]]; then
                echo "$output"
                return 0
            fi
        fi
    done
    echo "$output"
    return 1
}

run_test_command() {
    local test_name="$1"
    local command="$2"
    local expected_pattern="${3:-# }"
    local timeout="${4:-30}"

    TOTAL_TESTS=$((TOTAL_TESTS + 1))
    local test_start=$(date +%s)
    local result="FAIL"
    local output=""

    log INFO "Running test: $test_name"
    log DEBUG "Command: $command"

    # Send command via serial pipe
    send_serial_cmd "$command"

    # Read output until prompt or timeout
    output=$(read_serial_output "$timeout" "$expected_pattern")
    local exit_code=$?

    local test_end=$(date +%s)
    local duration=$((test_end - test_start))

    if [[ $exit_code -eq 0 ]]; then
        result="PASS"
        PASSED_TESTS=$((PASSED_TESTS + 1))
        log INFO "Test PASSED: $test_name (${duration}s)"
    else
        result="FAIL"
        FAILED_TESTS=$((FAILED_TESTS + 1))
        log ERROR "Test FAILED: $test_name (${duration}s)"
    fi

    TEST_RESULTS["$test_name"]="$result|$duration|$output"
    return $exit_code
}

run_test_suite() {
    log INFO "Starting test suite..."

    # Wait for login prompt
    log INFO "Waiting for login prompt..."
    local login_output=$(read_serial_output 30 "login:")
    if [[ -z "$login_output" ]]; then
        log ERROR "Login prompt not found"
        return 1
    fi

    # Login as root
    send_serial_cmd "root"
    read_serial_output 10 "Password:|# |\\$ " >/dev/null
    send_serial_cmd ""
    read_serial_output 10 "# |\\$ " >/dev/null

    # Test 1: uname -a
    run_test_command "uname" "uname -a" "# " 10

    # Test 2: ls -la /
    run_test_command "ls_root" "ls -la /" "# " 10

    # Test 3: xbps-query -l
    run_test_command "xbps_query" "xbps-query -l" "# " 30

    # Test 4: runit service status
    run_test_command "runit_status" "sv status /etc/runit/runsvdir/default/*" "# " 15

    # Test 5: ip addr show
    run_test_command "ip_addr" "ip addr show" "# " 10

    # Test 6: ping
    run_test_command "ping" "ping -c 3 8.8.8.8" "# " 20

    if [[ "$TEST_DESKTOP" == "true" ]]; then
        run_desktop_tests
    fi
}

run_desktop_tests() {
    log INFO "Running desktop profile tests..."

    run_test_command "niri_check" "niri --help" "# " 10
    run_test_command "waybar_check" "waybar --version" "# " 10
    run_test_command "foot_check" "foot --version" "# " 10
    run_test_command "yamiwall_check" "yamiwall --version" "# " 10
}

# ============================================================================
# Screenshot Capture via VNC
# ============================================================================

capture_screenshot() {
    log INFO "Capturing screenshot via VNC..."

    local vnc_port=$((5900 + VNC_DISPLAY))
    local host="localhost"

    # Method 1: Use vncdo (best for headless capture)
    if command -v vncdo >/dev/null 2>&1; then
        vncdo -s "$host:$VNC_DISPLAY" capture "$SCREENSHOT_FILE" 2>/dev/null && {
            log INFO "Screenshot saved: $SCREENSHOT_FILE"
            return 0
        }
    fi

    # Method 2: Use vncsnapshot
    if command -v vncsnapshot >/dev/null 2>&1; then
        vncsnapshot -d "$host:$VNC_DISPLAY" "$SCREENSHOT_FILE" 2>/dev/null && {
            log INFO "Screenshot saved: $SCREENSHOT_FILE"
            return 0
        }
    fi

    # Method 3: Use Python with vncdotool
    if command -v python3 >/dev/null 2>&1; then
        python3 -c "
import sys
try:
    from vncdotool import api
    client = api.connect('$host:$VNC_DISPLAY')
    client.captureScreen('$SCREENSHOT_FILE')
    client.disconnect()
    print('OK')
except Exception as e:
    print(f'FAIL: {e}')
    sys.exit(1)
" 2>/dev/null && {
            log INFO "Screenshot saved: $SCREENSHOT_FILE"
            return 0
        }
    fi

    # Method 4: Use netcat to grab raw framebuffer (basic)
    if command -v nc >/dev/null 2>&1; then
        timeout 5 nc "$host" "$vnc_port" < /dev/null > "${SCREENSHOT_FILE}.raw" 2>/dev/null && {
            # Try to convert raw framebuffer
            if command -v convert >/dev/null 2>&1; then
                convert -size 1024x768 -depth 24 "rgb:${SCREENSHOT_FILE}.raw" "$SCREENSHOT_FILE" 2>/dev/null && {
                    log INFO "Screenshot saved: $SCREENSHOT_FILE"
                    rm -f "${SCREENSHOT_FILE}.raw"
                    return 0
                }
            fi
            rm -f "${SCREENSHOT_FILE}.raw"
        }
    fi

    log WARN "Could not capture screenshot (no suitable VNC capture tool)"
    # Create placeholder
    if command -v convert >/dev/null 2>&1; then
        convert -size 1024x768 xc:gray -gravity center \
            -pointsize 24 -annotate 0 "Screenshot unavailable" \
            "$SCREENSHOT_FILE" 2>/dev/null || true
    fi
}

# ============================================================================
# JUnit XML Generation
# ============================================================================

generate_junit_xml() {
    log INFO "Generating JUnit XML report: $JUNIT_FILE"
    TEST_END_TIME=$(date -u +"%Y-%m-%dT%H:%M:%SZ")

    local total_time=0
    for result in "${TEST_RESULTS[@]}"; do
        local duration=$(echo "$result" | cut -d'|' -f2)
        total_time=$((total_time + duration))
    done

    cat > "$JUNIT_FILE" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<testsuite name="RUSTOS QEMU Integration Tests"
           tests="$TOTAL_TESTS"
           failures="$FAILED_TESTS"
           errors="0"
           skipped="$SKIPPED_TESTS"
           time="$total_time"
           timestamp="$TEST_START_TIME"
           hostname="$(hostname)"
           package="rustos.integration">
  <properties>
    <property name="iso_path" value="$ISO_PATH"/>
    <property name="boot_mode" value="$BOOT_MODE"/>
    <property name="test_desktop" value="$TEST_DESKTOP"/>
    <property name="boot_timeout" value="$BOOT_TIMEOUT"/>
    <property name="memory_mb" value="$MEMORY"/>
    <property name="cpus" value="$CPUS"/>
    <property name="kvm_enabled" value="$USE_KVM"/>
  </properties>
EOF

    for test_name in "${!TEST_RESULTS[@]}"; do
        local result_data="${TEST_RESULTS[$test_name]}"
        local result=$(echo "$result_data" | cut -d'|' -f1)
        local duration=$(echo "$result_data" | cut -d'|' -f2)
        local output=$(echo "$result_data" | cut -d'|' -f3-)

        cat >> "$JUNIT_FILE" <<EOF
  <testcase name="$test_name" classname="rustos.integration" time="$duration">
EOF

        if [[ "$result" == "FAIL" ]]; then
            cat >> "$JUNIT_FILE" <<EOF
    <failure message="Test failed" type="AssertionError">
<![CDATA[$output]]>
    </failure>
EOF
        elif [[ "$result" == "SKIP" ]]; then
            cat >> "$JUNIT_FILE" <<EOF
    <skipped message="Test skipped"/>
EOF
        fi

        cat >> "$JUNIT_FILE" <<EOF
    <system-out><![CDATA[$output]]></system-out>
  </testcase>
EOF
    done

    cat >> "$JUNIT_FILE" <<EOF
</testsuite>
EOF

    log INFO "JUnit XML generated: $JUNIT_FILE"
    log INFO "Results: $PASSED_TESTS passed, $FAILED_TESTS failed, $SKIPPED_TESTS skipped out of $TOTAL_TESTS total"
}

# ============================================================================
# Main Execution
# ============================================================================

main() {
    log INFO "========================================"
    log INFO "RUSTOS QEMU Integration Test Automation"
    log INFO "========================================"
    log INFO "ISO: $ISO_PATH"
    log INFO "Boot mode: $BOOT_MODE"
    log INFO "Desktop test: $TEST_DESKTOP"
    log INFO "Output dir: $OUTPUT_DIR"

    check_dependencies
    launch_qemu

    # Wait for boot
    if ! wait_for_boot_pipe; then
        die "Boot failed - check serial log: $SERIAL_LOG"
    fi

    # Run tests
    run_test_suite

    # Capture screenshot
    capture_screenshot

    # Generate report
    generate_junit_xml

    log INFO "========================================"
    log INFO "Test execution complete"
    log INFO "========================================"
    log INFO "Serial log: $SERIAL_LOG"
    log INFO "Screenshot: $SCREENSHOT_FILE"
    log INFO "JUnit XML:  $JUNIT_FILE"

    # Exit with appropriate code
    [[ $FAILED_TESTS -eq 0 ]] && exit 0 || exit 1
}

# Parse arguments and run
parse_args "$@"
main