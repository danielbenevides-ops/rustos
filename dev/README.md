# rustOS Developer Experience Tools

Comprehensive developer experience toolkit for rustOS development, integrated with XBPS package templates.

## Structure

```
dev/
├── vscode-extension/       # VS Code extension for rustOS
├── language-server/        # Language server configurations
├── debug-adapter/          # Debug adapter configurations
├── project-templates/      # Project templates (Cargo, Meson, CMake, Make, Go, Python, Zig)
├── git-hooks/              # Git hooks (pre-commit, commitlint, conventional commits)
├── ci-templates/           # CI templates (GitHub Actions, GitLab CI)
├── devcontainer/           # Dev container configuration
├── doc-generator/          # Documentation generators (mdBook, Sphinx)
├── api-docs/               # API documentation generators (rustdoc, Doxygen, Sphinx)
└── release-automation/     # Release automation (cargo-release, changelog, XBPS)
```

## Quick Start

### 1. VS Code Extension

```bash
cd vscode-extension
npm install
npm run compile
# Press F5 to launch extension development host
```

### 2. Language Servers

```bash
cd language-server
npm run install:all
npm run config:generate
# Copy config/settings.json to ~/.config/Code/User/settings.json
```

### 3. Debug Adapters

```bash
cd debug-adapter
npm run install:all
npm run config:generate
# Creates .vscode/launch.json and .vscode/tasks.json
```

### 4. Project Templates

```bash
# Rust binary
cp -r project-templates/rust-binary/* my-project/
cd my-project
# Edit Cargo.toml, xbps/template with your project details

# C Meson
cp -r project-templates/c-meson/* my-c-project/
cd my-c-project
# Edit meson.build, xbps/template

# Go binary
cp -r project-templates/go-binary/* my-go-project/
cd my-go-project
# Edit go.mod, main.go, xbps/template

# Python package
cp -r project-templates/python-package/* my-python-project/
cd my-python-project
# Edit pyproject.toml, src/{{name}}/cli.py, xbps/template

# Zig binary
cp -r project-templates/zig-binary/* my-zig-project/
cd my-zig-project
# Edit build.zig, src/main.zig, xbps/template
```

### 5. Git Hooks

```bash
cd git-hooks
npm install
npm run install
# Installs pre-commit, commit-msg, pre-push, prepare-commit-msg hooks
```

### 6. CI Templates

```bash
# GitHub Actions
cp ci-templates/github/ci.yml .github/workflows/
# Or for Go: cp ci-templates/github/ci-go.yml .github/workflows/
# Or for Python: cp ci-templates/github/ci-python.yml .github/workflows/

# GitLab CI
cp ci-templates/gitlab/.gitlab-ci.yml .gitlab-ci.yml
```

### 7. Dev Container

```bash
cp devcontainer/devcontainer.json .devcontainer/
cp devcontainer/setup.sh .devcontainer/
cp devcontainer/start.sh .devcontainer/
# Open in VS Code with "Dev Containers: Reopen in Container"
```

### 8. Documentation

```bash
# mdBook (Rust projects)
cd doc-generator
npm install
node generate-docs.js my-project "My project description" rust
# cd book && mdbook serve

# Sphinx (Python/C/C++ projects)
cd doc-generator
node generate-docs.js my-project "My project description" python
# cd docs && make html
```

### 9. API Documentation

```bash
cd api-docs
# Rust
node generate-api-docs.js my-project 1.0.0 "My project" rust

# C/C++
node generate-api-docs.js my-project 1.0.0 "My project" c

# Python
node generate-api-docs.js my-project 1.0.0 "My project" python
```

### 10. Release Automation

```bash
cd release-automation
npm install
node generate-release.js my-project
# Creates release.toml, .cliff.toml, publish-xbps.js, build-xbps.js, .github/workflows/release.yml

# Create a release
cargo release patch --execute
# Or use the GitHub Actions workflow
```

## Features

### VS Code Extension
- XBPS template language support with syntax highlighting
- Package creation, building, and deployment commands
- Runit service management
- Niri/Waybar configuration viewers
- Integrated debug configurations (CodeLLDB, GDB, Delve)
- Snippets for Rust, TOML, YAML, JSON

### Language Servers
- **rust-analyzer**: Full configuration with clippy, inlay hints, proc macros
- **clangd**: Optimized for C/C++ with clang-tidy, compile_commands.json
- **lua-language-server**: Configured for nvim/awesomewm configs
- Auto-generated VS Code settings

### Debug Adapters
- **CodeLLDB**: Rust, C/C++, Zig debugging
- **GDB**: Rust, C/C++, embedded debugging
- **Delve**: Go debugging (local, remote, test)
- **debugpy**: Python debugging
- **Node.js**: Built-in debugging
- Pre-configured launch.json with compounds

### Project Templates
All templates include:
- Modern build configuration
- XBPS package template
- GitHub Actions CI
- README with rustOS conventions
- Proper project structure

### Git Hooks
- **pre-commit**: Formatting, linting, testing per language
- **commit-msg**: Conventional commits validation
- **prepare-commit-msg**: Commit message template
- **pre-push**: Security audits, protected branch checks
- **commitlint**: Conventional commit linting
- **lint-staged**: Staged file linting

### CI Templates
- **GitHub Actions**: Matrix builds, XBPS packaging, releases
- **GitLab CI**: Multi-language, XBPS packaging, deployment
- Support for Rust, Go, Python, C/C++, Zig

### Dev Container
- Void Linux base image
- All language toolchains pre-installed
- VS Code extensions configured
- Persistent volumes for cargo, xbps-src
- Shell with starship, zoxide, direnv

### Documentation
- **mdBook**: Rust projects with custom theme
- **Sphinx**: Python/C/C++ with furo theme
- Auto-generated structure with all chapters

### API Documentation
- **rustdoc**: Custom HTML header/footer, search, copy buttons
- **Doxygen**: Modern HTML output with rustOS branding
- **Sphinx**: Auto-generated API reference

### Release Automation
- **cargo-release**: Version bumping, tagging, changelog
- **git-cliff**: Conventional commits changelog
- **XBPS**: Build and publish scripts
- **GitHub Actions**: Automated release workflow

## Requirements

- **Node.js** 18+ (for tooling scripts)
- **Rust** 1.75+ (for Rust projects)
- **Go** 1.22+ (for Go projects)
- **Python** 3.11+ (for Python projects)
- **Zig** 0.12+ (for Zig projects)
- **Void Linux tools** (xbps, xbps-src) for packaging
- **Docker** (for dev containers)

## Integration with XBPS

All templates include XBPS package templates that:
- Use appropriate build styles (cargo, meson, cmake, make, go, python, zig)
- Define correct dependencies
- Follow void-packages conventions
- Support cross-compilation (x86_64, aarch64)
- Integrate with CI for automated builds

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Run tests and linting
5. Submit a pull request

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.