#!/bin/bash
# Generate CI status badges for README

set -euo pipefail

cat <<'BADGES'
# CI Status Badges

## GitHub Actions
[![Cross-Build](https://github.com/rustos/rustos/actions/workflows/cross-build.yml/badge.svg)](https://github.com/rustos/rustos/actions/workflows/cross-build.yml)
[![Dependencies](https://github.com/rustos/rustos/actions/workflows/dependencies.yml/badge.svg)](https://github.com/rustos/rustos/actions/workflows/dependencies.yml)

## GitLab CI
[![GitLab CI](https://gitlab.com/rustos/rustos/badges/main/pipeline.svg)](https://gitlab.com/rustos/rustos/-/pipelines)

## Woodpecker
[![Woodpecker](https://ci.rustos.org/api/badges/rustos/rustos/status.svg)](https://ci.rustos.org/repos/rustos/rustos)

## Package Repository
[![Packages](https://img.shields.io/badge/packages-available-brightgreen.svg)](https://packages.rustos.org)

## Architectures
[![ARM64](https://img.shields.io/badge/ARM64-supported-blue.svg)](#)
[![RISC-V64](https://img.shields.io/badge/RISC--V64-supported-orange.svg)](#)

## License
[![License](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)
BADGES
