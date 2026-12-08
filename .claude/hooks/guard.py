#!/usr/bin/env python3
"""PreToolUse guard: git stays read-only, nothing is uploaded.

Allowlist for git and gh (anything not known to be read-only is blocked), denylist for network uploads.
Exit code 2 blocks the tool call and shows the reason to Claude. It is a backstop, not a sandbox: a script
that uploads by itself is not caught, which is why CLAUDE.md states the rules too.
"""

import json
import os
import re
import shlex
import sys

GIT_READ = {
    "status", "diff", "log", "show", "blame", "annotate", "shortlog", "describe", "rev-parse", "rev-list",
    "ls-files", "ls-tree", "cat-file", "grep", "merge-base", "name-rev", "for-each-ref", "show-ref",
    "whatchanged", "range-diff", "check-ignore", "count-objects", "help", "version", "var",
}
# Subcommands that are read-only only with some arguments.
GIT_CONDITIONAL = {
    "branch": lambda a: not any(x in a for x in ("-d", "-D", "--delete", "-m", "-M", "--move", "-c", "-C", "--copy",
                                                   "-f", "--force", "-u", "--set-upstream-to", "--unset-upstream",
                                                   "--edit-description"))
                        and (all(x.startswith("-") for x in a) or any(x in a for x in ("--list", "-l", "--contains",
                                                                                     "--merged", "--no-merged"))),
    "remote": lambda a: a in ([], ["-v"], ["--verbose"]) or (a[:1] in (["show"], ["get-url"]) and len(a) >= 1),
    "stash": lambda a: a[:1] in (["list"], ["show"]),
    "tag": lambda a: a == [] or a[:1] in (["-l"], ["--list"]),
    "worktree": lambda a: a[:1] == ["list"],
    "reflog": lambda a: a == [] or a[:1] == ["show"],
    "config": lambda a: bool(a) and a[0] in ("--get", "--get-all", "--get-regexp", "--list", "-l"),
    "notes": lambda a: a[:1] in (["list"], ["show"]),
}
GIT_GLOBAL_WITH_VALUE = {"-C", "--git-dir", "--work-tree", "--namespace"}

GH_READ_VERBS = {"view", "list", "status", "diff", "checks"}

UPLOAD_COMMANDS = {"scp", "sftp", "ftp", "lftp", "nc", "ncat", "netcat", "socat", "telnet", "ssh", "http", "https",
                   "xh", "httpie", "twine", "gsutil", "rclone", "aws", "az", "gcloud", "s3cmd", "croc", "magic-wormhole"}
PUBLISH = [("cargo", "publish"), ("cargo", "login"), ("cargo", "owner"), ("cargo", "yank"), ("npm", "publish"),
           ("pnpm", "publish"), ("yarn", "publish"), ("gem", "push"), ("docker", "push"), ("podman", "push"),
           ("poetry", "publish"), ("uv", "publish")]
CURL_UPLOAD = re.compile(r"^(-d|--data.*|-F|--form.*|-T|--upload-file|--json|-X|--request|--post.*)$")
WGET_UPLOAD = re.compile(r"^--(post-data|post-file|method|body-data|body-file)")
SCRIPT_UPLOAD = re.compile(r"(requests|httpx)\.(post|put|patch)|urlopen\(|http\.client|socket\.socket|"
                           r"fetch\([^)]*method|XMLHttpRequest|Invoke-WebRequest")
WRAPPERS = {"sudo", "env", "command", "exec", "nohup", "time", "nice", "ionice", "stdbuf", "builtin", "xargs"}


def block(reason: str) -> None:
    print(f"Blocked by .claude/hooks/guard.py: {reason}", file=sys.stderr)
    sys.exit(2)


def segments(cmd: str):
    """Split a shell command line into simple commands (good enough for a guard)."""
    cmd = cmd.replace("$(", "\n").replace("`", "\n").replace("<(", "\n").replace(">(", "\n")
    for part in re.split(r"\|\||&&|[;|&\n(){}]", cmd):
        part = part.strip()
        if part:
            yield part


