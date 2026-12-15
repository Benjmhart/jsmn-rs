//! A safe, dependency-free Rust port of jsmn 1.1.0.
//!
//! Tokens borrow nothing themselves and refer to byte ranges in the original
//! input. The parser accepts arbitrary bytes, just like the C original; use
//! [`Token::text`] or [`Token::text_str`] for checked extraction.

#![forbid(unsafe_code)]

mod parser;
mod token;

pub use parser::{Error, ErrorKind, Options, Parser, tokenize, tokenize_with_options};
pub use token::{Token, TokenType};

/// The upstream release implemented by this crate.
pub const JSMN_VERSION: &str = "1.1.0";
