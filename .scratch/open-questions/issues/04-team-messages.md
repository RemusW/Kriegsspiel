# Team messages

Status: needs-triage

## Question

During a turn, players send messages to teammates; the server holds them and they are
processed when the turn ends (Target user scenario in `CLAUDE.md`). What happens to them then
is not designed:

- Delivered as written, or reviewed by umpires first (delayed, lost or intercepted, as in
  classic Kriegsspiel)?
- Do players send orders to the umpires the same way?

## Constraints

Either way, messages are game state: saved with their turn and never sent to the other side.
