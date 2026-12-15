# jsmn-rs

A safe, dependency-free Rust port of [zserge/jsmn](https://github.com/zserge/jsmn), pinned to upstream **v1.1.0**. The upstream MIT license is retained in `LICENSE` and `upstream/LICENSE`.

## Rust API

```rust
use jsmn_rs::{Options, Parser, Token, TokenType, tokenize};

let input = br#"{"user":"johndoe","admin":false,"groups":["users","wheel"]}"#;
let tokens = tokenize(input)?;
assert_eq!(tokens[0].kind, TokenType::Object);
assert_eq!(tokens[1].text_str(input), Some("user"));
assert_eq!(tokens[2].text_str(input), Some("johndoe"));

// Caller-owned token pools and incremental state mirror the original C API.
let mut parser = Parser::with_options(Options::STRICT_PARENT_LINKS);
let mut storage = vec![Token::default(); 32];
let count = parser.parse(input, &mut storage)?;
assert_eq!(count, 9);
assert_eq!(storage[2].parent, Some(1));

# Ok::<(), jsmn_rs::Error>(())
```

Tokens contain half-open byte ranges into the original input. `Token::text` returns borrowed bytes without unescaping; `Token::text_str` additionally checks UTF-8. Arbitrary non-UTF-8 input remains supported, just as in C.

`Options` exposes all four upstream build modes at runtime: non-strict, strict, parent links, and strict parent links. `Parser::count` reproduces the distinct `tokens == NULL` counting mode. After `ErrorKind::NoMem`, clone/grow the existing token vector and resume with the same parser and full input prefix. After `ErrorKind::Part`, provide more of the same buffer.

jsmn is a tokenizer, not a DOM parser or full JSON validator. In particular, string escapes remain encoded and even strict mode retains upstream's permissive grammar.

## Build and test

```sh
cargo test -j 2                 # upstream, differential, and generated-input tests
cargo clippy -j 2 --all-targets -- -D warnings
make test                       # explicitly builds all four C oracles first
make benchmark                  # optimized C/Rust parse and count benchmarks
```

The tests invoke the system C compiler through `make`; the library itself has no build script, C linkage, unsafe code, or dependencies. Differential tests compare complete parser state and every allocated token field over hex-framed subprocess I/O.

## C interoperability

Every Rust target uses `#![forbid(unsafe_code)]`. Exporting the pointer-based C ABI would require unsafe pointer dereferences and slice construction, so this crate deliberately exposes only the safe Rust API. The original C implementation remains in `upstream/` for differential testing and benchmarks.

See [PORTING.md](PORTING.md) for architecture, upstream test mapping, compatibility notes, unsafe-free proof, and measured performance.

## How this port was made

An AI coding agent running an open-weight model wrote this port, and a separate AI review checked it: unsafe-free on
every target, differential tests against the unmodified C original (vendored in `upstream/`), clippy clean, and
benchmarks re-run. See `PORTING.md` for the behaviour differences. Issues and corrections are welcome.
