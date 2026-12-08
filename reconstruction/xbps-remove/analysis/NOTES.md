# xbps-remove — faithful Rust reconstruction (void-linux/xbps b834536)

Crate: `rust_faithful/` (pure Rust; deps: plist, sha2, hex, fs2; no FFI/openssl).
- `src/main.rs`      — main.c + exec_transaction/show_* (xbps-install/transaction.c, util.c, question.c), hand-rolled GNU getopt_long (permutation, abbrev long opts).
- `src/clean_cache.rs` — clean-cache.c (binpkg_parse, cleaner_cb, -O / -OO).
- `src/xbps_impl.rs` — libxbps subset: init/conf, pkgdb load/lock/flush, revdeps tree, fulldeptree,
  find_pkg_orphans (auto + -R modes), transaction remove/autoremove/store/prepare (revdeps, shlibs, stats),
  transaction_files removal path (sha256 check, -f force, symlink target check, basesymlinks, longest-path-first),
  xbps_remove_pkg (state cb messages, half-removed, metafile purge), humanize_number port, dewey cmpver.

Fixture: `analysis/make_fixture.sh` regenerates `analysis/fixture/` (pkgdb-0.38.plist, .<pkg>-files.plist, files, cache).
Pkgs: foo(manual)->libbar(auto)->libbaz(auto), orphan(auto), keep(manual).

Smoke (all verified): `--help`, `-V`, no-args usage rc=1, `-n foo`, `-n libbar` (revdeps break, rc=19 ENODEV),
`-n -F libbar`, `-n -R foo` (3 pkgs), `-n -o`, `-n -O`, unknown pkg rc=2, real `-R -y -v foo`, `-y -o`, `-O`, interactive "n" -> Aborting!.

Deviations / stubs:
- Safety guard: refuses to run without `-r` unless env XBPS_REMOVE_ALLOW_HOST_ROOT set (C defaults to "/").
- rpool (repositories) stubbed empty: `-O` only consults pkgdb.
- pre/post REMOVE scripts not executed; alternatives unregister not done; syslog no-op.
- check_remove_pkg_files treated as euid==0 (no uid on Windows).
- conf parsing subset: architecture, cachedir, syslog, ignorepkg, preserve, keepconf.
- cleaner runs sequentially (C: xbps_array_foreach_cb_multi threads).
- errno/exit codes use Linux values; XBPS_VERSION assumed "0.60.5".
- Revdeps check for update/install paths not reconstructed (unreachable from xbps-remove).
