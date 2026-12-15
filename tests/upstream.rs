#![forbid(unsafe_code)]
//! Behavioral port of upstream test/tests.c in every applicable mode.

use jsmn_rs::{
    Error, ErrorKind, Options, Parser, Token, TokenType, tokenize, tokenize_with_options,
};

fn run_with(input: &[u8], capacity: usize, options: Options) -> Result<Vec<Token>, Error> {
    let mut parser = Parser::with_options(options);
    let mut tokens = vec![Token::default(); capacity];
    parser.parse(input, &mut tokens)?;
    tokens.truncate(parser.tokens_written());
    Ok(tokens)
}

fn run(input: &str, capacity: usize) -> Result<Vec<Token>, Error> {
    run_with(input.as_bytes(), capacity, Options::NON_STRICT)
}

fn kind(tokens: &[Token], expected: &[TokenType]) {
    assert_eq!(
        tokens.iter().map(|token| token.kind).collect::<Vec<_>>(),
        expected
    );
}

fn texts(tokens: &[Token], input: &str, expected: &[&str]) {
    assert_eq!(
        tokens
            .iter()
            .map(|token| token.text_str(input.as_bytes()).unwrap())
            .collect::<Vec<_>>(),
        expected
    );
}

fn invalid(result: Result<Vec<Token>, Error>) {
    assert_eq!(result.unwrap_err().kind, ErrorKind::Invalid);
}

#[test]
fn test_empty() {
    let object = run("{}", 1).unwrap();
    assert_eq!(object[0].span().unwrap(), 0..2);
    assert_eq!(object[0].kind, TokenType::Object);
    let array = run("[]", 1).unwrap();
    assert_eq!(array[0].span().unwrap(), 0..2);
    let nested = run("[{},{}]", 3).unwrap();
    kind(
        &nested,
        &[TokenType::Array, TokenType::Object, TokenType::Object],
    );
    assert_eq!(nested[0].size, 2);
    assert_eq!(nested[0].span().unwrap(), 0..7);
    assert_eq!(nested[1].span().unwrap(), 1..3);
    assert_eq!(nested[2].span().unwrap(), 4..6);
}

#[test]
fn test_object() {
    let simple = run("{\"a\":0}", 3).unwrap();
    kind(
        &simple,
        &[TokenType::Object, TokenType::String, TokenType::Primitive],
    );
    texts(&simple, "{\"a\":0}", &["{\"a\":0}", "a", "0"]);
    assert_eq!(simple[0].size, 1);
    assert_eq!(simple[1].size, 1);

    let array = run("{\"a\":[]}", 3).unwrap();
    assert_eq!(array[2].span().unwrap(), 5..7);
    assert_eq!(run("{\"a\":{},\"b\":{}}", 5).unwrap()[0].size, 2);
    assert_eq!(
        run("{\n \"Day\": 26,\n \"Month\": 9,\n \"Year\": 12\n }", 7).unwrap()[0].size,
        3
    );
    assert_eq!(run("{\"a\": 0, \"b\": \"c\"}", 5).unwrap()[4].size, 0);

    for input in [
        "{\"a\"\n0}",
        "{\"a\", 0}",
        "{\"a\": {2}}",
        "{\"a\": {2: 3}}",
        "{\"a\": {\"a\": 2 3}}",
    ] {
        invalid(run_with(input.as_bytes(), 8, Options::STRICT));
    }
}

#[test]
fn test_array() {
    assert_eq!(run("[10]", 2).unwrap()[0].size, 1);
    invalid(run("{\"a\": 1]", 3));
}

#[test]
fn test_primitive() {
    for (input, text) in [
        ("{\"boolVar\" : true }", "true"),
        ("{\"boolVar\" : false }", "false"),
        ("{\"nullVar\" : null }", "null"),
        ("{\"intVar\" : 12}", "12"),
        ("{\"floatVar\" : 12.345}", "12.345"),
    ] {
        let tokens = run(input, 3).unwrap();
        assert_eq!(tokens[2].text_str(input.as_bytes()), Some(text));
    }
}

