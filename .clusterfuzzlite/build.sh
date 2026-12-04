#!/bin/bash -eu
cd "$SRC/adaptive-runner-v4/fuzz"
cargo fuzz build --fuzz-dir . -O --debug-assertions
for target in fuzz_targets/*.rs; do
    bin_name="$(basename "$target" .rs)"
    cp "target/x86_64-unknown-linux-gnu/release/${bin_name}" "$OUT/"
done
