# How the relay connects players to the umpire

Status: needs-triage

## Question

Either the relay forwards WebSocket traffic both ways (simple, but all traffic passes through
it), or it only introduces the two sides and they connect directly over WebRTC (less relay
load, more moving parts).

## Leaning

Start with forwarding.

## Related

- `docs/adr/0010-websockets-first.md`
- `docs/adr/0012-relay-for-lobby-codes.md`
