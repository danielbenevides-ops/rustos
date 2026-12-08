#!/bin/bash
# Run CI pipeline locally using act or docker

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(dirname "$(dirname "${SCRIPT_DIR}")")"

usage() {
    cat <<EOU
Usage: $0 [options] <pipeline>

Pipelines:
  github       Run GitHub Actions workflow locally (requires act)
  gitlab       Run GitLab CI pipeline locally (requires gitlab-runner)
  woodpecker   Run Woodpecker pipeline locally (requires woodpecker-cli)
  all          Run all steps sequentially (no CI tool required)

Options:
  --target     Target architecture (default: all)
  --step       Specific step to run (default: all)
  --help       Show this help
EOU
    exit 1
}

PIPELINE=""
TARGET="all"
STEP="all"

while [[ $# -gt 0 ]]; do
    case $1 in
        --target)
            TARGET="$2"
            shift 2
            ;;
        --step)
            STEP="$2"
            shift 2
            ;;
        --help)
            usage
            ;;
        *)
            PIPELINE="$1"
            shift
            ;;
    esac
done

if [[ -z "${PIPELINE}" ]]; then
    usage
fi

case "${PIPELINE}" in
    github)
        if ! command -v act &>/dev/null; then
            echo "act not installed. Install from https://github.com/nektos/act"
            exit 1
        fi
        act -W "${SCRIPT_DIR}/github/workflows/cross-build.yml" --container-architecture linux/amd64
        ;;
    gitlab)
        if ! command -v gitlab-runner &>/dev/null; then
            echo "gitlab-runner not installed"
            exit 1
        fi
        gitlab-runner exec docker --docker-volumes "/opt/cross:/opt/cross:/opt/chroot:/opt/chroot" build-musl-aarch64
        ;;
    woodpecker)
        if ! command -v woodpecker-cli &>/dev/null; then
            echo "woodpecker-cli not installed"
            exit 1
        fi
        woodpecker-cli pipeline exec --repo . --pipeline cross-build
        ;;
    all)
        # Run all bootstrap steps sequentially
        cd "${ROOT_DIR}/scripts/bootstrap"
        ./bootstrap.sh
        ;;
    *)
        echo "Unknown pipeline: ${PIPELINE}"
        usage
        ;;
esac
