// Releases develop to main: one new commit on main whose tree is develop's, minus the files
// that belong to the AI tooling and the lessons. Nothing is merged, so main never shares a
// merge base with develop and a release can never conflict or bring those files back.
//
// Works through a temporary index and git's plumbing, so the working tree and the current
// branch are never touched. Never pushes: it prints the push to run once main looks right.
//
//   npm run release            make the release commit
//   npm run release -- --dry   list what would be released, change nothing

import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const SOURCE = "develop";
const TARGET = "main";
/** Kept on develop only. Folders end in a slash. */
const EXCLUDED = [
  ".claude/",
  ".scratch/",
  "CLAUDE.md",
  "GLOSSARY.md",
  "docs/adr/",
  "docs/agents/",
];
/** The trailer that records which develop commit a release came from. */
const TRAILER = "Released-From";

const root = fileURLToPath(new URL("..", import.meta.url));
const dry = process.argv.includes("--dry");

function git(args, env) {
  return execFileSync("git", args, {
    cwd: root,
    encoding: "utf8",
    env: { ...process.env, ...env },
  }).trim();
}

function fail(message) {
  console.error(`release: ${message}`);
  process.exit(1);
}

// Moving main under a checkout of main would leave that checkout's files out of step.
if (git(["branch", "--show-current"]) === TARGET) {
  fail(
    `switch off ${TARGET} first: this moves ${TARGET} without touching the working tree`,
  );
}

const source = git(["rev-parse", "--verify", `${SOURCE}^{commit}`]);
const target = git(["rev-parse", "--verify", `${TARGET}^{commit}`]);

// Build develop's tree without the excluded paths in a throwaway index.
const scratch = mkdtempSync(join(tmpdir(), "kriegsspiel-release-"));
let tree;
try {
  const env = { GIT_INDEX_FILE: join(scratch, "index") };
  git(["read-tree", source], env);
  // --force: the throwaway index matches neither HEAD nor the working tree, and git rm would
  // otherwise refuse, taking it for staged work about to be lost.
  git(
    [
      "rm",
      "-r",
      "--cached",
      "--force",
      "--quiet",
      "--ignore-unmatch",
      "--",
      ...EXCLUDED,
    ],
    env,
  );
  tree = git(["write-tree"], env);
} finally {
  rmSync(scratch, { recursive: true, force: true });
}

if (tree === git(["rev-parse", `${target}^{tree}`])) {
  console.log(
    `release: ${TARGET} already matches ${SOURCE}; nothing to release`,
  );
  process.exit(0);
}

// The develop commits since the last release, for the message. Before the first release
// there is no trailer to start from, so the list is left out rather than spanning all history.
const last = git([
  "log",
  "-1",
  `--format=%(trailers:key=${TRAILER},valueonly)`,
  target,
]);
const changes = last
  ? git(["log", "--reverse", "--format=- %s", `${last}..${source}`])
  : "";
const short = git(["rev-parse", "--short", source]);
const message = [`Release ${SOURCE} ${short}`, changes, `${TRAILER}: ${source}`]
  .filter(Boolean)
  .join("\n\n");

if (dry) {
  console.log(git(["diff", "--stat", target, tree]));
  console.log(`\n${message}`);
  process.exit(0);
}

const commit = git(["commit-tree", tree, "-p", target, "-m", message]);
// Names the old value, so a main that moved since it was read is refused, not overwritten.
git([
  "update-ref",
  "-m",
  `release: ${SOURCE} ${short}`,
  `refs/heads/${TARGET}`,
  commit,
  target,
]);

console.log(message);
console.log(
  `\nrelease: ${TARGET} is now ${commit.slice(0, 7)}. Check it, then: git push origin ${TARGET}`,
);
