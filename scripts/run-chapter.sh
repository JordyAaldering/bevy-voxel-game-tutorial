#!/bin/bash
# Run one chapter (or the structure editor built against it) with its own save directory.
#   run-chapter.sh N                 run chapter N until the window is closed
#   --editor                         run the structure editor instead (chapter 22 or later)
#   --seconds S                      stop after S seconds with Ctrl-C (SIGINT), so the game still saves on exit
#   --fresh                          delete this chapter's save first
# From chapter 14 (saving) the game gets `savedata/chapterNN` (editor: `savedata/chapterNN-editor`) as its save
# directory, so a rerun reuses that chapter's world instead of generating a new one, and chapters never read each
# other's saves. Without this script, a plain `cargo run` starts a fresh world in `savedata/world`.
# Temporarily switches the bin path in Cargo.toml and always restores it. Exit code: the game's, 0 after --seconds.
set -uo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

chapter=""; bin=main; seconds=""; fresh=0
while [[ $# -gt 0 ]]; do
    case "$1" in
        --editor) bin=structure_editor ;;
        --seconds) seconds="$2"; shift ;;
        --fresh) fresh=1 ;;
        *) chapter=$((10#$1)) ;;
    esac
    shift
done
[[ -z "$chapter" ]] && { echo "Usage: $0 N [--editor] [--seconds S] [--fresh]"; exit 1; }
[[ $bin == structure_editor && $chapter -lt 22 ]] && { echo "--editor needs chapter 22 or later" >&2; exit 1; }
[[ $fresh -eq 1 && $chapter -lt 14 ]] && echo "note: --fresh ignored, chapter $chapter has no saving (starts at 14)" >&2

nn=$(printf "%02d" "$chapter")
args=()
if [[ $chapter -ge 14 ]]; then
    save="$root/savedata/chapter$nn"
    [[ $bin == structure_editor ]] && save="$save-editor"
    [[ $fresh -eq 1 ]] && rm -rf -- "$save"
    args=("$save")
fi

backup=$(mktemp)
cp Cargo.toml "$backup"
# Runs once: on INT/TERM the trap exits, which fires the EXIT trap; the guard makes that second call a no-op.
restore() { [[ -f "$backup" ]] || return 0; cp "$backup" Cargo.toml; rm -f "$backup"; }
trap restore EXIT
trap 'exit 130' INT TERM
"$root/scripts/chapter.sh" "$chapter"

cargo build --bin "$bin" || exit $?
if [[ -n "$seconds" ]]; then
    # Bevy turns SIGINT into `AppExit`, so the game saves on exit (checked: the game receives it through cargo).
    # `--foreground` sends it once: a second SIGINT (to the process group) makes Bevy skip the graceful exit.
    timeout --foreground --signal=INT --kill-after=20 "$seconds" cargo run --bin "$bin" -- "${args[@]}"
    status=$?
    [[ $status -eq 124 ]] && status=0
    exit $status
fi
cargo run --bin "$bin" -- "${args[@]}"
