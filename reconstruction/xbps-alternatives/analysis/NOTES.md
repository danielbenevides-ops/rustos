# xbps-alternatives — Rust reconstruction notes

Source: `original/main.c` (void-linux/xbps b834536) + `lib/package_alternatives.c`.
Crate: `rust_faithful/` (pure Rust, only dep `plist`). libxbps subset in `src/xbps_impl.rs`, `include!`d by `src/xbps.rs`.

## Faithful
- getopt_long `C:dg:hils:Rr:Vv` + long opts (GNU permutation, prefix match, glibc error texts); usage text byte-for-byte.
- `-l [PKG]`, `-g`, `-s PKG`: `_XBPS_ALTERNATIVES_` handling, sorted-key iteration (proplib), head-of-array reorder,
  remove_symlinks/create_symlinks, `normpath`/`relpath` ported literally, target+link dir creation, state_cb output.
- Kept C quirks: `list_alternatives` returns `-ENOENT` so the "no alternatives groups found" message never prints for `-l`;
  symlink failure returns `-1` -> `ERROR: ... Unknown error -1`; `prevpkgname` persists across loop iterations.
- pkgdb: `pkgdb-0.38.plist` under `<rootdir>/var/db/xbps`, `pkgname` mapping, lock file (`File::lock`), flush only if changed
  (sorted keys, tmp+rename). `ERROR:`/`[DEBUG] ` prefixes as lib/log.c.

## Stubbed / host adaptations
- `-R` repository mode: rpool not implemented -> behaves like no repos (ENOTSUP) -> `ERROR: no alternatives groups found`.
- xbps.d config (`-C`) parsing, virtual pkgs, pkg pattern lookup, syslog: not implemented.
- XBPS_VERSION hard-coded `0.60.5` (no configure in input).
- Windows: rootdir `H:\...` treated as absolute, `\` -> `/`; symlink target stored with `\`; file/dir symlink chosen by target.

## Environment limit
`-s` on this host: `CreateSymbolicLinkW` denied (os error 1314, ERROR_PRIVILEGE_NOT_HELD; needs Developer Mode or admin).
Tool reports failure honestly (rc=1, pkgdb not flushed). Reset fixture: copy `analysis/pkgdb.orig.plist` to
`analysis/fixture/var/db/xbps/pkgdb-0.38.plist`.
