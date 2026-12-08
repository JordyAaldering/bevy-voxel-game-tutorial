#!/bin/bash
# Stop / SubagentStop hook: format the code and check the active chapter (all targets) before handing back.
# On errors or warnings it blocks once (exit 2) so Claude fixes them; if it already blocked this turn,
# it reports to the user instead (exit 1) to avoid a loop.
input=$(cat)
cd "${CLAUDE_PROJECT_DIR:-$(dirname "$0")/../..}" || exit 0

# Skip when another check is switching chapters right now (Cargo.toml is temporarily changed).
if [[ -e target/.check-chapters.lock ]] && ! flock -n target/.check-chapters.lock true; then
    exit 0
fi

cargo fmt 2>/dev/null
cargo fmt --manifest-path tools/chapter-src/Cargo.toml 2>/dev/null
log=$(cargo check --all-targets --message-format short 2>&1)
problems=$(grep -E '^[^ ]+: (error|warning)|^error(\[|:)' <<<"$log" | sort -u)
[[ -z "$problems" ]] && exit 0

msg="cargo check (active chapter) reports problems:
$(head -30 <<<"$problems")"
if [[ $(jq -r '.stop_hook_active // false' <<<"$input") == "true" ]]; then
    echo "$msg" >&2
    exit 1
fi
echo "$msg
Fix these before finishing (or explain to the user why they remain)." >&2
exit 2
