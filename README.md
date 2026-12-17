# Kriegsspiel

A tabletop-simulator-style tool for running Kriegsspiel games. An umpire edits a map and moves
pieces on a 3D table; players join from a browser and see only what their side is allowed to
see.

The scene is 3D, but most interaction is 2D, flat on the map. Pieces are simple blocks with an
image on the top face.

## Requirements

- Node.js 22 or newer
- Rust (stable)
- The [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your platform

## Running

```sh
npm install

# Desktop app; Host Game runs the game server inside it
npm run tauri dev

# Two desktop apps: host in one, join from the other
npm run tauri:pair

# Or, to work in a browser: the server and the client separately
npm run server
npm run dev        # then open http://localhost:1420 and click Join Game
```

## Checks

```sh
npm run build                      # typecheck and build the client
cargo test -p kriegsspiel-server   # server and model tests
```

## Roadmap

1. Done: project scaffold (client, server library crate, Tauri shell embedding it, shared
   message types).
2. Done: document model with tests.
3. Editor basics: camera, map plane, units, select/move, undo, turns, screenshot, save/open
   with embedded images.
4. Server and lobby: authoritative board, per-side filtered views, players joining on the
   same network first; then the relay and join-by-code over the internet.
5. Installers for Windows, Linux and Mac; Docker deployment of the relay.
6. Presence for umpires: live cursors, selections and drags.
7. Team messages, held until the turn ends.
8. Terrain: heightmap geometry, custom TSL shader, map baking, placed models.
