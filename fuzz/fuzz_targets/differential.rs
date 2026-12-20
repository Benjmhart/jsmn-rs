//! Differential fuzz target: feed arbitrary bytes to both the safe Rust port
//! and the pinned C reference (the same hex-framed subprocess oracles used by
//! `tests/`) and assert that the parse result and every allocated token field
//! agree across all four C build modes.

#![no_main]

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Mutex, OnceLock};

use jsmn_rs::{Options, Parser, Token};

const MODES: [Options; 4] = [
    Options::NON_STRICT,
    Options::STRICT,
    Options::PARENT_LINKS,
    Options::STRICT_PARENT_LINKS,
];

#[derive(Clone, Copy)]
struct Job {
    options: Options,
    operation: &'static str,
    capacity: usize,
}

const JOBS: [Job; 12] = {
    let mut jobs = [Job {
        options: Options::NON_STRICT,
        operation: "parse",
        capacity: 128,
    }; 12];
    let mut index = 0;
    while index < 4 {
        let options = MODES[index];
        jobs[index * 3] = Job {
            options,
            operation: "parse",
            capacity: 128,
        };
        jobs[index * 3 + 1] = Job {
            options,
            operation: "parse",
            capacity: 1,
        };
        jobs[index * 3 + 2] = Job {
            options,
            operation: "count",
            capacity: 0,
        };
        index += 1;
    }
    jobs
};

fn binary_name(options: Options) -> &'static str {
    match (options.strict, options.parent_links) {
        (false, false) => "c-oracle-default",
        (true, false) => "c-oracle-strict",
        (false, true) => "c-oracle-links",
        (true, true) => "c-oracle-strict-links",
    }
}

struct Oracle {
    stdin: ChildStdin,
    stdout: BufReader<std::process::ChildStdout>,
    _child: Child,
}

impl Oracle {
    fn start(job: &Job, root: &Path) -> Self {
        let binary = root.join("target").join(binary_name(job.options));
        let mut child = Command::new(binary)
            .arg(job.operation)
            .arg(job.capacity.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("start C oracle");
        let stdin = child.stdin.take().expect("oracle stdin");
        let stdout = BufReader::new(child.stdout.take().expect("oracle stdout"));
        Oracle {
            stdin,
            stdout,
            _child: child,
        }
    }

    fn query(&mut self, hex_line: &str) -> String {
        writeln!(self.stdin, "{hex_line}").expect("write to C oracle");
        self.stdin.flush().expect("flush C oracle");
        let mut line = String::new();
        let read = self.stdout.read_line(&mut line).expect("read from C oracle");
        assert_ne!(read, 0, "C oracle exited unexpectedly for {hex_line}");
        line.trim_end_matches(['\n', '\r']).to_owned()
    }
}

fn hex(bytes: &[u8]) -> String {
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

fn run_rust(job: &Job, input: &[u8]) -> String {
    let mut parser = Parser::with_options(job.options);
    let mut tokens = vec![Token::default(); job.capacity];
    let result = if job.operation == "count" {
        match parser.count(input) {
            Ok(count) => count as i32,
            Err(error) => error.code(),
        }
    } else {
        match parser.parse(input, &mut tokens) {
            Ok(count) => count as i32,
            Err(error) => error.code(),
        }
    };
    snapshot(result, &parser, &tokens)
}

struct Hub {
    oracles: Vec<Oracle>,
}

fn hub() -> &'static Mutex<Hub> {
    static HUB: OnceLock<Mutex<Hub>> = OnceLock::new();
    HUB.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("fuzz crate has a parent");
        let status = Command::new("make")
            .args(["-C"])
            .arg(root)
            .args(["-j", "2", "all"])
            .status()
            .expect("run make for the C oracles");
        assert!(status.success(), "failed to build the C oracles");
        let oracles = JOBS.iter().map(|job| Oracle::start(job, root)).collect();
        Mutex::new(Hub { oracles })
    })
}

fn check(job: &Job, oracle: &mut Oracle, input: &[u8]) {
    let expected = oracle.query(&hex(input));
    let actual = run_rust(job, input);
    assert_eq!(
        actual,
        expected,
        "options={:?} operation={} capacity={} input={}",
        job.options,
        job.operation,
        job.capacity,
        String::from_utf8_lossy(input)
    );
}

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let input = data;
    let mut hub = hub().lock().expect("oracle hub lock");
    for (job, oracle) in JOBS.iter().zip(hub.oracles.iter_mut()) {
        check(job, oracle, input);
    }
});
