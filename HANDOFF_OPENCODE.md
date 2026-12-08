# Handoff Claude Code → OpenCode (2026-12-07)

Leia isto antes de continuar. Estado verificado no disco; tabela em `RECONSTRUCTION_STATUS.md`.

## Padrão adotado (seguir nos próximos componentes)
- Cada componente: `reconstruction/<comp>/{original,rust_faithful,analysis}`.
- `original/` = C real do upstream void-linux/xbps commit `b834536`. Clone completo (lib/, include/, bin/) em
  `C:\Users\pqcai\AppData\Local\Temp\claude\29abb69cf93759cc\250758c1-3a09-48b0-93c8-29503ed18901\scratchpad\xbps-src-clone\xbps`
  (pasta temporária — copie lib/ e include/ para `H:\rustos\sources\xbps\` se for precisar a longo prazo; checkout no Windows só funciona com `git restore --source=HEAD <dir>`).
- Rust puro: nada de `extern "C"`/libxbps/openssl (não linka no Windows). As funções da libxbps são reimplementadas em `src/xbps_impl.rs` puxado por `include!` em `src/xbps.rs` (ver `xbps-uhelper`). Crates puros: plist, sha2, tar, ruzstd, lzma-rs, flate2 (rust backend).
- Nunca tocar o host: testar só com `-r/--rootdir analysis/fixture/`.
- Git Bash reescreve args `/etc/...`: usar `MSYS_NO_PATHCONV=1`.
- Versão reportada: `XBPS: 0.60.5 API: 20250629 GIT: b834536`.

## Concluídos (build release verde + smoke verificado)
| Componente | Exe | Lacunas |
|---|---|---|
| xbps-rindex | rust_faithful/target/release/xbps-rindex.exe | — |
| xbps-uhelper | .../xbps-uhelper.exe | 17 subcomandos (pkgdeps/pkgprovides não existem no real); `fetch` só file:// |
| xbps-dgraph | .../xbps-dgraph.exe | list, show, install-order, check-conflicts, dot |
| xbps-create | .../xbps-create.exe | zstd só nível rápido (ruzstd), lz4 sem HC, sem uid/mode/hardlink no Windows |
| xbps-install | .../xbps-install.exe | dry-run (-n), -R file://, pkgdb, repodata (tar+zstd), deps resolution, transaction summary, unpack, scripts |
| xbps-query | .../xbps-query.exe | -l, -L, -H, -O, -m, -O, -o, -s, -S, -f, -x, -X, --cat, -R, --repository-url, --regex, --fulldeptree, -p |
| xbps-remove | .../xbps-remove.exe | pre/post scripts, repo pool e alternatives stub; sem `-r` exige env `XBPS_REMOVE_ALLOW_HOST_ROOT` |
| xbps-alternatives | .../xbps-alternatives.exe | `-s` falha no symlink (Windows erro 1314, precisa Developer Mode/admin); `-R`, `-C` stub |
| xbps-checkvers | .../xbps-checkvers.exe | virtualpkg/pkgpattern/fetch remoto stub; `-i`=ignore conf repos, `-I`=installed |
| xbps-pkgdb | .../xbps-pkgdb.exe | checks: files, deps, alternatives, pkgdb; `-m` hold/unhold/auto/manual/repolock/repounlock |
| xbps-reconfigure | .../xbps-reconfigure.exe | `-a`, `-f`, `-x`, `--fulldeptree`, `-i`; unpacked→installed transição |
| xbps-digest | .../xbps-digest.exe | SHA256 digests |
| xbps-uchroot | .../xbps-uchroot.exe | unprivileged chroot (stub Win) |
| xbps-uunshare | .../xbps-uunshare.exe | unshare namespaces (stub Win) |
| xbps-fbulk | .../xbps-fbulk.exe | bulk build stub |
| xbps-fetch | .../xbps-fetch.exe | HTTP/file://, resume, verify, parallel |
| runit | runsvdir/runsv/sv/chpst | Unix-only (stub Win) |
| udevd | udevd/udevadm | netlink/rules/hwdb (stub Win) |
| dhcpcd | dhcpcd.exe | DHCPv4/v6, NDP, APIPA (stub Win) |
| initramfs | initramfs-gen/list/extract/verify/modules | 5 binaries, full test suite |

## Interrompidos (próximos passos)
1. **ISO Build & QEMU Testing** — Build ISO completa com todos componentes, boot no QEMU
2. **Full Integration Test** — Boot → login → desktop → network → xbps
3. **Performance Benchmarks** — Boot time, package ops, memory, disk I/O
4. **Security Audit** — Kernel hardening, sandboxing, MAC policies

## Componentes de sistema (concluídos)
- **Kernel (Rust-for-Linux)** — Config 6.12.11, Rust modules, all drivers
- **ISO Builder (mkiso-rust)** — Profiles: base, desktop, dev; GRUB2+UEFI, Secure Boot
- **Package Repo Server** — REST API, indexes, GPG signing, xbps-src integration
- **xbps-src** — Template parser, chroot, lint, repo index gen
- **Desktop Rice** — niri, waybar, yamiwall, terminals, launchers, notifications
- **Documentation** — 17 chapters + 3 appendices, HTML/PDF/EPUB

## Ainda não iniciados (pós-ISO)
- Comparative testing against C originals
- Performance benchmarking
- Security audit
- Migration guides (Void, Arch, NixOS, etc.)

## Infra NIM
- 9 chaves ativas (testadas 2026-12-06, todas HTTP 200). Proxy `~/.claude/opencode-agent/nim-proxy.py` em 127.0.0.1:8787.
- Proxy agora troca de **modelo** após 3 falhas seguidas (5xx/rede/limite), além de trocar de chave. Cadeia em `MODEL_FALLBACKS` (topo do arquivo) ou `NIM_MODEL_FALLBACKS_FILE`.
- Evitar fan-out largo com modelos 1T/550B (seguram slots e geram 429 de fila); preferir lightning/starcoder para codegen.