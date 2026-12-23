#!/usr/bin/env bash
# practice-library.sh - regenerate the practice library (crates/mr-sitting/practice/: four files a case and
# cases.txt) from cases.in. It runs the generator row with MR_PRACTICE_WRITE=1, which overwrites the committed
# files; without the variable the same row only compares. Run from the mr repository root; `cargo` must be the
# pinned toolchain (put $HOME/.cargo/bin first in PATH). Exit 0 = the files were written.
set -euo pipefail
cd "$(dirname "$0")/.."
MR_PRACTICE_WRITE=1 cargo nextest run --locked -p mr-sitting -E 'test(/(^|::)ms_w1t_practice_library_current$/)'