#[test]
fn test_string() {
    for (input, value) in [
        ("{\"strVar\" : \"hello world\"}", "hello world"),
        (
            "{\"strVar\" : \"escapes: \\/\\r\\n\\t\\b\\f\\\"\\\\\"}",
            "escapes: \\/\\r\\n\\t\\b\\f\\\"\\\\",
        ),
        ("{\"strVar\": \"\"}", ""),
        ("{\"a\":\"\\uAbcD\"}", "\\uAbcD"),
        ("{\"a\":\"str\\u0000\"}", "str\\u0000"),
        ("{\"a\":\"\\uFFFFstr\"}", "\\uFFFFstr"),
    ] {
        let tokens = run(input, 3).unwrap();
        assert_eq!(tokens[2].text_str(input.as_bytes()), Some(value));
    }
    let input = "{\"a\":[\"\\u0280\"]}";
    assert_eq!(
        run(input, 4).unwrap()[3].text_str(input.as_bytes()),
        Some("\\u0280")
    );
    invalid(run("{\"a\":\"str\\uFFGFstr\"}", 3));
    invalid(run("{\"a\":\"str\\u@FfF\"}", 3));
    invalid(run("{{\"a\":[\"\\u028\"]}", 4));
}

#[test]
fn test_partial_string() {
    let input = b"{\"x\": \"va\\\\ue\", \"y\": \"value y\"}";
    let mut parser = Parser::new();
    let mut tokens = vec![Token::default(); 5];
    for length in 1..=input.len() {
        let result = parser.parse(&input[..length], &mut tokens);
        if length == input.len() {
            assert_eq!(result.unwrap(), 5);
            assert_eq!(tokens[0].size, 2);
            assert_eq!(tokens[2].text(input), Some(&b"va\\\\ue"[..]));
            assert_eq!(tokens[4].text(input), Some(&b"value y"[..]));
        } else {
            assert_eq!(result.unwrap_err().kind, ErrorKind::Part, "prefix {length}");
        }
    }
}

#[test]
fn test_partial_array() {
    let input = b"[ 1, true, [123, \"hello\"]]";
    let mut parser = Parser::with_options(Options::STRICT);
    let mut tokens = vec![Token::default(); 10];
    for length in 1..=input.len() {
        let result = parser.parse(&input[..length], &mut tokens);
        if length == input.len() {
            assert_eq!(result.unwrap(), 6);
            assert_eq!(tokens[0].size, 3);
            assert_eq!(tokens[3].size, 2);
        } else {
            assert_eq!(result.unwrap_err().kind, ErrorKind::Part, "prefix {length}");
        }
    }
}

#[test]
fn test_array_nomem() {
    let input = b"  [ 1, true, [123, \"hello\"]]";
    for capacity in 0..6 {
        let mut parser = Parser::new();
        let mut small = vec![Token::default(); 10];
        let result = parser.parse(input, &mut small[..capacity]);
        assert_eq!(
            result.unwrap_err().kind,
            ErrorKind::NoMem,
            "capacity {capacity}"
        );
        let mut large = small.clone();
        assert_eq!(parser.parse(input, &mut large).unwrap(), 6);
        kind(
            &large[..4],
            &[
                TokenType::Array,
                TokenType::Primitive,
                TokenType::Primitive,
                TokenType::Array,
            ],
        );
        assert_eq!(large[0].size, 3);
        assert_eq!(large[3].size, 2);
    }
}

#[test]
fn test_unquoted_keys() {
    let input = "key1: \"value\"\nkey2 : 123";
    let tokens = run(input, 10).unwrap();
    texts(&tokens, input, &["key1", "value", "key2", "123"]);
    kind(
        &tokens,
        &[
            TokenType::Primitive,
            TokenType::String,
            TokenType::Primitive,
            TokenType::Primitive,
        ],
    );
}

#[test]
fn test_issue_22() {
    let input = "{ \"height\":10, \"layers\":[ { \"data\":[6,6], \"height\":10, \"name\":\"Calque de Tile 1\", \"opacity\":1, \"type\":\"tilelayer\", \"visible\":true, \"width\":10, \"x\":0, \"y\":0 }], \"orientation\":\"orthogonal\", \"properties\": { }, \"tileheight\":32, \"tilesets\":[ { \"firstgid\":1, \"image\":\"..\\/images\\/tiles.png\", \"imageheight\":64, \"imagewidth\":160, \"margin\":0, \"name\":\"Tiles\", \"properties\":{}, \"spacing\":0, \"tileheight\":32, \"tilewidth\":32 }], \"tilewidth\":32, \"version\":1, \"width\":10 }";
    assert!(run(input, 128).is_ok());
}

#[test]
fn test_issue_27() {
    let error = run(
        "{ \"name\" : \"Jack\", \"age\" : 27 } { \"name\" : \"Anna\", ",
        8,
    )
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Part);
}

#[test]
fn test_input_length() {
    let input = b"{\"a\": 0}garbage";
    let tokens = run_with(&input[..8], 10, Options::NON_STRICT).unwrap();
    assert_eq!(tokens.len(), 3);
    assert_eq!(tokens[0].text(input), Some(&b"{\"a\": 0}"[..]));
}

