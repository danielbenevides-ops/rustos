#!/usr/bin/env bash
# rustOS Release Automation Script
# Handles version bumping, changelog generation, tagging, and publishing

set -euo pipefail

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

# Configuration
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
CARGO_RELEASE_TOML="${REPO_ROOT}/cargo-release.toml"
CHANGELOG_GENERATOR="${SCRIPT_DIR}/generate-changelog.py"

# Default values
DRY_RUN=false
SKIP_TESTS=false
SKIP_PUBLISH=false
PRE_RELEASE=""
SIGN_TAGS=true
PUSH_TAGS=true

usage() {
    cat << EOF
Usage: $0 [OPTIONS] <version-type>

Version types:
  patch       - Increment patch version (0.1.0 -> 0.1.1)
  minor       - Increment minor version (0.1.0 -> 0.2.0)
  major       - Increment major version (0.1.0 -> 1.0.0)
  <version>   - Set specific version (e.g., 1.2.3)
  pre         - Pre-release (alpha, beta, rc)

Options:
  -n, --dry-run         Show what would be done without executing
  --skip-tests          Skip running tests before release
  --skip-publish        Skip cargo publish step
  --pre-release <type>  Pre-release type (alpha, beta, rc)
  --no-sign             Don't sign tags/commits
  --no-push             Don't push tags to remote
  -h, --help            Show this help

Examples:
  $0 patch                    # Patch release
  $0 minor                    # Minor release
  $0 1.2.3                    # Specific version
  $0 --pre-release beta       # Beta release
  $0 --dry-run patch          # Preview patch release
EOF
}

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
log_warning() { echo -e "${YELLOW}[WARNING]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

# Parse arguments
VERSION_TYPE=""
while [[ $# -gt 0 ]]; do
    case $1 in
        -n|--dry-run)
            DRY_RUN=true
            shift
            ;;
        --skip-tests)
            SKIP_TESTS=true
            shift
            ;;
        --skip-publish)
            SKIP_PUBLISH=true
            shift
            ;;
        --pre-release)
            PRE_RELEASE="$2"
            shift 2
            ;;
        --no-sign)
            SIGN_TAGS=false
            shift
            ;;
        --no-push)
            PUSH_TAGS=false
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            if [[ -z "$VERSION_TYPE" ]]; then
                VERSION_TYPE="$1"
            else
                log_error "Unknown argument: $1"
                usage
                exit 1
            fi
            shift
            ;;
    esac
done

if [[ -z "$VERSION_TYPE" ]]; then
    log_error "Version type required"
    usage
    exit 1
fi

# Check if we're in a git repo
if ! git rev-parse --git-dir > /dev/null 2>&1; then
    log_error "Not in a git repository"
    exit 1
fi

# Check for uncommitted changes
if [[ -n "$(git status --porcelain)" ]]; then
    log_warning "Uncommitted changes detected"
    if [[ "$DRY_RUN" == "false" ]]; then
        read -p "Continue anyway? (y/N) " -n 1 -r
        echo
        if [[ ! $REPLY =~ ^[Yy]$ ]]; then
            exit 1
        fi
    fi
fi

# Get current version from Cargo.toml
get_current_version() {
    grep '^version = ' "${REPO_ROOT}/Cargo.toml" | head -1 | sed 's/version = "\(.*\)"/\1/'
}

CURRENT_VERSION=$(get_current_version)
log_info "Current version: $CURRENT_VERSION"

# Calculate new version
calculate_version() {
    local current="$1"
    local type="$2"
    local pre="$3"

    IFS='.' read -r major minor patch <<< "$current"

    case "$type" in
        patch)
            patch=$((patch + 1))
            ;;
        minor)
            minor=$((minor + 1))
            patch=0
            ;;
        major)
            major=$((major + 1))
            minor=0
            patch=0
            ;;
        *)
            # Assume specific version
            echo "$type"
            return
            ;;
    esac

    local new_version="${major}.${minor}.${patch}"
    if [[ -n "$pre" ]]; then
        new_version="${new_version}-${pre}.$(date +%Y%m%d)"
    fi
    echo "$new_version"
}

