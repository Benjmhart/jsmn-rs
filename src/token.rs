use std::ops::Range;

/// jsmn token type tags, with the same numeric values as `jsmntype_t`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(i32)]
pub enum TokenType {
    #[default]
    Undefined = 0,
    Object = 1,
    Array = 2,
    String = 3,
    Primitive = 4,
}

/// A zero-copy token span. `None` corresponds to C's `-1` sentinel.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Token {
    pub kind: TokenType,
    pub start: Option<usize>,
    pub end: Option<usize>,
    /// Number of direct children as counted by jsmn (object keys have one).
    pub size: usize,
    /// Superior token index when parent-link mode is enabled.
    pub parent: Option<usize>,
}

impl Token {
    pub(crate) fn filled(kind: TokenType, start: usize, end: usize, parent: Option<usize>) -> Self {
        Self {
            kind,
            start: Some(start),
            end: Some(end),
            size: 0,
            parent,
        }
    }

    /// The half-open byte range, or `None` for an unfinished/unallocated token.
    pub fn span(&self) -> Option<Range<usize>> {
        Some(self.start?..self.end?)
    }

    /// Extract this token's original bytes without unescaping or conversion.
    pub fn text<'a>(&self, input: &'a [u8]) -> Option<&'a [u8]> {
        input.get(self.span()?)
    }

    /// Extract UTF-8 text, returning `None` for an unfinished, out-of-bounds,
    /// or non-UTF-8 token. This does not decode JSON escape sequences.
    pub fn text_str<'a>(&self, input: &'a [u8]) -> Option<&'a str> {
        std::str::from_utf8(self.text(input)?).ok()
    }
}
