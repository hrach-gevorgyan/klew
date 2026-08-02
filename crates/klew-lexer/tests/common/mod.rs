//! Shared by `tests/seeds.rs` and `examples/materialize_seeds.rs`, which is
//! why it lives in a `common` module rather than in either one.

use std::path::PathBuf;

pub fn seed_file() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/fuzz_lexer.txt")
}

/// Decodes the seed corpus format: one input per line, printable ASCII
/// literal, `\\` `\n` `\r` `\t` and `\xNN` for everything else. Comments and
/// blank lines are skipped.
///
/// An unrecognised escape is kept verbatim rather than silently dropped — a
/// seed that decodes to the wrong bytes is a test that no longer tests what it
/// was committed for.
pub fn decode_seeds(text: &str) -> Vec<Vec<u8>> {
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(decode_line)
        .collect()
}

fn decode_line(line: &str) -> Vec<u8> {
    let bytes = line.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] != b'\\' {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        match bytes.get(i + 1) {
            Some(b'\\') => {
                out.push(b'\\');
                i += 2;
            }
            Some(b'n') => {
                out.push(b'\n');
                i += 2;
            }
            Some(b'r') => {
                out.push(b'\r');
                i += 2;
            }
            Some(b't') => {
                out.push(b'\t');
                i += 2;
            }
            Some(b'x') => match hex_pair(bytes.get(i + 2), bytes.get(i + 3)) {
                Some(byte) => {
                    out.push(byte);
                    i += 4;
                }
                None => {
                    out.push(b'\\');
                    i += 1;
                }
            },
            _ => {
                out.push(b'\\');
                i += 1;
            }
        }
    }
    out
}

fn hex_pair(hi: Option<&u8>, lo: Option<&u8>) -> Option<u8> {
    let hi = hex_digit(*hi?)?;
    let lo = hex_digit(*lo?)?;
    Some(hi * 16 + lo)
}

fn hex_digit(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