def words(segment: str):
    try:
        w = shlex.split(segment, comments=True)
    except ValueError:
        w = segment.split()
    # Drop env assignments and wrappers (and the options of timeout/xargs).
    while w:
        head = os.path.basename(w[0])
        if re.match(r"^[A-Za-z_][A-Za-z0-9_]*=", w[0]):
            w = w[1:]
        elif head in WRAPPERS:
            w = w[1:]
            while w and w[0].startswith("-"):
                w = w[1:]
        elif head == "timeout":
            w = w[1:]
            while w and (w[0].startswith("-") or re.match(r"^[0-9.]+[smhd]?$", w[0])):
                w = w[1:]
        else:
            break
    return w


def check_git(args):
    i = 0
    while i < len(args) and args[i].startswith("-"):
        a = args[i]
        if a == "-c" or a.startswith("-c") and a != "-C":
            block("`git -c` can run arbitrary commands through config; not allowed.")
        if a in GIT_GLOBAL_WITH_VALUE:
            i += 1
        i += 1
    if i >= len(args):
        return
    sub, rest = args[i], args[i + 1:]
    if sub in GIT_READ:
        if sub == "diff" or sub == "log" or sub == "show":
            if any(r.startswith("--ext-diff") for r in rest):
                block("external diff tools are not allowed.")
        return
    cond = GIT_CONDITIONAL.get(sub)
    if cond and cond(rest):
        return
    block(f"`git {sub}` can change the repository or a remote. Git is read-only here; the user runs git writes.")


def check_gh(args):
    pos = [a for a in args if not a.startswith("-")]
    if pos[:2] == ["auth", "status"] or pos[:1] in (["search"], ["help"], ["version"], ["status"]):
        return
    if len(pos) >= 2 and pos[1] in GH_READ_VERBS:
        return
    block("this `gh` command can create or change something on GitHub (and `gh api` can POST). Only view/list/status.")


def check_command(w):
    if not w:
        return
    head = os.path.basename(w[0])
    args = w[1:]
    if head in ("bash", "sh", "zsh", "dash", "fish") and "-c" in args:
        idx = args.index("-c")
        if idx + 1 < len(args):
            check_bash(args[idx + 1])
        return
    if head == "eval":
        check_bash(" ".join(args))
        return
    if head == "git":
        check_git(args)
    elif head == "gh":
        check_gh(args)
    elif head in UPLOAD_COMMANDS:
        block(f"`{head}` can send data off this machine.")
    elif head == "rsync" and any(":" in a and not a.startswith("-") for a in args):
        block("rsync to a remote host uploads data.")
    elif head == "curl" and any(CURL_UPLOAD.match(a) or re.match(r"^-[a-zA-Z]*[dFTX]", a) for a in args):
        block("curl with a request body, form, upload or custom method sends data.")
    elif head == "wget" and any(WGET_UPLOAD.match(a) for a in args):
        block("wget with a request body sends data.")
    elif any((head, a) in PUBLISH for a in args[:1]):
        block(f"`{head} {args[0]}` publishes or authenticates to a registry.")


def check_bash(cmd: str):
    if SCRIPT_UPLOAD.search(cmd) and re.search(r"\b(python[0-9.]*|node|deno|bun|ruby|perl|php)\b", cmd):
        block("inline script appears to send data over the network.")
    for seg in segments(cmd):
        check_command(words(seg))


def main():
    data = json.load(sys.stdin)
    tool = data.get("tool_name", "")
    ti = data.get("tool_input", {}) or {}

    if tool in ("Edit", "Write", "MultiEdit", "NotebookEdit"):
        path = ti.get("file_path") or ti.get("notebook_path") or ""
        if re.search(r"(^|/)\.git(/|$)", path):
            block("files in .git/ are never edited (git is read-only).")
        return
    if tool == "Agent":
        if ti.get("isolation") == "remote":
            block("remote agents upload the repository to the cloud.")
        return
    if tool == "Bash":
        check_bash(ti.get("command", ""))


if __name__ == "__main__":
    main()
