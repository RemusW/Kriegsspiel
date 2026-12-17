# Agent control through MCP (future goal)

Status: needs-triage

## Goal

An AI agent such as Claude Code controls the board as one more umpire client: a `crates/mcp`
crate using `rmcp` over stdio connects to the game server's WebSocket with umpire rights and
turns each tool call into an ordinary command, plus read tools such as `get_board`. It goes
through the same checks, undo and filtering as a person; with player rights it would be a fair
AI opponent. Not inside the game server, so there is no second way in.

It comes after step 4 of the order of work.

## Keeping it cheap to add

The first and third points bind code written today, and are kept short in `CLAUDE.md` under
Architecture rules.

- Commands describe intent, not input ("move units 3 and 5 to these positions"). Every board
  change is a command, and a multi-unit move is one command.
- Every command has a request id and gets a reply: applied, partial or refused, with the
  reason.
- The server validates every command: unknown ids, non-finite numbers, off-map positions.
- Identity covers non-human clients with named, revocable tokens (issue 03). An agent gets its
  own umpire identity, and the umpire who invited it can undo its steps.
- Commands derive `schemars::JsonSchema` next to `TS`, so the MCP tool schemas come from the
  same Rust types. Doc comments on command fields become tool descriptions.
