#!/bin/bash
# List the items of a Rust file: line range, signature, cfg gates and the first line of the doc comment.
#   outline.sh FILE [--chapter N]      (--chapter hides items disabled in chapter N)
# Use it before reading a file, then read only the line ranges you need.
exec "$(dirname "$0")/_tool.sh" outline "$@"