NEW_VERSION=$(calculate_version "$CURRENT_VERSION" "$VERSION_TYPE" "$PRE_RELEASE")
log_info "New version: $NEW_VERSION"

if [[ "$DRY_RUN" == "true" ]]; then
    log_warning "DRY RUN - No changes will be made"
    echo
    echo "Would perform:"
    echo "  1. Update version to $NEW_VERSION"
    echo "  2. Run tests (unless --skip-tests)"
    echo "  3. Generate changelog"
    echo "  4. Commit changes"
    echo "  5. Create tag v$NEW_VERSION"
    echo "  6. Push tags (unless --no-push)"
    echo "  7. Publish to crates.io (unless --skip-publish)"
    exit 0
fi

# Run pre-release checks
if [[ "$SKIP_TESTS" == "false" ]]; then
    log_info "Running tests..."
    cargo test --all-targets --all-features

    log_info "Running clippy..."
    cargo clippy --all-targets --all-features -- -D warnings

    log_info "Checking formatting..."
    cargo fmt --all -- --check

    log_info "Running security audit..."
    cargo audit || log_warning "Security audit failed or not installed"
fi

# Update Cargo.toml version
log_info "Updating version to $NEW_VERSION..."
sed -i "s/^version = \"$CURRENT_VERSION\"/version = \"$NEW_VERSION\"/" "${REPO_ROOT}/Cargo.toml"

# Update workspace Cargo.toml if exists
if [[ -f "${REPO_ROOT}/Cargo.toml" ]] && grep -q '^workspace' "${REPO_ROOT}/Cargo.toml"; then
    # Already updated above
    :
fi

# Generate changelog
log_info "Generating changelog..."
if [[ -f "$CHANGELOG_GENERATOR" ]]; then
    python3 "$CHANGELOG_GENERATOR" --repo "$REPO_ROOT" --output "${REPO_ROOT}/CHANGELOG.md"
else
    log_warning "Changelog generator not found, skipping"
fi

# Show changes
log_info "Changes to be committed:"
git diff "${REPO_ROOT}/Cargo.toml" || true
if [[ -f "${REPO_ROOT}/CHANGELOG.md" ]]; then
    git diff "${REPO_ROOT}/CHANGELOG.md" | head -50 || true
fi

# Commit changes
log_info "Committing changes..."
git add "${REPO_ROOT}/Cargo.toml"
if [[ -f "${REPO_ROOT}/CHANGELOG.md" ]]; then
    git add "${REPO_ROOT}/CHANGELOG.md"
fi

COMMIT_MSG="chore(release): release v$NEW_VERSION"
if [[ "$SIGN_TAGS" == "true" ]]; then
    git commit -S -m "$COMMIT_MSG"
else
    git commit -m "$COMMIT_MSG"
fi

# Create tag
TAG_NAME="v$NEW_VERSION"
TAG_MESSAGE="Release $NEW_VERSION"

log_info "Creating tag $TAG_NAME..."
if [[ "$SIGN_TAGS" == "true" ]]; then
    git tag -s "$TAG_NAME" -m "$TAG_MESSAGE"
else
    git tag -a "$TAG_NAME" -m "$TAG_MESSAGE"
fi

# Push tags
if [[ "$PUSH_TAGS" == "true" ]]; then
    log_info "Pushing tags to origin..."
    git push origin "$TAG_NAME"
    git push origin HEAD
fi

# Publish to crates.io
if [[ "$SKIP_PUBLISH" == "false" ]]; then
    log_info "Publishing to crates.io..."
    cargo publish --all-features
else
    log_warning "Skipping cargo publish (--skip-publish)"
fi

log_success "Release $NEW_VERSION completed successfully!"
echo
echo "Summary:"
echo "  Version: $CURRENT_VERSION -> $NEW_VERSION"
echo "  Tag: $TAG_NAME"
echo "  Changelog: Updated"
echo "  Published: $([[ "$SKIP_PUBLISH" == "false" ]] && echo "Yes" || echo "No (skipped)")"
echo
echo "Next steps:"
echo "  1. Create GitHub release from tag $TAG_NAME"
echo "  2. Update documentation if needed"
echo "  3. Announce release"