use crate::{Token, TokenType};
use std::error::Error as StdError;
use std::fmt;

/// Runtime equivalents of the `JSMN_STRICT` and `JSMN_PARENT_LINKS` C macros.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Options {
    pub strict: bool,
    pub parent_links: bool,
}

impl Options {
    pub const NON_STRICT: Self = Self {
        strict: false,
        parent_links: false,
    };
    pub const STRICT: Self = Self {
        strict: true,
        parent_links: false,
    };
    pub const PARENT_LINKS: Self = Self {
        strict: false,
        parent_links: true,
    };
    pub const STRICT_PARENT_LINKS: Self = Self {
        strict: true,
        parent_links: true,
    };
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ErrorKind {
    NoMem,
    Invalid,
    Part,
}

impl ErrorKind {
    /// Original negative `jsmnerr` value.
    pub const fn code(self) -> i32 {
        match self {
            Self::NoMem => -1,
            Self::Invalid => -2,
            Self::Part => -3,
        }
    }
}

/// Parse failure and the parser byte position at which it was reported.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Error {
    pub kind: ErrorKind,
    pub position: usize,
}

impl Error {
    pub const fn code(self) -> i32 {
        self.kind.code()
    }
}
impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "jsmn {:?} error at byte {} (C code {})",
            self.kind,
            self.position,
            self.code()
        )
    }
}
impl StdError for Error {}

/// Incremental jsmn parser state. Clone token buffers before growing them and
/// call `parse` again after `ErrorKind::NoMem`, just as with the C API.
#[derive(Clone, Debug)]
pub struct Parser {
    pos: usize,
    toknext: usize,
    toksuper: Option<usize>,
    options: Options,
}

impl Default for Parser {
    fn default() -> Self {
        Self::with_options(Options::default())
    }
}

impl Parser {
    pub fn new() -> Self {
        Self::default()
    }

    pub const fn with_options(options: Options) -> Self {
        Self {
            pos: 0,
            toknext: 0,
            toksuper: None,
            options,
        }
    }

    /// Reset incremental state while retaining the selected mode.
    pub fn reset(&mut self) {
        self.pos = 0;
        self.toknext = 0;
        self.toksuper = None;
    }

    pub const fn position(&self) -> usize {
        self.pos
    }
    pub const fn tokens_written(&self) -> usize {
        self.toknext
    }
    pub const fn superior(&self) -> Option<usize> {
        self.toksuper
    }
    pub const fn options(&self) -> Options {
        self.options
    }

    /// Parse into a caller-owned token pool, returning the same token count as
    /// `jsmn_parse` (including tokens written during earlier resumed calls).
    pub fn parse(&mut self, input: &[u8], tokens: &mut [Token]) -> Result<usize, Error> {
        self.parse_internal(input, Some(tokens))
    }

    /// Count tokens without storing them, reproducing `tokens == NULL` mode.
    /// Count-only mode intentionally performs fewer structural checks.
    pub fn count(&mut self, input: &[u8]) -> Result<usize, Error> {
        self.parse_internal(input, None)
    }

    fn error(&self, kind: ErrorKind) -> Error {
        Error {
            kind,
            position: self.pos,
        }
    }

