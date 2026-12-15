#![forbid(unsafe_code)]
use jsmn_rs::{Parser, Token};
use std::hint::black_box;
use std::time::Instant;

const TOKEN_CAPACITY: usize = 16384;

fn token_checksum(tokens: &[Token]) -> u64 {
    tokens
        .iter()
        .map(|token| {
            token.kind as u64
                + token.start.unwrap_or(0) as u64
                + token.end.unwrap_or(0) as u64
                + token.size as u64
        })
        .sum()
}

fn run_samples(
    operation: &str,
    input: &[u8],
    tokens: &mut [Token],
    iterations: usize,
    samples: usize,
    count_only: bool,
) {
    for _ in 0..samples {
        let start = Instant::now();
        let mut checksum = 0u64;
        for _ in 0..iterations {
            let mut parser = Parser::new();
            if count_only {
                checksum += parser.count(input).unwrap() as u64;
            } else {
                let count = parser.parse(input, tokens).unwrap();
                checksum += token_checksum(&tokens[..count]);
                black_box(&tokens);
            }
        }
        println!(
            "rust,{operation},{:.9},{iterations},{checksum}",
            start.elapsed().as_secs_f64()
        );
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments.len() != 4 {
        eprintln!("usage: {} WORKLOAD ITERATIONS SAMPLES", arguments[0]);
        std::process::exit(2);
    }
    let input = std::fs::read(&arguments[1]).unwrap();
    let iterations: usize = arguments[2].parse().unwrap();
    let samples: usize = arguments[3].parse().unwrap();
    assert!(iterations > 0 && samples > 0);
    let mut tokens = vec![Token::default(); TOKEN_CAPACITY];
    run_samples("parse", &input, &mut tokens, iterations, samples, false);
    run_samples("count", &input, &mut tokens, iterations, samples, true);
}
