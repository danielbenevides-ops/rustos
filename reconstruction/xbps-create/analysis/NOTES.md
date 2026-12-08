# xbps-create — Rust faithful reconstruction (void-linux/xbps b834536)

Crate: `../rust_faithful` (pure Rust deps: sha2, ruzstd, lzma-rust2, flate2/miniz_oxide, bzip2/libbz2-rs-sys, lz4_flex).
Exe: `rust_faithful/target/release/xbps-create.exe`.

## Mapping
- `main.rs`: usage/die/diex, getopt_long (GNU permutation, long-prefix match, same shortopts incl. -G and --sourcepkg),
  process_array/process_dict_of_arrays/process_file, walk_dir (alphasort reversed, post-order dirs), ftw_cb
  (ignore list, metadata INSTALL/REMOVE, links target rules incl. realpath-after-chdir quirk, hardlink/instsize,
  conf_files, sha256), process_xentry (reverse order, mutable, file/target/sha256/size), process_archive
  (INSTALL/REMOVE first, props.plist, files.plist mode 0644 root:root mtime 0, then payload; dirs not archived),
  temp `.xbps-pkg-XXXXXXXXX` + rename to `<pkgver>.<arch>.xbps`.
- `proplib.rs`: byte-exact port of portableproplib externalize (tabs, sorted keys, `<true/>`, PRIu64, base64 data, &lt;&gt;&amp;).
- `tar.rs`: libarchive pax_restricted equivalent: ustar header template (mode "000644 \0", checksum "dddddd\0 "),
  prefix/name split, pax 'x' header only when needed, 2 zero blocks, no 10240 padding (regular-file fd).
- Hardlinks: tar linkresolver strategy (first carries data, rest typeflag '1') — unix only.

## Smoke test (analysis/fixture/destdir -> analysis/out/<fmt>/)
zstd/xz/gzip/bzip2/none listed + extracted OK with Windows bsdtar; plists verified, sha256 matches sha256sum.
lz4 produced (standard LZ4 frame) but not externally verified (no lz4 binary on host).

## Gaps / deviations
- zstd: ruzstd only implements `Fastest` (~level 1); C uses level 9. Valid stream, bigger output.
- lz4: lz4_flex fast compressor, not HC level 9. gzip header mtime 0 (libarchive writes current time).
- Windows host: no uid/gid/mode/inode -> root:root, 0755 dirs / 0644|0444 files / 0777 links, synthetic unique
  inode, nlink=1 (no hardlink detection; `file_index` unstable). FIFO/socket detection unix-only.
- Symlinks not exercised in fixture (no symlink privilege on host); logic ported.
- alphasort uses byte order (C locale), not strcoll of current locale.
- Tar built in memory then compressed (C streams). umask not read (assumes 0644 result on unix).
- Faithful quirk kept: unknown --compression leaves the mkstemp temp file behind (C does too).
- Git Bash mangles `/etc/...` args: use MSYS_NO_PATHCONV=1 when testing.
