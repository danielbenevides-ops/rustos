#!/bin/bash
# generate-changelog.sh - Generate changelog from git history
# Usage: ./generate-changelog.sh [version] [output-file]

set -euo pipefail

VERSION="${1:-$(date +%Y.%m)}"
OUTPUT_FILE="${2:-CHANGELOG.md}"
REPO_ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
PREVIOUS_VERSION="$(git tag --sort=-v:refname | grep -E '^[0-9]{4}\.[0-9]{2}' | head -n2 | tail -n1 || echo "")"

cd "$REPO_ROOT"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }

# Check if we're in a git repo
if ! git rev-parse --git-dir >/dev/null 2>&1; then
    log_error "Not in a git repository"
    exit 1
fi

log_info "Generating changelog for version $VERSION"
log_info "Previous version: ${PREVIOUS_VERSION:-'(first release)'}"

# Determine commit range
if [ -n "$PREVIOUS_VERSION" ]; then
    COMMIT_RANGE="${PREVIOUS_VERSION}..HEAD"
else
    COMMIT_RANGE="HEAD"
fi

# Get commits since last version
COMMITS=$(git log --pretty=format:'%h|%s|%an|%ad' --date=short "$COMMIT_RANGE" --reverse)

if [ -z "$COMMITS" ]; then
    log_warn "No new commits since last version"
    exit 0
fi

# Categorize commits
declare -A CATEGORIES
CATEGORIES=(
    ["feat"]="Features"
    ["fix"]="Bug Fixes"
    ["docs"]="Documentation"
    ["style"]="Code Style"
    ["refactor"]="Refactoring"
    ["perf"]="Performance"
    ["test"]="Tests"
    ["chore"]="Maintenance"
    ["build"]="Build System"
    ["ci"]="CI/CD"
    ["revert"]="Reverts"
)

# Parse commits
FEATURES=()
FIXES=()
DOCS=()
STYLE=()
REFACTOR=()
PERF=()
TESTS=()
CHORES=()
BUILD=()
CI=()
REVERTS=()
OTHER=()

while IFS='|' read -r hash subject author date; do
    # Extract type and scope from conventional commit
    if [[ "$subject" =~ ^([a-z]+)(\([^)]+\))?:[[:space:]](.+)$ ]]; then
        type="${BASH_REMATCH[1]}"
        scope="${BASH_REMATCH[2]}"
        description="${BASH_REMATCH[3]}"
        
        entry="- $description ([$hash]($REPO_URL/commit/$hash))"
        [ -n "$scope" ] && entry="- **${scope:1:-1}**: $description ([$hash]($REPO_URL/commit/$hash))"
        
        case "$type" in
            feat) FEATURES+=("$entry") ;;
            fix) FIXES+=("$entry") ;;
            docs) DOCS+=("$entry") ;;
            style) STYLE+=("$entry") ;;
            refactor) REFACTOR+=("$entry") ;;
            perf) PERF+=("$entry") ;;
            test) TESTS+=("$entry") ;;
            chore) CHORES+=("$entry") ;;
            build) BUILD+=("$entry") ;;
            ci) CI+=("$entry") ;;
            revert) REVERTS+=("$entry") ;;
            *) OTHER+=("$entry") ;;
        esac
    else
        # Non-conventional commit
        OTHER+=("- $subject ([$hash]($REPO_URL/commit/$hash))")
    fi
done <<< "$COMMITS"

# Get repo URL for links
REPO_URL=$(git config --get remote.origin.url | sed 's/\.git$//' | sed 's/git@github.com:/https:\/\/github.com\//' | sed 's/https:\/\/github.com\///' | sed 's/^.*github.com[:/]//')
REPO_URL="https://github.com/$REPO_URL"

# Generate changelog
{
    echo "# Changelog"
    echo ""
    echo "## [$VERSION] - $(date +%Y-%m-%d)"
    echo ""
    
    # Statistics
    TOTAL=$(echo "$COMMITS" | wc -l)
    AUTHORS=$(echo "$COMMITS" | cut -d'|' -f3 | sort -u | wc -l)
    echo "> **$TOTAL commits** by **$AUTHORS contributors** since ${PREVIOUS_VERSION:-initial release}"
    echo ""
    
    # Categories with entries
    print_category() {
        local name="$1"
        shift
        local entries=("$@")
        
        if [ ${#entries[@]} -gt 0 ]; then
            echo "### $name"
            echo ""
            printf '%s\n' "${entries[@]}"
            echo ""
        fi
    }
    
    print_category "Features" "${FEATURES[@]}"
    print_category "Bug Fixes" "${FIXES[@]}"
    print_category "Performance" "${PERF[@]}"
    print_category "Refactoring" "${REFACTOR[@]}"
    print_category "Documentation" "${DOCS[@]}"
    print_category "Tests" "${TESTS[@]}"
    print_category "Build System" "${BUILD[@]}"
    print_category "CI/CD" "${CI[@]}"
    print_category "Maintenance" "${CHORES[@]}"
    print_category "Code Style" "${STYLE[@]}"
    print_category "Reverts" "${REVERTS[@]}"
    print_category "Other Changes" "${OTHER[@]}"
    
    # Contributors
    echo "## Contributors"
    echo ""
    echo "$COMMITS" | cut -d'|' -f3 | sort | uniq -c | sort -rn | while read count name; do
        echo "- $name ($count commit(s))"
    done
    echo ""
    
    # Component breakdown
    echo "## Components Affected"
    echo ""
    echo "$COMMITS" | while IFS='|' read -r hash subject author date; do
        # Extract component from commit message or changed files
        if [[ "$subject" =~ ^[a-z]+\(([^)]+)\): ]]; then
            echo "${BASH_REMATCH[1]}"
        fi
    done | sort | uniq -c | sort -rn | while read count component; do
        echo "- $component ($count commit(s))"
    done
    
} > "$OUTPUT_FILE"

log_success "Changelog generated: $OUTPUT_FILE"

# Also generate a short version for release notes
SHORT_FILE="${OUTPUT_FILE%.md}-short.md"
{
    echo "# RUSTOS $VERSION Release Notes"
    echo ""
    echo "Released: $(date +%Y-%m-%d)"
    echo ""
    
    if [ ${#FEATURES[@]} -gt 0 ]; then
        echo "## New Features"
        printf '%s\n' "${FEATURES[@]}"
        echo ""
    fi
    
    if [ ${#FIXES[@]} -gt 0 ]; then
        echo "## Bug Fixes"
        printf '%s\n' "${FIXES[@]}"
        echo ""
    fi
    
    if [ ${#PERF[@]} -gt 0 ]; then
        echo "## Performance Improvements"
        printf '%s\n' "${PERF[@]}"
        echo ""
    fi
    
    echo "## Contributors"
    echo ""
    echo "$COMMITS" | cut -d'|' -f3 | sort | uniq -c | sort -rn | while read count name; do
        echo "- $name ($count)"
    done
    
} > "$SHORT_FILE"

log_success "Short release notes: $SHORT_FILE"

# Show preview
echo ""
echo "=== Preview ==="
head -50 "$OUTPUT_FILE"
echo "..."