    fn parse_internal(
        &mut self,
        input: &[u8],
        mut tokens: Option<&mut [Token]>,
    ) -> Result<usize, Error> {
        let mut count = self.toknext;
        while self.pos < input.len() && input[self.pos] != 0 {
            let byte = input[self.pos];
            match byte {
                b'{' | b'[' => {
                    count += 1;
                    if let Some(tokens) = tokens.as_deref_mut() {
                        let index = self
                            .alloc_token(tokens)
                            .ok_or_else(|| self.error(ErrorKind::NoMem))?;
                        if let Some(parent) = self.toksuper {
                            if self.options.strict && tokens[parent].kind == TokenType::Object {
                                return Err(self.error(ErrorKind::Invalid));
                            }
                            tokens[parent].size += 1;
                        }
                        tokens[index].kind = if byte == b'{' {
                            TokenType::Object
                        } else {
                            TokenType::Array
                        };
                        tokens[index].start = Some(self.pos);
                        if self.options.parent_links {
                            tokens[index].parent = self.toksuper;
                        }
                        self.toksuper = Some(self.toknext - 1);
                    }
                }
                b'}' | b']' => {
                    if let Some(tokens) = tokens.as_deref_mut() {
                        let expected = if byte == b'}' {
                            TokenType::Object
                        } else {
                            TokenType::Array
                        };
                        self.close_container(tokens, expected)?;
                    }
                }
                b'"' => {
                    self.parse_string(input, tokens.as_deref_mut())?;
                    count += 1;
                    if let (Some(parent), Some(tokens)) = (self.toksuper, tokens.as_deref_mut()) {
                        tokens[parent].size += 1;
                    }
                }
                b'\t' | b'\r' | b'\n' | b' ' => {}
                b':' => self.toksuper = self.toknext.checked_sub(1),
                b',' => {
                    let should_unwind = match (tokens.as_deref(), self.toksuper) {
                        (Some(tokens), Some(parent)) => {
                            !matches!(tokens[parent].kind, TokenType::Array | TokenType::Object)
                        }
                        _ => false,
                    };
                    if should_unwind {
                        let parent = self.toksuper.unwrap();
                        if self.options.parent_links {
                            self.toksuper = tokens.as_deref().unwrap()[parent].parent;
                        } else {
                            // Upstream leaves toksuper unchanged if this scan
                            // finds no open array/object (observable on malformed input).
                            let tokens = tokens.as_deref().unwrap();
                            for (index, token) in tokens[..self.toknext].iter().enumerate().rev() {
                                if matches!(token.kind, TokenType::Array | TokenType::Object)
                                    && token.start.is_some()
                                    && token.end.is_none()
                                {
                                    self.toksuper = Some(index);
                                    break;
                                }
                            }
                        }
                    }
                }
                b'-' | b'0'..=b'9' | b't' | b'f' | b'n' if self.options.strict => {
                    if let (Some(tokens), Some(parent)) = (tokens.as_deref(), self.toksuper) {
                        let parent = &tokens[parent];
                        if parent.kind == TokenType::Object
                            || (parent.kind == TokenType::String && parent.size != 0)
                        {
                            return Err(self.error(ErrorKind::Invalid));
                        }
                    }
                    self.parse_primitive(input, tokens.as_deref_mut())?;
                    count += 1;
                    if let (Some(parent), Some(tokens)) = (self.toksuper, tokens.as_deref_mut()) {
                        tokens[parent].size += 1;
                    }
                }
                _ if self.options.strict => return Err(self.error(ErrorKind::Invalid)),
                _ => {
                    self.parse_primitive(input, tokens.as_deref_mut())?;
                    count += 1;
                    if let (Some(parent), Some(tokens)) = (self.toksuper, tokens.as_deref_mut()) {
                        tokens[parent].size += 1;
                    }
                }
            }
            self.pos += 1;
        }

        if let Some(tokens) = tokens.as_deref() {
            if tokens[..self.toknext]
                .iter()
                .any(|token| token.start.is_some() && token.end.is_none())
            {
                return Err(self.error(ErrorKind::Part));
            }
        }
        Ok(count)
    }

    fn alloc_token(&mut self, tokens: &mut [Token]) -> Option<usize> {
        if self.toknext >= tokens.len() {
            return None;
        }
        let index = self.toknext;
        // jsmn_alloc_token deliberately leaves the old type tag untouched;
        // this is visible when strict container-key validation fails hereafter.
        tokens[index].start = None;
        tokens[index].end = None;
        tokens[index].size = 0;
        tokens[index].parent = None;
        self.toknext += 1;
        Some(index)
    }

    fn close_container(&mut self, tokens: &mut [Token], expected: TokenType) -> Result<(), Error> {
        if self.options.parent_links {
            if self.toknext < 1 {
                return Err(self.error(ErrorKind::Invalid));
            }
            let mut index = self.toknext - 1;
            loop {
                let token = &tokens[index];
                if token.start.is_some() && token.end.is_none() {
                    if token.kind != expected {
                        return Err(self.error(ErrorKind::Invalid));
                    }
                    tokens[index].end = Some(self.pos + 1);
                    self.toksuper = tokens[index].parent;
                    break;
                }
                let Some(parent) = tokens[index].parent else {
                    if token.kind != expected || self.toksuper.is_none() {
                        return Err(self.error(ErrorKind::Invalid));
                    }
                    break;
                };
                index = parent;
            }
        } else {
            let mut found = None;
            for index in (0..self.toknext).rev() {
                let token = &tokens[index];
                if token.start.is_some() && token.end.is_none() {
                    if token.kind != expected {
                        return Err(self.error(ErrorKind::Invalid));
                    }
                    self.toksuper = None;
                    tokens[index].end = Some(self.pos + 1);
                    found = Some(index);
                    break;
                }
            }
            let Some(found) = found else {
                return Err(self.error(ErrorKind::Invalid));
            };
            for index in (0..=found).rev() {
                let token = &tokens[index];
                if token.start.is_some() && token.end.is_none() {
                    self.toksuper = Some(index);
                    break;
                }
            }
        }
        Ok(())
    }

