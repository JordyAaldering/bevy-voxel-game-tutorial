#!/bin/bash
# Print location, attributes (cfg gates), doc comment and signature of every item named NAME in src/.
#   fn-doc.sh NAME | Type::NAME [--chapter N] [--body]
# --chapter N hides versions that are disabled in chapter N. --body prints the whole item.
# Items shorter than 30 lines are always printed whole.
exec "$(dirname "$0")/_tool.sh" doc "$@"
