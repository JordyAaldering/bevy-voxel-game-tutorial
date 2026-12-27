#!/bin/bash
# Measure the chapter gates (`#[cfg(sinceNN/untilNN/onlyNN)]`) of src/:
#   - the number of gates per file, with the chapters that compile the file;
#   - functions and types with several versions, sorted by the number of lines a version shares with the previous one;
#   - gates that do nothing: always or never true, or with a part that is always true, in those chapters.
#   gate-audit.sh [--all] [FILE...]    (15 rows per table without --all; FILE limits the report, e.g. chunk.rs)
exec "$(dirname "$0")/_tool.sh" audit "$@"
