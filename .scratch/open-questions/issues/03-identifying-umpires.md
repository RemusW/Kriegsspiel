# Identifying umpires

Status: needs-triage

## Question

How does an umpire prove who they are: a token from the host, an invite code? Not designed
yet.

## Why it is needed

- The server must stop a player from claiming umpire rights.
- Presence (issue 05) needs to say whose cursor is whose.
- Until it exists, nothing stops a page the umpire happens to be visiting from opening a
  WebSocket to their own server and sending commands, or from reading `/save`. The HTTP routes
  allow any origin for that reason (see Server endpoints in `CLAUDE.md`): being strict there
  would only move the hole, not close it.

## What it does not need to do

Carry undo history across connections. That history is deliberately dropped with the
connection (`docs/adr/0018-undo-per-umpire-and-per-field.md`), so identity is only about who
may do what.

## Current state

Every connection is treated as a new umpire. `Doc::forget_umpire` drops the entry when the
connection ends, which is collection today and becomes the thing that enforces the rule once
an id can come back.

## Owed to the client

A way to *see* that the history is gone. `Step::Empty` is `Effect::None`, so Ctrl+Z after a
reconnect sends nothing at all and the key looks broken. A snapshot should say whether undo
and redo are available, so the UI can grey them out.

## Later

Identity must also cover non-human clients with named, revocable tokens (issue 07), and a
cloud-hosted server would need a lasting identity per player and umpire.
