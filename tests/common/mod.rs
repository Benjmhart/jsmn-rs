#![forbid(unsafe_code)]

use jsmn_rs::{Options, Parser, Token};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

pub const MODES: [Options; 4] = [
    Options::NON_STRICT,
    Options::STRICT,
    Options::PARENT_LINKS,
    Options::STRICT_PARENT_LINKS,
];

fn binary_name(options: Options) -> &'static str {
    match (options.strict, options.parent_links) {
        (false, false) => "c-oracle-default",
        (true, false) => "c-oracle-strict",
        (false, true) => "c-oracle-links",
        (true, true) => "c-oracle-strict-links",
    }
}

fn root() -> &'static PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let status = Command::new("make")
            .args(["-j", "2", "all"])
            .current_dir(&root)
            .status()
            .expect("build C oracles");
        assert!(status.success(), "failed to build C oracles");
        root
    })
}

pub fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".to_owned();
    }
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(DIGITS[(byte >> 4) as usize] as char);
        output.push(DIGITS[(byte & 15) as usize] as char);
    }
    output
}

pub fn run_c(
    options: Options,
    operation: &str,
    capacity: usize,
    inputs: &[Vec<u8>],
) -> Vec<String> {
    let executable = root().join("target").join(binary_name(options));
    let mut child = Command::new(executable)
        .arg(operation)
        .arg(capacity.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("start C oracle");
    {
        let mut stdin = child.stdin.take().unwrap();
        for input in inputs {
            writeln!(stdin, "{}", hex(input)).unwrap();
        }
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "oracle failed: {output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<String> = stdout.lines().map(str::to_owned).collect();
    assert_eq!(lines.len(), inputs.len());
    lines
}

fn token_text(token: &Token, options: Options) -> String {
    format!(
        ";{},{},{},{},{}",
        token.kind as i32,
        token.start.map_or(-1, |value| value as i64),
        token.end.map_or(-1, |value| value as i64),
        token.size,
        if options.parent_links {
            token.parent.map_or(-1, |value| value as i64)
        } else {
            -99
        },
    )
}

fn snapshot(result: i32, parser: &Parser, tokens: &[Token]) -> String {
    let mut output = format!(
        "R {} {} {} {}",
        result,
        parser.position(),
        parser.tokens_written(),
        parser.superior().map_or(-1, |value| value as i64)
    );
    for token in &tokens[..parser.tokens_written()] {
        output.push_str(&token_text(token, parser.options()));
    }
    output
}

pub fn run_rust(options: Options, operation: &str, capacity: usize, input: &[u8]) -> String {
    let mut parser = Parser::with_options(options);
    let mut tokens = vec![Token::default(); capacity];
    if operation == "count" {
        let result = match parser.count(input) {
            Ok(count) => count as i32,
            Err(error) => error.code(),
        };
        return snapshot(result, &parser, &tokens);
    }
    if operation == "incremental" {
        let mut result = 0;
        let mut codes = Vec::new();
        if input.is_empty() {
            result = match parser.parse(input, &mut tokens) {
                Ok(count) => count as i32,
                Err(error) => error.code(),
            };
            codes.push(result);
        }
        for length in 1..=input.len() {
            result = match parser.parse(&input[..length], &mut tokens) {
                Ok(count) => count as i32,
                Err(error) => error.code(),
            };
            codes.push(result);
        }
        let prefix = codes
            .iter()
            .map(i32::to_string)
            .collect::<Vec<_>>()
            .join(" ");
        return format!("I {prefix}|{}", snapshot(result, &parser, &tokens));
    }
    assert_eq!(operation, "parse");
    let result = match parser.parse(input, &mut tokens) {
        Ok(count) => count as i32,
        Err(error) => error.code(),
    };
    snapshot(result, &parser, &tokens)
}

pub fn compare(options: Options, operation: &str, capacity: usize, inputs: &[Vec<u8>]) {
    let expected = run_c(options, operation, capacity, inputs);
    let mut failures = Vec::new();
    for (input, expected) in inputs.iter().zip(expected) {
        let actual = run_rust(options, operation, capacity, input);
        if actual != expected {
            failures.push(format!("options={options:?} operation={operation} capacity={capacity} input={input:?}\nC={expected}\nRust={actual}"));
            if failures.len() == 3 {
                break;
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n---\n"));
}
