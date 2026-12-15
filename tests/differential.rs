#![forbid(unsafe_code)]
//! Compare parser results and complete state against all four C build modes.

mod common;
use common::{MODES, compare};

fn cases() -> Vec<Vec<u8>> {
    let cases: &[&[u8]] = &[
        b"",
        b" ",
        b"{}",
        b"[]",
        b"[{},{}]",
        b"{\"a\":0}",
        b"{\"a\":[]}",
        b"{\"a\":{},\"b\":{}}",
        b"{\"a\": 0, \"b\": \"c\"}",
        b"[10]",
        b"{\"a\": 1]",
        b"{\"boolVar\":true}",
        b"{\"nullVar\":null}",
        b"{\"floatVar\":12.345}",
        b"true",
        b"true ",
        b"null",
        b"-12.5e+2",
        b"0garbage",
        b"a: 0garbage",
        b"Day : 26\nMonth : Sep\n\nYear: 12",
        b"key1: \"value\"\nkey2 : 123",
        b"\"\"",
        b"\"hello\"",
        b"\"escapes: \\/\\r\\n\\t\\b\\f\\\"\\\\\"",
        b"\"\\uAbcD\"",
        b"\"str\\u0000\"",
        b"\"\\uFFFFstr\"",
        b"\"\\u0280\"",
        b"\"\\uFFGF\"",
        b"\"\\u@FfF\"",
        b"\"\\u028\"",
        b"\"\\",
        b"\"unterminated",
        b"{\"a\":\"\\u0280\"]}",
        b"{{\"a\":[\"\\u028\"]}",
        b"{\"a\"\n0}",
        b"{\"a\", 0}",
        b"{\"a\": {2}}",
        b"{\"a\": {2: 3}}",
        b"{\"a\": {\"a\": 2 3}}",
        b"{true: 1}",
        b"{1: 1}",
        b"{{\"key\": 1}: 2}",
        b"{[1,2]: 2}",
        b"\"key 1\": 1234}",
        b"{\"key 1\": 1234",
        b"{\"key 1\": 1234}}",
        b"\"key 1\"}: 1234",
        b"{\"key {1\": 1234}",
        b"{\"key 1\":{\"key 2\": 1234}",
        b"[[], [[]], [[], []]]",
        b"[1, 2, [3, \"a\"], null]",
        b"[1,,3]",
        b"[10}",
        b"abc\0ignored",
        b"\"a\":1,",
        b"{}:}",
        b"\"\xff\"",
        b"\x01",
        b"\x7f",
        b"\xef\xbb\xbf{}",
        b"{\"a\": 0}garbage",
        b"{ \"name\" : \"Jack\", \"age\" : 27 } { \"name\" : \"Anna\", ",
    ];
    cases.iter().map(|case| case.to_vec()).collect()
}

#[test]
fn differential_all_modes_parse_and_count() {
    let inputs = cases();
    for options in MODES {
        compare(options, "parse", 128, &inputs);
        compare(options, "count", 0, &inputs);
    }
}

#[test]
fn differential_token_exhaustion_states() {
    let inputs = cases();
    for options in MODES {
        for capacity in [0, 1, 2, 3, 5, 10] {
            compare(options, "parse", capacity, &inputs);
        }
    }
}

#[test]
fn differential_incremental_prefixes() {
    let inputs: Vec<Vec<u8>> = cases()
        .into_iter()
        .filter(|input| input.len() <= 48)
        .collect();
    for options in MODES {
        compare(options, "incremental", 128, &inputs);
    }
}

#[test]
fn differential_large_nested_example() {
    let input = br#"{ "height":10, "layers":[ { "data":[6,6], "height":10, "name":"Calque de Tile 1", "opacity":1, "type":"tilelayer", "visible":true, "width":10, "x":0, "y":0 }], "orientation":"orthogonal", "properties": { }, "tileheight":32, "tilesets":[ { "firstgid":1, "image":"..\/images\/tiles.png", "imageheight":64, "imagewidth":160, "margin":0, "name":"Tiles", "properties":{}, "spacing":0, "tileheight":32, "tilewidth":32 }], "tilewidth":32, "version":1, "width":10 }"#;
    let inputs = vec![input.to_vec()];
    for options in MODES {
        compare(options, "parse", 128, &inputs);
        compare(options, "count", 0, &inputs);
    }
}
