# Presence for umpires

Status: needs-triage

## Question

Umpires should see each other work live: other umpires' cursors and selections, and pieces
moving while another umpire drags them. Not designed yet.

## Constraints

- Presence is transient. It is not part of `Doc`, not saved and not undoable. A drag still
  ends in one edit command; presence updates only show the drag while it happens.
- Umpires only. A piece mid-drag shows where it is going, so the server never forwards
  presence to players, the same as any other hidden information.
- Throttle updates (a starting guess is around 20 a second), let the receiving engine smooth
  between them, and drop outdated ones instead of queueing them.
- Show which pieces another umpire is holding, so two umpires do not grab the same piece
  unawares. If they do, per-umpire undo already copes with the result.
- Needs umpire identity (issue 03) to say whose cursor is whose.
