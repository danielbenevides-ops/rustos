% XBPS-DIGEST(1) RUSTOS Manual | XBPS-DIGEST(1)
% RUSTOS Project
% December 2026

# NAME

xbps-digest - compute and verify file digests

# SYNOPSIS

**xbps-digest** [options] _file_...

**xbps-digest** [options] **-c** _checksum_file_

**xbps-digest** [options] **-s** _string_

# DESCRIPTION

**xbps-digest** computes cryptographic digests (checksums) of files using various algorithms. It can also verify checksums against a checksum file.

# OPTIONS

## Algorithm

**-a**, **--algorithm**=_ALGO_
: Digest algorithm: sha256 (default), sha512, sha1, md5, blake2b, blake2s.

**--sha256**
: Use SHA-256 (default).

**--sha512**
: Use SHA-512.

**--blake2b**
: Use BLAKE2b.

**--blake2s**
: Use BLAKE2s.

## Verification

**-c**, **--check**=_FILE_
: Verify checksums from FILE (format: hash  filename).

**--strict**
: Fail on any mismatch (default: warn only).

**--quiet**
: Only show errors during verification.

**--status**
: Exit with status only, no output.

## Input

**-s**, **--string**=_STRING_
: Compute digest of string (not file).

**-b**, **--binary**
: Read files in binary mode (default).

**-t**, **--text**
: Read files in text mode (normalize line endings).

## Output

**-f**, **--format**=_FMT_
: Output format: default, json, csv.

**-z**, **--zero**
: Null-terminate output lines.

**--tag**
: Output in tag format (algorithm: hash).

## Utility

**-v**, **--verbose**
: Verbose output.

**-q**, **--quiet**
: Suppress non-error output.

# EXAMPLES

Compute SHA256:
```bash
xbps-digest file.txt
```

Compute SHA512:
```bash
xbps-digest -a sha512 file.txt
```

Compute multiple:
```bash
xbps-digest file1.txt file2.txt file3.txt
```

Verify checksums:
```bash
xbps-digest -c sha256sums.txt
```

Strict verification:
```bash
xbps-digest -c --strict sha256sums.txt
```

Hash string:
```bash
xbps-digest -s "hello world"
```

JSON output:
```bash
xbps-digest --json file.txt
```

Tag format:
```bash
xbps-digest --tag file.txt
# Output: SHA256: a591a6d40bf420404a011733cfb7b190d62c65bf0bcda32b57b277d9ad9f146e
```

# EXIT STATUS

0
: Success (all verified or computed)

1
: General error

2
: Invalid arguments

3
: File not found

4
: Verification failed

# SEE ALSO

sha256sum(1), sha512sum(1), md5sum(1), b2sum(1)

# AUTHORS

RUSTOS Project <https://rustos.org>
Based on Void Linux xbps by Enrique Matias Sanchez (c) 2009-2024