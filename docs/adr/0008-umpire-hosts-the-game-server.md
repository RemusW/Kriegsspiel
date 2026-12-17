# The umpire's desktop app hosts the game server

There is then no hosted game service to operate, and an umpire is always present in a
Kriegsspiel game anyway. The consequences (a library crate, three ways for players to reach
the umpire, a game pausing when the app closes) are listed in CLAUDE.md.

- **Keep the game server a library crate.** The Tauri app embeds it; the standalone binary
  wrapping the same crate keeps a dedicated host possible.
- **Players reach the umpire three ways:** same network (direct), port forwarding (direct),
  or through the relay (everyone else). The player page must be served so that secure-page
  rules do not block the connection; serving it from the relay over HTTPS with a secure
  WebSocket to the relay is the straightforward route.
- **A game pauses when the umpire's app closes.** State lives on the umpire's machine, so
  save on every turn and let players reconnect to a resumed game.
- **Possible future goal: a cloud-hosted server** (deferred). It would serve play-by-post
  games that run for weeks, where players and umpires check in while the host is offline.
  The same server crate would run as a persistent service on one small VPS in Docker, with
  saves on disk and offsite backups. Everyone would connect to it directly, so the relay
  would no longer be needed. It needs a lasting identity per player and umpire, such as a
  private link containing a secret. Estimated at roughly $6–20 a month (Nov 2026 prices). To
  keep this cheap to add later:
  - Keep the server crate free of Tauri dependencies.
  - Pass the storage location in from outside.
  - Never assume the host umpire is on the same machine as the server.
- **Tauri renders through the system web view.** Linux's WebKitGTK probably has no WebGPU,
  so the desktop app there would run on the WebGL2 fallback. Test the 3D scene on Linux early,
  and test the fallback elsewhere with `forceWebGL: true`. Players use their own browsers, so
  this does not limit them.
