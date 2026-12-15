# Porting jsmn 1.1.0 to safe Rust

## Scope and provenance

The reference is zserge/jsmn tag **v1.1.0**, commit `fdcef3ebf886fa210d14956d3c068a653e76a24e`, downloaded from the tagged GitHub archive. See `UPSTREAM.md`. `upstream/` is the unmodified release archive and retains upstream's MIT license; the crate license is also MIT.

This ports the complete single-header jsmn tokenizer, including default, `JSMN_STRICT`, `JSMN_PARENT_LINKS`, and combined modes, token counting, incremental parsing, and resumable token-pool exhaustion. The example programs are represented by the Rust API documentation and tests; no separate C ABI is exported.

## Approach

The implementation follows the C state machine rather than substituting a conventional JSON parser. That is essential because jsmn intentionally accepts malformed JSON and because strict, count-only, and incremental behavior differ in observable ways.

| C mechanism | Safe Rust representation |
| --- | --- |
| `jsmntype_t` | `TokenType` with matching numeric tags |
| `jsmntok_t` | `Token` with `Option<usize>` start/end/parent and checked span extraction |
| `jsmn_parser` | `Parser` holding absolute position, next token, superior token, and runtime options |
| `jsmn_init` | `Parser::new`, `with_options`, and `reset` |
| `jsmn_parse(..., tokens, count)` | `Parser::parse(&mut [Token])` |
| `jsmn_parse(..., NULL, 0)` | `Parser::count()` |
| Count-then-allocate convenience | `tokenize` / `tokenize_with_options` |
| Negative `jsmnerr` codes | `ErrorKind` with matching `code()` values plus a useful byte position |
| `JSMN_STRICT`, `JSMN_PARENT_LINKS` | Runtime `Options`, allowing all four modes in one binary |
| Raw token pointer arithmetic | `Token::span`, `text`, and `text_str` using checked slices |

The low-level parser performs no allocation. Tokens remain zero-copy and strings remain escaped exactly as in the source. Input is `&[u8]`, so embedded NUL and non-UTF-8 bytes retain C behavior; there is no UTF-8 representation exception. Only the optional `text_str` accessor declines invalid UTF-8.

### Preserved edge behavior

- Half-open container, string, and primitive spans; direct-child `size` semantics and object-value parentage through the key token.
- Strict primitive-start/context checks and strict container-key checks, without adding full JSON validation.
- Non-strict unquoted keys/primitives and colon termination; strict primitives require a delimiter.
- Exact escape validation, including malformed/incomplete `\u` behavior, raw controls/non-ASCII in strings, and NUL termination even within an explicit-length buffer.
- Partial strings/primitives rewind to their opening byte; unclosed containers retain completed tokens and return `Part` after the final scan.
- Non-strict EOF primitives are committed during incremental prefixes, so later bytes may become another primitive just as in C.
- `NoMem` error ordering and parser/token state, including allocation-before-strict-container-key-rejection.
- The C allocator leaves the token type tag untouched. Rust does too, which is visible for a preinitialized pool after strict container-key failure; `strict_failed_container_preserves_preexisting_type_tag` covers this detail.
- Parent-link and backward-scan bracket recovery, including malformed-input differences between the two modes.
- Count-only mode skips structural checks that require tokens and does not diagnose unmatched brackets/containers.

## Test coverage

Run everything with `cargo test -j 2` or `make test`. There are **27 Rust tests**, all passing on the reference machine.

### Upstream suite mapping

`tests/upstream.rs` ports all 16 upstream test functions from `test/tests.c`: empty containers, objects, arrays, primitives, strings, partial strings/arrays, token exhaustion/resume, unquoted keys, issues 22/27, explicit input length, token counting, non-strict parsing, unmatched brackets, and object-key checks. Three additional tests cover parent links/zero-copy extraction, NUL/non-UTF-8 bytes, and the preinitialized token-type detail.

Upstream runs its suite under all four macro combinations. The Rust tests exercise the applicable strict/non-strict cases directly, and the differential suite runs the complete corpus under every runtime option.

### Full-state C differential tests

