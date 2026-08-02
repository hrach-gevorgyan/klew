# Fuzz regressions

Every input that ever made `cargo fuzz run fuzz_lexer` fail gets committed here
as a permanent test case, named for what it broke. The roundtrip test picks up
`.sas` files in this directory automatically along with the rest of the corpus.

Empty so far — the fuzzer has not found a failing input.
