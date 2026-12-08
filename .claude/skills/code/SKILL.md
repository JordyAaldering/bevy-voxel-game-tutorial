---
name: code
description: Coding mode. Runs a feature or change through planner → user approval → implementer → independent reviewer → documenter subagents, with state in notes/tasks/. Use when the user types /code.
argument-hint: <task description> | continue [task]
disable-model-invocation: true
---

# Coding mode

The user explicitly asked for this pipeline; spawning the subagents below is intended. Keep your own context small:
pass agents the task file path, relay their short replies, and don't re-read what they read.

## Start or continue

- `/code continue [task]`: run `scripts/progress.sh [task]` and resume at the first unticked step.
- Otherwise create `notes/tasks/<kebab-name>.md` from `notes/tasks/_template.md`: title, active chapter (from
  `scripts/progress.sh`, unless the request names another), `Request:` = the user's words verbatim.

## Pipeline

1. **Plan**: spawn `planner` with the task file path. Show the user its reply plus the `## Plan` section
   (`scripts/section.sh <task> "Plan"`). **Stop and wait for approval.** On feedback, spawn `planner` again with the
   feedback; when approved, tick `Plan approved`.
2. **Implement**: spawn `implementer` with the task file path.
3. **Review**: spawn a fresh `reviewer` with only the task file path (never your own opinion of the change).
4. **Fix**: if the review has bug, gate or docs findings, spawn `implementer` with "fix review findings", then a fresh
   `reviewer` once more. After two rounds, stop and ask the user. Nits: list them for the user, don't loop.
5. **Document**: spawn `documenter` with the task file path.
6. **Report** to the user in a few lines: what changed (files), check results, review outcome, what to try in the
   running game, and anything left open. Don't offer to commit.

Run the agents one after another (each depends on the previous one), in the foreground.
