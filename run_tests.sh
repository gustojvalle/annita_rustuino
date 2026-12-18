#!/bin/bash

# Test runner script for ESP WiFi Standard
# This script runs all available tests and shows results

set -e

echo "=========================================="
echo "ESP WiFi Standard - Test Suite"
echo "=========================================="
echo ""

# Color codes
GREEN='\033[0;32m'
RED='\033[0;31m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

# Track results
PASSED=0
FAILED=0
IGNORED=0

# Function to run a test
run_test() {
    local test_name=$1
    local test_cmd=$2

    echo -n "Running $test_name... "

    if output=$(eval "$test_cmd" 2>&1); then
        echo -e "${GREEN}✓ PASSED${NC}"
        ((PASSED++))
    else
        echo -e "${RED}✗ FAILED${NC}"
        echo "$output"
        ((FAILED++))
    fi
}

echo "=========================================="
echo "Integration Tests"
echo "=========================================="
echo ""

# Pump algorithm tests
echo -e "${YELLOW}Pump Algorithm Tests${NC}"
run_test "pump_algorithm_tests" "cargo test --test pump_algorithm_tests 2>&1 | grep -E 'test result|^test '"

echo ""
echo -e "${YELLOW}Espresso State Timing Tests${NC}"
run_test "espresso_state_tests" "cargo test --test espresso_state_tests 2>&1 | grep -E 'test result|^test '"

echo ""
echo -e "${YELLOW}Pressure Formula Tests${NC}"
run_test "pressure_formula_tests" "cargo test --test pressure_formula_tests 2>&1 | grep -E 'test result|^test '"

echo ""
echo "=========================================="
echo "Summary"
echo "=========================================="
echo ""
echo "Build check..."
cargo build --release > /dev/null 2>&1 && echo -e "${GREEN}✓ Builds successfully${NC}" || echo -e "${RED}✗ Build failed${NC}"

echo ""
echo "Compiler warnings check..."
WARNING_COUNT=$(cargo build --release 2>&1 | grep "^warning:" | wc -l)
echo "Warnings: $WARNING_COUNT"

echo ""
echo "=========================================="
echo "Test Results"
echo "=========================================="
echo "Passed:  ${GREEN}$PASSED${NC}"
echo "Failed:  ${RED}$FAILED${NC}"
echo "Ignored: $IGNORED"
echo ""

if [ $FAILED -eq 0 ]; then
    echo -e "${GREEN}All tests passed!${NC}"
    exit 0
else
    echo -e "${RED}Some tests failed!${NC}"
    exit 1
fi