#[test]
fn test_count() {
    for (input, expected) in [
        ("{}", 1),
        ("[]", 1),
        ("[[]]", 2),
        ("[[], []]", 3),
        ("[[], [[]], [[], []]]", 7),
        ("[\"a\", [[], []]]", 5),
        ("[[], \"[], [[]]\", [[]]]", 5),
        ("[1, 2, 3]", 4),
        ("[1, 2, [3, \"a\"], null]", 7),
    ] {
        assert_eq!(
            Parser::new().count(input.as_bytes()).unwrap(),
            expected,
            "{input}"
        );
    }
    // Count-only mode has no tokens on which to perform these checks.
    assert_eq!(Parser::new().count(b"{").unwrap(), 1);
    assert_eq!(Parser::new().count(b"}").unwrap(), 0);
    assert_eq!(Parser::new().count(b"[1,2").unwrap(), 3);
}

#[test]
fn test_nonstrict() {
    let input = "a: 0garbage";
    texts(&run(input, 2).unwrap(), input, &["a", "0garbage"]);
    let input = "Day : 26\nMonth : Sep\n\nYear: 12";
    texts(
        &run(input, 6).unwrap(),
        input,
        &["Day", "26", "Month", "Sep", "Year", "12"],
    );
    let input = "\"key {1\": 1234";
    let tokens = run(input, 2).unwrap();
    assert_eq!(tokens[0].size, 1);
    texts(&tokens, input, &["key {1", "1234"]);
}

#[test]
fn test_unmatched_brackets() {
    invalid(run("\"key 1\": 1234}", 2));
    assert_eq!(
        run("{\"key 1\": 1234", 3).unwrap_err().kind,
        ErrorKind::Part
    );
    invalid(run("{\"key 1\": 1234}}", 3));
    invalid(run("\"key 1\"}: 1234", 3));
    assert_eq!(
        run("{\"key {1\": 1234}", 3).unwrap()[0].span().unwrap(),
        0..16
    );
    assert_eq!(
        run("{\"key 1\":{\"key 2\": 1234}", 5).unwrap_err().kind,
        ErrorKind::Part
    );
}

#[test]
fn test_object_key() {
    assert_eq!(run("{\"key\": 1}", 3).unwrap()[1].size, 1);
    for input in ["{true: 1}", "{1: 1}", "{{\"key\": 1}: 2}", "{[1,2]: 2}"] {
        invalid(run_with(input.as_bytes(), 8, Options::STRICT));
    }
}

#[test]
fn strict_failed_container_preserves_preexisting_type_tag() {
    let mut parser = Parser::with_options(Options::STRICT);
    let mut tokens = vec![
        Token {
            kind: TokenType::Primitive,
            start: Some(99),
            end: Some(100),
            size: 99,
            parent: Some(99),
        };
        4
    ];
    assert_eq!(
        parser
            .parse(b"{{\"key\":1}:2}", &mut tokens)
            .unwrap_err()
            .kind,
        ErrorKind::Invalid
    );
    assert_eq!(parser.tokens_written(), 2);
    assert_eq!(tokens[1].kind, TokenType::Primitive);
    assert_eq!(tokens[1].span(), None);
    assert_eq!(tokens[1].size, 0);
    assert_eq!(tokens[1].parent, None);
}

#[test]
fn parent_links_and_zero_copy_helpers() {
    let input = br#"{"a":[1,"x"],"b":{}}"#;
    let tokens = tokenize_with_options(input, Options::PARENT_LINKS).unwrap();
    assert_eq!(tokens[0].parent, None);
    assert_eq!(tokens[1].parent, Some(0));
    assert_eq!(tokens[2].parent, Some(1));
    assert_eq!(tokens[3].parent, Some(2));
    assert_eq!(tokens[4].parent, Some(2));
    assert_eq!(tokens[5].parent, Some(0));
    assert_eq!(tokens[6].parent, Some(5));
    assert_eq!(tokens[4].text(input), Some(&b"x"[..]));
    assert_eq!(
        tokenize(b"[true]").unwrap()[1].text_str(b"[true]"),
        Some("true")
    );
}

#[test]
fn nul_and_non_utf8_are_length_based_like_c() {
    let tokens = run_with(b"abc\0ignored", 4, Options::NON_STRICT).unwrap();
    assert_eq!(tokens[0].text(b"abc\0ignored"), Some(&b"abc"[..]));
    let tokens = run_with(b"\"\xff\"", 1, Options::NON_STRICT).unwrap();
    assert_eq!(tokens[0].text(b"\"\xff\""), Some(&b"\xff"[..]));
    assert_eq!(tokens[0].text_str(b"\"\xff\""), None);
}