    fn parse_primitive(&mut self, input: &[u8], tokens: Option<&mut [Token]>) -> Result<(), Error> {
        let start = self.pos;
        let mut delimited = false;
        while self.pos < input.len() && input[self.pos] != 0 {
            let byte = input[self.pos];
            let delimiter = matches!(byte, b'\t' | b'\r' | b'\n' | b' ' | b',' | b']' | b'}')
                || (!self.options.strict && byte == b':');
            if delimiter {
                delimited = true;
                break;
            }
            if !(32..127).contains(&byte) {
                self.pos = start;
                return Err(self.error(ErrorKind::Invalid));
            }
            self.pos += 1;
        }
        if self.options.strict && !delimited {
            self.pos = start;
            return Err(self.error(ErrorKind::Part));
        }
        let Some(tokens) = tokens else {
            self.pos = self.pos.saturating_sub(1);
            return Ok(());
        };
        let end = self.pos;
        let Some(index) = self.alloc_token(tokens) else {
            self.pos = start;
            return Err(self.error(ErrorKind::NoMem));
        };
        tokens[index] = Token::filled(
            TokenType::Primitive,
            start,
            end,
            if self.options.parent_links {
                self.toksuper
            } else {
                None
            },
        );
        self.pos = self.pos.saturating_sub(1);
        Ok(())
    }

    fn parse_string(&mut self, input: &[u8], tokens: Option<&mut [Token]>) -> Result<(), Error> {
        let start = self.pos;
        self.pos += 1;
        while self.pos < input.len() && input[self.pos] != 0 {
            let byte = input[self.pos];
            if byte == b'"' {
                let Some(tokens) = tokens else {
                    return Ok(());
                };
                let end = self.pos;
                let Some(index) = self.alloc_token(tokens) else {
                    self.pos = start;
                    return Err(self.error(ErrorKind::NoMem));
                };
                tokens[index] = Token::filled(
                    TokenType::String,
                    start + 1,
                    end,
                    if self.options.parent_links {
                        self.toksuper
                    } else {
                        None
                    },
                );
                return Ok(());
            }
            if byte == b'\\' && self.pos + 1 < input.len() {
                self.pos += 1;
                match input[self.pos] {
                    b'"' | b'/' | b'\\' | b'b' | b'f' | b'r' | b'n' | b't' => {}
                    b'u' => {
                        self.pos += 1;
                        let mut digits = 0;
                        while digits < 4 && self.pos < input.len() && input[self.pos] != 0 {
                            if !input[self.pos].is_ascii_hexdigit() {
                                self.pos = start;
                                return Err(self.error(ErrorKind::Invalid));
                            }
                            self.pos += 1;
                            digits += 1;
                        }
                        self.pos = self.pos.saturating_sub(1);
                    }
                    _ => {
                        self.pos = start;
                        return Err(self.error(ErrorKind::Invalid));
                    }
                }
            }
            self.pos += 1;
        }
        self.pos = start;
        Err(self.error(ErrorKind::Part))
    }
}

/// Allocate exactly the token count reported by a count-only pass, then parse.
pub fn tokenize(input: &[u8]) -> Result<Vec<Token>, Error> {
    tokenize_with_options(input, Options::default())
}

pub fn tokenize_with_options(input: &[u8], options: Options) -> Result<Vec<Token>, Error> {
    let mut counter = Parser::with_options(options);
    let count = counter.count(input)?;
    let mut parser = Parser::with_options(options);
    let mut tokens = vec![Token::default(); count];
    parser.parse(input, &mut tokens)?;
    tokens.truncate(parser.tokens_written());
    Ok(tokens)
}
