#![forbid(unsafe_code)]
//! Deterministic property and fuzz-style tests over arbitrary and structured bytes.

mod common;
use common::{MODES, compare};
use jsmn_rs::{Options, Parser, Token, tokenize_with_options};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }
}

fn string(rng: &mut Rng) -> Vec<u8> {
    let mut output = vec![b'"'];
    for _ in 0..rng.below(10) {
        match rng.below(14) {
            0 => output.extend_from_slice(b"\\\""),
            1 => output.extend_from_slice(b"\\\\"),
            2 => output.extend_from_slice(b"\\/"),
            3 => output.extend_from_slice(b"\\b\\f\\n\\r\\t"),
            4 => output.extend_from_slice(b"\\u0000"),
            5 => output.extend_from_slice(b"\\uD83D"),
            6 => output.extend_from_slice("猫".as_bytes()),
            7 => output.extend_from_slice("🐱".as_bytes()),
            8 => output.push(b'\n'),
            9 => output.push(0xff),
            10 => output.push(1),
            _ => output.push(b'a' + rng.below(26) as u8),
        }
    }
    output.push(b'"');
    output
}

fn value(rng: &mut Rng, depth: usize) -> Vec<u8> {
    match if depth == 0 {
        rng.below(5)
    } else {
        rng.below(7)
    } {
        0 => b"null".to_vec(),
        1 => b"true".to_vec(),
        2 => b"false".to_vec(),
        3 => format!(
            "-{}.{}e+{}",
            rng.below(1000),
            rng.below(1000),
            rng.below(99)
        )
        .into_bytes(),
        4 => string(rng),
        5 => {
            let mut output = b"[".to_vec();
            for index in 0..rng.below(5) {
                if index > 0 {
                    output.push(b',');
                }
                output.extend_from_slice(if rng.below(2) == 0 { b" " } else { b"\n" });
                output.extend(value(rng, depth - 1));
            }
            output.push(b']');
            output
        }
        _ => {
            let mut output = b"{".to_vec();
            for index in 0..rng.below(5) {
                if index > 0 {
                    output.push(b',');
                }
                output.extend(string(rng));
                output.push(b':');
                output.extend(value(rng, depth - 1));
            }
            output.push(b'}');
            output
        }
    }
}

fn mutate(rng: &mut Rng, mut input: Vec<u8>) -> Vec<u8> {
    if input.is_empty() {
        return vec![b'x'];
    }
    let index = rng.below(input.len());
    match rng.below(4) {
        0 => {
            input.remove(index);
        }
        1 => input.insert(index, rng.next() as u8),
        2 => input[index] = rng.next() as u8,
        _ => input.truncate(index),
    }
    input
}

#[test]
fn fuzz_arbitrary_bytes_match_all_modes() {
    let mut rng = Rng(0x005e_edc1_5019);
    let alphabet = b"{}[],:\"\\0129truefalsn XYZ\t\r\n\0\x01\x1f\x7f\x80\xff";
    let inputs: Vec<Vec<u8>> = (0..750)
        .map(|_| {
            (0..rng.below(72))
                .map(|_| alphabet[rng.below(alphabet.len())])
                .collect()
        })
        .collect();
    for options in MODES {
        compare(options, "parse", 32, &inputs);
        compare(options, "count", 0, &inputs);
    }
}

#[test]
fn property_structured_values_and_mutations_match() {
    let mut rng = Rng(0xc150_1719_0001);
    let mut inputs: Vec<Vec<u8>> = (0..350).map(|_| value(&mut rng, 4)).collect();
    inputs.extend((0..350).map(|_| {
        let generated = value(&mut rng, 3);
        mutate(&mut rng, generated)
    }));
    for options in MODES {
        compare(options, "parse", 128, &inputs);
        compare(options, "count", 0, &inputs);
    }
}

#[test]
fn fuzz_incremental_prefixes_match_all_modes() {
    let mut rng = Rng(0x1c1e_0001_9100);
    let inputs: Vec<Vec<u8>> = (0..120)
        .map(|_| {
            let generated = value(&mut rng, 2);
            mutate(&mut rng, generated).into_iter().take(40).collect()
        })
        .collect();
    for options in MODES {
        compare(options, "incremental", 64, &inputs);
    }
}

#[test]
fn allocating_wrapper_uses_the_same_tokens_on_success() {
    let mut rng = Rng(0x0011_2233_4455);
    for _ in 0..100 {
        let input = value(&mut rng, 3);
        let wrapped = tokenize_with_options(&input, Options::PARENT_LINKS);
        let mut parser = Parser::with_options(Options::PARENT_LINKS);
        let mut direct = vec![Token::default(); 128];
        let direct_result = parser.parse(&input, &mut direct);
        match (wrapped, direct_result) {
            (Ok(wrapped), Ok(_)) => {
                direct.truncate(parser.tokens_written());
                assert_eq!(wrapped, direct);
            }
            (Err(wrapped), Err(direct)) => assert_eq!(wrapped.kind, direct.kind),
            (wrapped, direct) => panic!("wrapper/direct disagreement: {wrapped:?} vs {direct:?}"),
        }
    }
}
