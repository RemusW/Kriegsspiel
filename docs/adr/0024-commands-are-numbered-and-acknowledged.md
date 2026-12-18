# Commands are numbered and each snapshot acknowledges them

A client numbers each command it sends, from 1 on every new connection, and every snapshot
carries the highest number the server has processed on that connection, whether the command
was applied or refused. The server reads the number before the command, so a command that
does not parse is still acknowledged. A pending edit is settled only by a snapshot whose number
covers it. A WebSocket keeps order in each direction but not between them, so a snapshot
woken by another umpire's edit can arrive before the server has read this client's command;
settling on any board made units snap back and then jump forward.

## Considered options

- **Both ends count frames, with no number on the wire.** Smaller, but any frame counted on
  one side and not the other shifts every later acknowledgement without an error, and it
  depends on an ordered transport, which ADR 0010 leaves open.
- **A separate acknowledgement message.** It could arrive before the board that holds the
  edit, which brings the snap-back back. Inside the snapshot, the board and the commands it
  reflects cannot disagree.

## Consequences

The number belongs to the connection, not the umpire or the document, so the server keeps it
in the connection's loop and not in `Doc`. It is cumulative: skipped snapshots (ADR 0021) and
commands that get no reply leave nothing unsettled once a later snapshot arrives. Closing the
connection drops every pending edit, since its numbers can no longer be acknowledged. Uploads
are not commands and are not numbered.

On the client, the connection numbers commands and keeps the pending edits already sent, and
settles them before the board reaches the store. The store holds the board exactly as the
server sent it; the engine draws it with the sent edits and then the edits of a gesture still
in progress, which are the only ones it keeps.
