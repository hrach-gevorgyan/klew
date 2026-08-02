//! Writes the committed seed corpus out as one file per input, so `cargo fuzz`
//! can start from it:
//!
//!   cargo run -p klew-lexer --example materialize_seeds -- fuzz/corpus/fuzz_lexer
//!   cargo +nightly fuzz run fuzz_lexer

// The decoder is shared with tests/seeds.rs; keeping one copy means the seed
// format cannot drift between the thing that reads it and the thing that
// replays it.
#[path = "../tests/common/mod.rs"]
mod common;

use std::{fs, path::PathBuf, process::ExitCode};

use common::{decode_seeds, seed_file};

fn main() -> ExitCode {
    let Some(target) = std::env::args().nth(1).map(PathBuf::from) else {
        eprintln!("usage: materialize_seeds <output-directory>");
        return ExitCode::FAILURE;
    };

    let text = match fs::read_to_string(seed_file()) {
        Ok(text) => text,
        Err(e) => {
            eprintln!("cannot read {}: {e}", seed_file().display());
            return ExitCode::FAILURE;
        }
    };

    if let Err(e) = fs::create_dir_all(&target) {
        eprintln!("cannot create {}: {e}", target.display());
        return ExitCode::FAILURE;
    }

    let seeds = decode_seeds(&text);
    for (i, seed) in seeds.iter().enumerate() {
        let path = target.join(format!("seed{i:04}"));
        if let Err(e) = fs::write(&path, seed) {
            eprintln!("cannot write {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
    }

    println!("wrote {} seeds to {}", seeds.len(), target.display());
    ExitCode::SUCCESS
}
