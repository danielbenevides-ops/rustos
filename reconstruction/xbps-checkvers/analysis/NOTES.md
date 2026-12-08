# xbps-checkvers — pure-Rust faithful port

Source: `original/main.c` (void-linux/xbps b834536). Crate: `../rust_faithful/` (one binary).
Deps (all pure Rust): plist, tar, flate2 (rust backend), ruzstd, lzma-rs.

## Layout
- `src/main.rs` is a 1:1 port of main.c: getopt_long (GNU-style, permutes operands), rcv_load_file,
  rcv_sh_substitute, rcv_get_pkgver (byte-level pointer walk over a NUL-terminated buffer), rcv_process_file
  (+ the `.xbps-checkvers-0.58.plist` mtime cache), check_reverts, rcv_printf, rcv_check_version, rcv_process_dir,
  template_removed_cb.
- `src/xbps.rs` is the libxbps subset: log prefixes (`ERROR: `, `[DEBUG] `), xbps_init paths, xbps.d conf
  (repository/architecture/staging/bestmatching/include), repo_store, rpool (local and cached-remote
  `<arch>-repodata`, with index -> index-meta -> stage order and the stage merge), pkgdb-0.38.plist, and dewey cmpver
  (port of lib/external/dewey.c).

## Quirks kept on purpose (they match C)
- `-i` = ignore-conf-repos and `-I` = installed. This is the C mapping; the task brief had them swapped.
- strncmp prefix semantics for the pkgname/version/revision keys and for `reverts`. `have_vars` is never reset between files.
- rcv_printf backslash bug: `\x` prints `\xx`, and only a literal newline or tab after `\` is special.
- Undefined values expand to `NULL`. `${var%...}` and similar forms ignore the modifier. `$(cmd)` keeps only the first output line.
- XBPS_STAGING env logic is inverted, the same as initend.c.
- When a template drops `reverts`, the old `reverts` stays in the cache.

## Divergences and stubs
- Undefined behavior in C is made safe. A last line with no `\n` is parsed to the end of the buffer. When `=` is found on a later
  line (vlen wraps in C), the line is skipped. A `\` or `%` at the end of the format stops output.
- `$(...)` runs through `sh -c`, which needs sh on PATH (Git Bash on Windows).
- Not implemented: virtualpkg from conf, pkgpattern lookups, and remote fetching (remote repos only read the
  `metadir/<url_mangled>/<arch>-repodata` cache). repodata compression is detected by magic bytes (zstd/gz/xz/raw).
- `-V` string `XBPS: 0.60.5 ...`: the version number is a guess, because configure is not in the clone.
- mtime cache data is 16 bytes (sec, nsec as LE i64), which matches x86_64 `struct timespec`.
- Paths are shown with `/`, and the Windows `\\?\` prefix is removed.

## Fixture (`fixture/`)
`srcpkgs/{foo,bar,baz,qux}`, `repo/x86_64-repodata` (plain tar), `root/var/db/xbps/pkgdb-0.38.plist`,
`root/etc/xbps.d/00-repo.conf` (absolute path, specific to this machine).
Run from `fixture/` with `XBPS_ARCH=x86_64 xbps-checkvers -D . -r root -i -R repo`:
- default: `baz 3.0_1 2.5_1 baz <repo>` (reverts) and `foo 0.9_1 1.0_1 foo <repo>`
- `-s`: also prints `bar 2.3_2 2.3_2` and `qux ? 4.0_1 qux ?` (qux uses `$(echo 4.0)`)
- `-e`: `gone 1.0_1 ? gone <repo>` (`foo-dbg` is stripped, so it is not listed)
- `-I`: `foo 0.8_1 1.0_1 foo ?`. `-I -e`: `gone` (`_XBPS_ALTERNATIVES_` is skipped)
- `-m -f '%n:%r->%s [%t] %%' srcpkgs/qux nosuch`: `qux:?->4.0_1 [qux] %`
