#!/bin/bash
# RUSTOS Benchmark Runner Script
# Runs all benchmarks on test-minimal, base, and desktop profiles

set -e

BENCHMARK_DIR="/h/rustos/benchmarks"
RESULTS_DIR="/h/rustos/benchmarks/results"
BINARY="$BENCHMARK_DIR/target/release/rustos-benchmarks"

echo "========================================"
echo "RUSTOS Performance Benchmark Suite"
echo "========================================"
echo ""

# Check if binary exists
if [ ! -f "$BINARY" ]; then
    echo "Building benchmark binary..."
    cd "$BENCHMARK_DIR"
    cargo build --release
fi

# Create results directory
mkdir -p "$RESULTS_DIR"

# Function to run benchmarks for a profile
run_profile() {
    local profile=$1
    local iterations=${2:-5}
    
    echo ""
    echo "========================================"
    echo "Running benchmarks for profile: $profile"
    echo "Iterations: $iterations"
    echo "========================================"
    
    "$BINARY" all \
        --profile "$profile" \
        --iterations "$iterations" \
        --output-dir "$RESULTS_DIR/$profile" \
        --config "$BENCHMARK_DIR/config.toml" \
        2>&1 | tee "$RESULTS_DIR/$profile/benchmark.log"
    
    echo "Completed profile: $profile"
}

# Run on all profiles
echo "Starting benchmark run on all profiles..."
echo "Results will be saved to: $RESULTS_DIR"
echo ""

# Test-minimal (fastest)
run_profile "test-minimal" 5

# Base profile
run_profile "base" 5

# Desktop profile (slowest)
run_profile "desktop" 5

echo ""
echo "========================================"
echo "All benchmarks completed!"
echo "========================================"
echo ""
echo "Results available in:"
echo "  $RESULTS_DIR/test-minimal/"
echo "  $RESULTS_DIR/base/"
echo "  $RESULTS_DIR/desktop/"
echo ""
echo "To generate combined report:"
echo "  $BINARY report --results-dir $RESULTS_DIR --output-dir $RESULTS_DIR/combined"