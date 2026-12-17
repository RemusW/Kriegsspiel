// Runs the desktop app twice on this machine, to see what umpires see of each other: host a
// game in one window and join it from the other.
//
// Two `tauri dev` processes share one Vite server: the first starts it, the second is told
// not to and starts once it is up. Both watch the Rust code, so a change restarts both apps
// on the same build (cargo's lock makes one wait for the other's build), and both come back
// on the menu with no game hosted.

import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { connect } from "node:net";
import { fileURLToPath } from "node:url";
import { setTimeout as sleep } from "node:timers/promises";

const DEV_PORT = 1420; // devUrl in crates/desktop/tauri.conf.json
const root = fileURLToPath(new URL("..", import.meta.url));
const tauriCli = fileURLToPath(
  new URL("../node_modules/@tauri-apps/cli/tauri.js", import.meta.url),
);
const config = JSON.parse(
  readFileSync(
    new URL("../crates/desktop/tauri.conf.json", import.meta.url),
    "utf8",
  ),
);

function listening(port) {
  return new Promise((resolve) => {
    const socket = connect({ host: "localhost", port });
    socket.once("connect", () => {
      socket.end();
      resolve(true);
    });
    socket.once("error", () => resolve(false));
  });
}

// Run through Node rather than a shell, so the JSON passed to `--config` arrives intact on
// every platform.
function tauriDev(args = []) {
  return spawn(process.execPath, [tauriCli, "dev", ...args], {
    cwd: root,
    stdio: "inherit",
  });
}

if (await listening(DEV_PORT)) {
  // The first app's Vite would fail to start, and both windows would load whatever holds it.
  console.error(
    `[tauri:pair] Port ${DEV_PORT} is in use. Stop the dev server holding it first.`,
  );
  process.exit(1);
}

const first = tauriDev();
let second;

first.on("exit", (code) => {
  // The second app loads its page from the first's Vite server, which is gone with it.
  second?.kill();
  process.exit(code ?? 0);
});

for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => {
    second?.kill(signal);
    first.kill(signal);
  });
}

while (!(await listening(DEV_PORT))) {
  await sleep(250);
}

// `--config` is merged into tauri.conf.json as a JSON merge patch: `null` removes a key and
// an array is replaced whole, so the window is copied in full before it is changed. The
// offset keeps it from opening exactly over the first one.
const [window] = config.app.windows;
const overrides = {
  build: { beforeDevCommand: null },
  app: {
    windows: [{ ...window, title: `${window.title} (2)`, x: 120, y: 120 }],
  },
};
second = tauriDev(["--config", JSON.stringify(overrides)]);
second.on("exit", () => {
  second = undefined;
  console.log("[tauri:pair] The second app closed; the first keeps running.");
});
