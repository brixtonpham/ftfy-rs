# ftfy-rs

[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](https://github.com/brixtonpham/ftfy-rs/blob/main/LICENSE)
[![Python 3.9–3.14 (abi3)](https://img.shields.io/badge/python-3.9%E2%80%933.14%20(abi3)-blue.svg)](https://github.com/brixtonpham/ftfy-rs/blob/main/pyproject.toml)
[![Rust: zero unsafe](https://img.shields.io/badge/rust-forbid(unsafe__code)-orange.svg)](https://github.com/brixtonpham/ftfy-rs/blob/main/src/lib.rs)
[![Upstream Compatibility](https://img.shields.io/badge/upstream%20tests-336%2F336%20(100%25)-brightgreen.svg)](https://github.com/brixtonpham/ftfy-rs#upstream-compatibility)

**A zero-dependency Rust drop-in replacement for [`ftfy`](https://github.com/rspeer/python-ftfy) v6.3.1.**

`ftfy-rs` moves the full `ftfy` pipeline—mojibake detection (`badness`), single-byte charmap probing, `utf-8-variants` / CESU-8 decoding, HTML5 entity unescaping, control/ANSI stripping, ligature and fullwidth folding, UAX #15 Unicode normalization (`NFC`, `NFD`, `NFKC`, `NFKD`), and monospaced display width—into pure Rust (`#![forbid(unsafe_code)]`, zero non-PyO3 Cargo dependencies, zero Python runtime dependencies, `abi3-py39` wheels for Python 3.9–3.14):

- **31.8x faster** on clean ASCII corpora (common case in web crawls and RAG ingestion)
- **33.5x faster** on mixed RAG document batches via GIL-released `fix_text_batch()` (**14.6x faster** with a plain 1-line `fix_text()` loop)
- **11x–14x faster** on corrupted mojibake documents (50 KB–500 KB, single/double/triple encoding layers)
- **336 / 336 (100%) pass rate** on upstream `rspeer/python-ftfy` v6.3.1's full test suite (all 6 test modules, plus the 10 upstream strict `xfail` cases)

---

## Install and 1-Line Drop-In Swap

```bash
pip install ftfy-rs
# or
uv add ftfy-rs
```

Change one import line:

```python
import ftfy_rs as ftfy

assert ftfy.fix_text("âœ” No problems") == "✔ No problems"
assert ftfy.fix_text("&macr;\\_(ã\x83\x84)_/&macr;") == "¯\\_(ツ)_/¯"
assert ftfy.fix_text("ＬＯＵＤ　ＮＯＩＳＥＳ") == "LOUD NOISES"

# Explain which steps repaired the string
explained = ftfy.fix_and_explain("voilÃ le travail")
assert explained.text == "voilà le travail"
assert ftfy.apply_plan("voilÃ le travail", explained.explanation) == "voilà le travail"

# Bonus: high-throughput batch API (releases the GIL across Rust worker threads)
cleaned_docs = ftfy.fix_text_batch(documents)
```

---

## Benchmarks

Measured against upstream `ftfy` v6.3.1 on Apple Silicon (`Darwin arm64`, Python 3.14.10, `--release` fat-LTO build). Every workload asserts exact output equality (`rs_out == py_out`) before timing. Reproduce locally with `python benchmarks/bench.py`.

### Latency (median of 9 runs after warmup, lower is better)

| Workload | Input Size | `ftfy` (Python) | `ftfy-rs` (Rust) | Speedup |
|---|---:|---:|---:|---:|
| Clean ASCII corpus (fast path) | 100.0 KB | 4.50 ms | **0.14 ms** | **31.8x** |
| Batch 2,000 mixed RAG docs (`fix_text_batch`) | 257.1 KB | 48.83 ms | **1.46 ms** | **33.5x** |
| Batch 2,000 mixed RAG docs (loop `fix_text`) | 257.1 KB | 48.05 ms | **3.30 ms** | **14.6x** |
| Clean multilingual UTF-8 corpus | 99.8 KB | 16.64 ms | **1.18 ms** | **14.1x** |
| Mojibake web/RAG document (500 KB) | 499.8 KB | 276.96 ms | **19.68 ms** | **14.1x** |
| Mojibake web/RAG document (50 KB) | 49.6 KB | 27.68 ms | **2.11 ms** | **13.1x** |
| Heavily corrupted multi-layer mojibake | 50.0 KB | 11.77 ms | **1.06 ms** | **11.1x** |

```text
Clean ASCII corpus (100.0 KB)
ftfy        ████████████████████████████████████████████   4.50 ms
ftfy-rs     █                                              0.14 ms  (31.8x faster)

Batch 2,000 mixed RAG docs (257.1 KB)
ftfy        ████████████████████████████████████████████  48.83 ms
ftfy-rs     █                                              1.46 ms  (33.5x faster, fix_text_batch)

Mojibake web/RAG document (500 KB)
ftfy        ████████████████████████████████████████████ 276.96 ms
ftfy-rs     ███                                           19.68 ms  (14.1x faster)

Clean multilingual UTF-8 corpus (99.8 KB)
ftfy        ████████████████████████████████████████████  16.64 ms
ftfy-rs     ███                                            1.18 ms  (14.1x faster)
```

### Peak Python Heap Memory (`tracemalloc`, lower is better)

| Workload | `ftfy` Peak Py Heap | `ftfy-rs` Peak Py Heap | Reduction |
|---|---:|---:|---:|
| Clean ASCII corpus (100.0 KB) | 219.6 KiB | **100.1 KiB** | **2.2x smaller** |
| Clean multilingual UTF-8 corpus (99.8 KB) | 293.7 KiB | **186.8 KiB** | **1.6x smaller** |
| Mojibake web/RAG document (500 KB) | 1,700.9 KiB | **1,317.8 KiB** | **1.3x smaller** |
| Mojibake web/RAG document (50 KB) | 171.4 KiB | **130.8 KiB** | **1.3x smaller** |

Under `abi3-py39`, extracting a Python `str` copies UTF-8 bytes once when calling into Rust, while avoiding Python's per-line regex match objects, intermediate segment slices, and repeated pass allocations.

---

## Upstream Compatibility

Verified directly against [`rspeer/python-ftfy`](https://github.com/rspeer/python-ftfy) v6.3.1's complete test suite with `ftfy` and all submodules aliased to `ftfy_rs`:

| Verification Suite | Result |
|---|---:|
| Upstream `rspeer/python-ftfy` v6.3.1 (`test_bytes`, `test_characters`, `test_cli`, `test_encodings`, `test_entities`, `test_examples_in_json`) | **336 / 336 passed (100%)** (+ 10 upstream strict `xfail` — identical to `ftfy 6.3.1`) |
| Exhaustive Unicode normalization parity vs Python `unicodedata.normalize` (`NFC`, `NFD`, `NFKC`, `NFKD`) | **4,448,256 / 4,448,256** codepoints + 20,000 multi-char sequences matched |
| Local drop-in + differential fuzz test suite (`tests/`) | **53 / 53 passed** |

### Mirrored API Surface

- Top-level: `fix_text`, `fix_text_batch`, `fix_text_segment`, `fix_and_explain`, `fix_encoding`, `fix_encoding_and_explain`, `fix_file`, `guess_bytes`, `apply_plan`, `explain_unicode`, `ftfy`, `TextFixerConfig`, `ExplanationStep`, `ExplainedText`, `FIXERS`, `is_bad`, `display_ljust`
- Submodules: `ftfy_rs.badness`, `ftfy_rs.fixes`, `ftfy_rs.chardata`, `ftfy_rs.formatting`, `ftfy_rs.bad_codecs`, `ftfy_rs.cli`
- CLI: `ftfy-rs` and `python -m ftfy_rs`

---

## Architecture Notes

- **No regex crate in Rust:** `badness.rs` runs an 8-slot stack ring buffer implementing all 37 ordered branches of `BADNESS_RE` with zero heap allocations. `fixes.rs` implements HTML5 entity decoding, ANSI stripping, `restore_byte_a0`, `replace_lossy_sequences`, and `decode_inconsistent_utf8` as deterministic single-pass scanners.
- **No external normalization or `wcwidth` crate:** `src/tables.rs` stores compact static lookup tables generated deterministically by [`scripts/gen_tables.py`](https://github.com/brixtonpham/ftfy-rs/blob/main/scripts/gen_tables.py) from Python's `unicodedata`, `html.entities.html5`, and `ftfy` charmaps.
- **Safety:** `#![forbid(unsafe_code)]` across the entire crate.

---

## Development

```bash
# Build release extension into .venv
maturin develop --release

# Run Rust + Python test suites
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --lib --features extension-module -- -D warnings
cargo test
pytest

# Run benchmarks
python benchmarks/bench.py
```

## License

[Apache-2.0](https://github.com/brixtonpham/ftfy-rs/blob/main/LICENSE)