The `Makefile` builds four independent C oracles from the pinned header. `tests/common/mod.rs` communicates through hex-framed subprocess input, requiring no FFI.

`tests/differential.rs` compares not only return status but also parser position, next-token index, superior index, and every allocated token's type/start/end/size/parent. Coverage includes:

- Curated valid, malformed, non-ASCII, NUL, escape, bracket, and primitive inputs in all four modes.
- Count-only mode, whose state and validation rules differ from token-producing mode.
- Token capacities 0, 1, 2, 3, 5, 10, and 128 to check `NoMem` ordering/state.
- Every incremental prefix of the curated cases and the larger issue-22 document.
- Explicit malformed-comma (`"a":1,`) and parent-link bracket (`{}:}`) regressions.

A state-machine review found one bring-up bug: no-parent comma handling cleared the superior when no open container could be found, while C leaves it unchanged. This was fixed before the generated tests and is pinned by the case above. No remaining behavioral mismatch is known for defined C behavior on practical input sizes.

### Property and fuzz-style tests

`tests/property.rs` uses fixed xorshift seeds and compares all four C modes over:

- **750 arbitrary byte strings**, each in parse and count mode (6,000 comparisons).
- **350 generated nested values plus 350 mutations**, each in parse and count mode (5,600 comparisons).
- **120 incremental fuzz inputs**, including each prefix (480 whole-sequence comparisons).
- 100 checks that the allocating convenience wrapper returns exactly the direct parser's tokens/errors.

Generated strings include raw controls, non-UTF-8 bytes, Unicode, valid/invalid escapes, unusual primitives, and nested containers. Mutations insert, replace, delete, and truncate arbitrary bytes.

## Behavior differences and limits

There is no known semantic difference for defined jsmn behavior on inputs whose offsets fit the original C API's integer fields. In particular, arbitrary bytes, malformed JSON, all four modes, and incremental state are supported.

Rust uses `usize` for positions and sizes rather than C's 32-bit `unsigned int`/`int`; compatibility is intended for inputs representable by both APIs, not multi-gigabyte inputs that overflow C's fields. Rust additionally reports the error byte position and provides safe checked extraction; these are additive API improvements.

No raw C ABI is exported. A C-compatible token/parser ABI would require unsafe pointer dereferences and unchecked token-slice construction, violating the port's primary constraint. This is an interoperability omission, not a tokenizer behavior difference.

## Unsafe-free proof

The library and every Rust test/example target contain `#![forbid(unsafe_code)]`. There are no normal or development Rust dependencies and no build script. The following audit produces no unsafe blocks:

```sh
grep -RIn --include='*.rs' -E '\bunsafe[[:space:]]*\{' src tests examples
cargo tree --edges normal       # only jsmn-rs itself
cargo clippy -j 2 --all-targets -- -D warnings
```

`grep` was used instead of adding cargo-geiger and its toolchain/dependency overhead. The four C oracles and C benchmark are test-only reference programs and are not linked into the Rust library.

## Benchmarks

Command: `make benchmark ITERATIONS=2000 SAMPLES=9` (the defaults are the same). Both implementations use optimized builds: C `cc -O2 -std=c99`, Rust `--release` with thin LTO. Each parses the same 29,941-byte `benches/workload.json`, reuses a 16,384-token pool, and emits matching checksums. Count-only mode uses `NULL` tokens in C and `Parser::count` in Rust. Parser initialization is included; token-pool allocation is outside the timed loop in both implementations.

Reference environment: Linux x86_64 under gVisor, 2 available CPUs, GCC 16.2.1, rustc 1.100.1, 2026-12-15. Figures are **median wall time per full workload parse from nine samples of 2,000 iterations**, not a cross-platform performance guarantee.

| Operation | C | Rust | Relative result |
| --- | ---: | ---: | --- |
| Token-producing parse | 402.325 µs | 612.142 µs | Rust 1.52× slower |
| Count-only parse | 35.693 µs | 33.554 µs | Rust 1.06× faster |

The checked `Option`-based token representation and additional token-field writes cost performance relative to C's compact token structs. The allocation-free count path is slightly faster in this build. Re-run the target for host-specific numbers; raw output is written to ignored `benches/results.txt`.
