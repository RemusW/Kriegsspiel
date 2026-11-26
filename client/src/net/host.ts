// Only the desktop app can host: it runs the game server in its own process. A browser has
// no server to start, only one to join.

import { invoke, isTauri } from "@tauri-apps/api/core";

export const canHost = isTauri();

/**
 * Start the game server inside the desktop app. Resolves once it is listening; rejects with
 * the reason, such as the port being taken, if it could not start. Hosting again while the
 * server runs resolves at once and keeps its game.
 */
export function hostGame(): Promise<void> {
  return invoke("host_game");
}
