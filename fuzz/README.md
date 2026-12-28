# Fuzzing

`TESTING.md` §4 makes this non-negotiable: the parser will meet binary files,
truncated files and invalid UTF-8 on machines whose contents you will never
see, and there is no crash reporting to tell you when it went wrong.

This is its own Cargo workspace. `cargo-fuzz` builds with nightly and a
sanitizer, and neither belongs in the main build.

## Running

```
cargo +nightly fuzz run fuzz_lexer  -- -max_total_time=600
cargo +nightly fuzz run fuzz_parser -- -max_total_time=600
```

**On Windows** the build succeeds but the binary fails to start with
`STATUS_DLL_NOT_FOUND` (`0xc0000135`) unless the AddressSanitizer runtime is on
`PATH`. It ships with the MSVC toolset:

```
$env:PATH = "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64;$env:PATH"
```

Adjust the toolset version to match yours. Alternatively `--sanitizer=none`
skips ASan entirely, which costs little here: `klew-lexer` contains no `unsafe`,
so the assertions in the target are the real oracle and libFuzzer's coverage
guidance is the part that matters.

## The committed seeds

`fuzz/corpus/` is gitignored — it is machine-generated and large. A distilled
set is committed as `fuzz/seeds/fuzz_lexer.txt`, and
`crates/klew-lexer/tests/seeds.rs` replays every one of them on stable Rust as
part of `cargo test`.

`.github/workflows/fuzz.yml` runs both targets nightly on Linux and carries the
corpus forward from run to run.

## What the target asserts

Not just "did not panic". It checks the invariant the whole project rests on:
tokens tile the input exactly — no gaps, no overlaps, no empty tokens, no span
splitting a UTF-8 character. A lexer that silently drops bytes on a malformed
file is a worse outcome than one that crashes, because the crash is visible and
the dropped bytes are not.

## When it finds something

1. The failing input lands in `fuzz/artifacts/fuzz_lexer/crash-<hash>`.
2. Reproduce it: `cargo +nightly fuzz run fuzz_lexer fuzz/artifacts/fuzz_lexer/crash-<hash>`.
3. Minimize it: `cargo +nightly fuzz tmin fuzz_lexer fuzz/artifacts/fuzz_lexer/crash-<hash>`.
4. Add the minimized input to `fuzz/seeds/fuzz_lexer.txt` as a permanent
   regression — `tests/seeds.rs` replays every seed on stable Rust, so it stays
   covered by `cargo test` afterwards.
5. Then fix the lexer.

## Runs so far

| Date | Target | Executions | Result |
|---|---|---|---|
| 2026-08-03 | `fuzz_lexer` | 4,995,784 in 601s | No defects. 855 coverage edges, 1,520-file corpus, no artifacts written. |

The seed file distills that corpus: its 793 inputs reach 833 of those 855 edges
in 13 KB.
