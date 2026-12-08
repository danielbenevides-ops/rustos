/** @type {import('lint-staged').Config} */
module.exports = {
  '*.{rs,rsx}': [
    'cargo fmt --all -- --check',
    'cargo clippy --workspace --all-targets -- -D warnings',
  ],
  '*.{c,h,cpp,hpp,cc,hh}': [
    'clang-format --dry-run --Werror',
    'clang-tidy',
  ],
  '*.go': [
    'gofmt -d',
    'go vet',
    'golangci-lint run',
  ],
  '*.py': [
    'ruff check --fix',
    'ruff format',
    'mypy',
  ],
  '*.{js,jsx,ts,tsx}': [
    'prettier --check',
    'eslint --fix',
  ],
  '*.{json,jsonc,yaml,yml,toml,md,markdown}': [
    'prettier --check',
  ],
  '*.zig': [
    'zig fmt --check',
  ],
  '*.sh': [
    'shellcheck',
    'shfmt -d',
  ],
  '*.{kdl,conf,config}': [
    'kdl-fmt --check',
  ],
};