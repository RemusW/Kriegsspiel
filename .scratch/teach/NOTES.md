# Teaching notes

## Preferences

- Workspace lives in `.scratch/teach/` (gitignored) so the repository root stays bare.
  Decided 2026-11-21.
- Graphics programmer. Skip graphics and three.js basics entirely. Analogies to frame loops,
  keyframe interpolation and double buffering are welcome where they are accurate, not
  decorative.
- Wants to read the code unaided and explain it out loud. So every lesson should quote the
  actual file and line, and end with something to say aloud, not just recognise.
- Asked for three things at once (read the code / fundamentals / interview-ready). Treat
  "interview-ready" as the test of the other two: if it can be said aloud from memory, it
  is learned.

## Working notes

- Self-assessed weak spots, session 1: why WebSocket at all, the `tokio::select!` loop,
  optimistic updates. That is the whole spine of the model, in dependency order. Teach it in
  that order: transport, then fan-out, then the client's local preview.
- Planned sequence after lesson 1:
  - 0002 - the per-connection loop: `tokio::select!`, the watch channel, `Effect`, why each
    connection renders its own snapshot.
  - 0003 - optimistic edits: `PendingEdits`, "what is on screen is board + edits in flight",
    why a refusal still sends a board. Gambetta as primary source.
  - 0004 - reconnection and identity: `next_umpire`, what is lost on reconnect, what a real
    `UmpireId` costs.
  - 0005 - the snapshot's cost, and why presence cannot use it. Leads into step 5.
- Spacing: open each lesson from 0002 on with two recall questions about the previous one,
  before any new material. Done in 0002 (why HTTP cannot push; what ordering is spent on).
- 0002 shipped 2026-11-22. It teaches cancel safety as new material rather than background,
  per LR-0001. The worked example &mdash; axum documents no cancel safety for `recv`, so read
  three lines of its source and apply tokio's rule &mdash; is the bit most worth checking
  retention on. Open 0003 by asking for the two reasons the watch channel carries no data,
  and for why `send_view` drops the lock before writing.
- Settled 2026-11-23: per-unit deltas rejected, `CLAUDE.md` amended. See LR-0002. Do not
  teach deltas as a planned future state. `docs/adr/0021` still carries a softer version of
  the line ("left until measurements call for it") &mdash; offered to amend it, owner has not
  said yet.
- 0003 shipped 2026-11-23. Its sharpest point is that this project does optimistic updates,
  *not* Gambetta's client-side prediction, and the two reasons it can skip sequence numbers
  (absolute commands; no simulation). Check that one survives into lesson 4's warm-up.
- Three loose ends offered at the end of 0003, any of which could become a lesson:
  `Step::Partial` and telling an umpire *why* a command was refused (the one genuinely
  unfinished part of the model); whether `PendingEdits` should cover spawns and deletions,
  which it structurally cannot today; and why pending edits live in the engine rather than
  the Zustand store. That last one is the best React teaching opportunity in the whole
  codebase &mdash; per-frame state vs. render-triggering state &mdash; and 0019 already
  decided it. Consider it for 0005.
- 0004 shipped 2026-11-23, and **the owner acted on it the same day**: they read the leak
  section and directed the fix ("for undos, Doc umpires undo list should be deleted when an
  umpire disconnects"). Built it: `Doc::forget_umpire`, called from `client()` around a new
  `serve_client`. See learning record 0003. Two consequences for teaching. First, a lesson
  that names a defect here will be read as a work item, so say what the fix costs and what it
  rests on. Second, the lesson's framing &mdash; leak and identity as one piece of work
  &mdash; turned out to be wrong, and the owner said so: they want undo lost on a connection
  drop *even once identity exists*. The codebase backed them (undo is in no save and cleared
  by a load). Now ADR 0018. Lesson 4 carries a callout recording both the fix and my corrected
  argument; the leak claim in it is deliberately left standing, because the fix only makes
  sense after the argument.
- **Teaching note from that exchange:** the owner argues back against a recommendation and
  wins on the merits. So state recommendations as positions with their evidence, and name
  what would falsify them &mdash; do not soften them into options, and do not defend one once
  the code disagrees. Also worth noticing: the decision came from asking what undo *is* (a
  record of this session, not game state), not from weighing mechanisms. Teach the
  "what kind of state is this?" question explicitly &mdash; it is the same move that settled
  deltas in 0002.
- 0004 also makes a recommendation rather than leaving the security gap open: check `Origin`
  on upgrade first (cheap, closes the drive-by case, is what RFC 6455 §10.2 is for), then a
  token for identity continuity. Deliberately did not hand over a token scheme &mdash; it
  interacts with the relay's join-by-code, which is undesigned, so it is better talked
  through. If the owner asks, the live sub-question is where the token travels: query string
  (lands in logs), `Sec-WebSocket-Protocol` (awkward but a real header), or a first message
  (leaves an unidentified window).
- The server thread ended with 0004. 0005 shipped 2026-11-23: *where state lives* &mdash; why
  `PendingEdits` is not in Zustand. Thesis: a store is a subscription, not storage, so the
  change rate of a value is the render rate of everything reading it. The strongest evidence
  turned out to be in the owner's own code: `sameTurns` and the kept-selection-array trick in
  `showView` are hand-written memoisation that exists *only* because those values are in the
  store, so the cost of membership is visible on the page. react.dev's "React does not touch
  the DOM if the rendering result is the same as last time" sharpened the claim from "it would
  be slow" to "the commit phase is empty by construction" &mdash; worth checking primary
  sources even when the conclusion was never in doubt.
- The interview answer 0005 is built to produce: `PendingEdits` : client store :: presence :
  `Doc`. One principle applied at both ends of the wire. This is the first lesson that closes
  a loop back to the server thread, and it landed naturally rather than being forced.
- 0006 shipped 2026-11-23: *smoothing what arrives late*. Two findings. (1) `spring.ts` is a
  complete implementation of the non-buffering smoothing strategy, written for physicality,
  with the network benefit incidental &mdash; the lesson's job was renaming, not teaching.
  (2) `CLAUDE.md`'s presence rule "drop outdated ones instead of queueing them" *forbids*
  entity interpolation, since interpolation is a queue. So the smoothing decision was already
  made in a line written about bandwidth. See learning record 0004 for the unifying thread
  ("latest state wins"), which is now the best single answer the series has produced.
- **The highest-leverage move with this owner**, found in 0006: take something they already
  built from graphics instinct and give it its networking name and literature. They trust the
  code; what they lack is the vocabulary and the trade-off. Look for more of these
  deliberately. Candidates: the fixed-step accumulator in `PawnLayer.update` (vs. network
  tick rate), and `hitTestUnits` picking against units as drawn (vs. server-side hit
  validation in shooters).
- 0006 section 06 derives a ~63 ms spring settle time from the `FOLLOW` constants against a
  50 ms presence interval, and is labelled an estimate per the repo's own convention. It
  contains a falsifiable prediction (10 Hz presence should visibly stop-start). If the owner
  ever measures it, update the lesson and say so.
- 0007 shipped 2026-11-23: *the shape of presence* &mdash; the first design lesson, and the
  last one the repo has enough written design to support. Centrepiece: **presence is the
  unsent prefix of an edit**, carrying `Vec<Placement>`, the same type a `place` command
  carries, which means `previewOf` / `PendingEdits` / `PawnLayer` already render it. Also: it
  must NOT use the `changed` doorbell (that would serialise a whole board per tick), and the
  vanishing-sender problem is already solved by `client()`'s single exit point, built earlier
  this session for undo &mdash; the lesson gets to collect that.
- **Checked a claim and was wrong about it**, worth remembering: I was about to argue
  "broadcast queues, watch does not". The tokio docs say otherwise &mdash; broadcast drops
  too, but a lagger resumes from the *oldest retained value*, so it replays stale frames. The
  real distinction is sequence-preserving vs. latest-only. Fetching the doc changed the
  argument, not just the citation. Second time this session that verifying improved a claim
  (the other was react.dev's "does not touch the DOM"). Keep doing it, and keep saying in the
  lesson which claims are unverified &mdash; 0007 flags `send_modify` and the borrow-guard
  pattern explicitly.
- **The series has caught up with the code.** 0007's Next section offers three directions
  rather than assuming one: build the 20-line `lifted` change; a lesson on why `PendingEdits`
  cannot cover spawns and deletions (the best remaining hole); or leave the repo for
  backpressure/heartbeats/long-haul WebSocket behaviour, which RESOURCES.md still lists as a
  gap and which 0007 sharpened into a named one (structural cleanup cannot see a half-open
  connection). Let the owner pick; do not assume the next lesson.
- Standing offers still unanswered: `docs/adr/0021`'s stale delta line; the token design as an
  ADR; the `InviteId`/`SessionId` split; and now moving CLAUDE.md's presence entry out of open
  questions into Decisions if 0007's design is accepted.
- Three live offers left open across 0004 and 0005, all declined-so-far rather than refused:
  `docs/adr/0021`'s stale delta line; the token design (talked through in conversation
  2026-11-23 but not written up as an ADR); and the `InviteId`/`SessionId` split, which is
  the concrete first step if identity gets built.
- 2026-11-24: **the owner wants to write code, not read it.** They asked where to start on
  the lift, I built the server half, and they stopped me and had it reverted, then asked for
  something to implement themselves. Lesson learned: when they say "let's build", the default
  is a brief and a feedback loop, not an implementation. Check which they want before writing
  code in their repo.
- 0008 shipped 2026-11-24: *build it: the presence channel* &mdash; the first exercise lesson.
  Six failing tests in `exercises/0001-presence-tests.rs` are the feedback loop; the lesson is
  seven tasks with hints behind `details.hint` (new reusable component in `lesson.css`). No
  worked solution exists anywhere in the workspace, deliberately &mdash; say so when asked.
  Scoped to held pieces, no cursors, because a drag has two events and so needs no throttle.
  Two corrections to 0007 recorded in it: the "twenty-line version" was only the drawing half,
  and the wire should carry the union of others' holdings rather than a map keyed by umpire,
  which keeps `UmpireId` out of the protocol entirely.
- **0008's tests verified 2026-11-24**, before the owner started: pasted into a throwaway copy
  of HEAD with a plain implementation, all six green and the full suite (92) green. The copy
  was deleted, so there is still no worked solution anywhere. If the owner fights a test now,
  suspect their reading of it before the test.
- Same check, two trap claims built and compiled. The edition-2024 `|(&id, _)|` snag is real
  ("cannot explicitly dereference within an implicitly-borrowing pattern"). Task 6's
  borrow-across-await trap was **misdescribed**: the one-expression send does not compile
  (`watch::Ref` is `!Send`, `on_upgrade` needs a `Send` future), rather than silently holding
  the lock for a slow client. Hint corrected in the lesson. The better teaching point came out
  of it: tokio's `RwLock` guards *are* `Send`, so `send_view`'s release-before-send is kept by
  structure alone, while here the compiler enforces the same rule.
- The exercise format worked out well for this codebase because `cargo test` is a real loop.
  The client has no test setup at all (no vitest), so a TypeScript exercise cannot have an
  automatic feedback loop without a dependency decision that is the owner's to make. Keep
  exercises on the Rust side until that changes, or accept two browser windows as the loop.
- The repository's own `GLOSSARY.md` holds domain language (board, piece, umpire). The
  workspace `GLOSSARY.md` holds networking language only. Keep them from drifting.
- 2026-11-24: **the owner asked for the input system** ("teach me more about the input action
  and gesture system for the threejs app"), the first request outside the network mission.
  Taught it as the mission's first hop (success test 1 starts at "an umpire's drag") without
  changing `MISSION.md`. Offered to widen the mission to the client's architecture; **not
  answered yet**. If they say yes, update `MISSION.md` and write a learning record for the
  change.
- 0009 shipped 2026-11-24: *every input is a lifetime*. Thesis: each input object (`Press`,
  `Gesture`, `KeyHold`, `Manipulation`) lives exactly as long as the physical input it stands
  for, and each long-lived reader owns a *slot* whose type says how many can be alive at once.
  It deliberately reuses LR-0003's sentence (undo lives as long as the session) as a warm-up,
  so the lifetime idea links the network and input threads. Primary source: Nystrom's State
  chapter, whose ducking-state `chargeTime_` maps onto `KeyHold`'s `held`.
- Graphics analogy used in 0009 and worth keeping: raw input is begin/end pairs with **no
  validation layer**, unlike an unended WebGPU render pass at `finish()`. So every guard in
  `ToolInput`/`KeyInput` exists to supply an end the browser does not promise.
- **Found while writing 0009, and handed over as the exercise rather than fixed:** `KeyInput`
  has no equivalent of `KeyState.ts:63`'s Cmd guard. Hold E, press Cmd, release E, release
  Cmd: the prediction is that the selection keeps turning until E is pressed again or the
  window blurs. Based on Mozilla bug 1299553 and the repo's own comment, **not reproduced**.
  The lesson leaves the fix (about three lines in `onKeyDown`, before `keymap.action` returns)
  to the owner, per the 2026-11-24 preference to write code themselves. If they report the
  unit stopped, the lesson's prediction is wrong; say so in the lesson.
- Caught and fixed in 0009's draft before shipping: I first claimed that the *order* of
  `this.press = null` inside `onPointerUp` was what kept the later `lostpointercapture` from
  cancelling. Wrong: that event fires after every `pointerup` handler finishes, so what matters
  is that `onPointerUp` empties the slot at all. Third time a claim improved by checking it.
- Second unverified claim in 0009 (section 04 note): whether Cmd+Tab mid-drag fires
  `pointercancel` on desktop. If it does, my defence of the blur-ends / pointer-loss-cancels
  asymmetry is weaker. The owner can test it in a minute.
- Planned input series: 0010 *meaning, not keys* (`Keymap`, `Modifier`, `code`, exact chords,
  press-time vs. release-time modifiers, `as const` / `satisfies` / derived `ActionId` as the
  TypeScript showcase; Nystrom's Command chapter). 0011 *many inputs, one edit*
  (`Manipulation`: totals not increments, recompute from the start pose each frame, scale as a
  log; the graphics-home-territory lesson). Then an exercise, such as the planned Cmd/Ctrl+A
  select-all as a press action, with the browser as the feedback loop since the client has no
  test runner.
- New cheat sheet: `reference/input-path.html`. Extend it with 0010 and 0011 rather than
  starting new ones.
- Fixed `assets/lesson.css`: the `details.hint` summary glyphs held raw control bytes (0x15,
  NUL) instead of the CSS escapes `\25B8\00a0`, so hints showed garbage and grep treated the
  file as binary. Also added `svg .darrow` / `.darrow-hot` for arrowheads on markers.
- 2026-11-26, after 0009: owner asked why tools and actions are plain objects in a list rather
  than classes. Their guess: easy to add, "identified by name only and can be triggered in any
  sort of way". The second half is the Command pattern's point, found unprompted. Missing: the
  static-vs-instantiated reason (stateless, one of each, context passed in per call), which
  ties straight back to 0009's Nystrom chapter. Answered in chat with three quiz questions;
  record a learning record once they answer.
- **Verified finding, 2026-11-26: `ActionId` and `ToolId` are `string`, not literal unions.**
  `const a: ActionId = "nope"` compiles under the project's own tsconfig (checked with a
  scratch tsconfig extending `client/tsconfig.json`, TS 6.0.3). Cause: `satisfies` checks the
  shape but does not stop the mutable property `id: "undo"` widening to `string`. Only the four
  `manipulateAction` ids survive, through the generic `Id`, and `"turnLeft" | ... | string` is
  `string`. Effects: typos and missing entries in `DEFAULT_BINDINGS` compile; `setTool("selct")`
  compiles and the left button silently does nothing. Both `id: "undo" as const` and
  `{...} as const satisfies PressAction` keep the literal and keep `context` contextually typed
  (verified). Handed to the owner as a decision, not fixed. CLAUDE.md's "from which `ActionId`
  ... derived" lines are aspirational until it is. This is now the natural centrepiece of 0010.
- 0010 shipped 2026-11-26: *meaning, not keys*. Two halves of one table: the keymap's runtime
  rules (three vocabularies; actions match exactly, modifiers as a subset, a hold ends by key
  alone; `code` vs. `key` with the AZERTY cost) and the compile-time hole (`ActionId` and
  `ToolId` are `string`). Section 04 is the expansion of the chat's question 2 the owner asked
  for: fresh vs. non-widening literals, the object-property rule, the three-condition
  inference rule, and the union collapse, each quoted from PR #10676 and each **compiled**
  under the project's tsconfig. Surprise worth keeping: unconstrained `<Id>` widens unless `Id`
  is returned at the top level, so `extends string` on `manipulateAction` is load-bearing.
- 0010's exercise is the fix, with `npm run typecheck` as the loop. All five steps were run on a
  throwaway copy of `client/` (deleted, plus a stray `/tmp/km.bak`): probe compiles before, fails
  after with the full union; the fix causes no other errors; typo and missing-entry messages and
  `setTool("selct")` all caught; the `true satisfies (string extends ActionId ? never : true)`
  guard fails on the unfixed code and passes `noUnusedLocals`. The answer to step 2 is in a hint,
  since the change itself is trivial; the learning is in sections 03 and 04.
- The owner did not answer the two quick checks on annotation vs. `satisfies`; they became
  0010's second warm-up question and quiz question 3.
- Baseline worth knowing: the real client typechecks clean (2026-11-26). Editor diagnostics at
  session start about `ToolInput.ts` importing `./MarqueeTool` were stale.
- 2026-11-28: the owner found 0010's design and type checking confusing (LR-0006) and asked to
  rebuild the keyboard action system from scratch on a branch, with a task list, after a survey
  of alternative designs. Survey given in chat, organised by four decisions: how a key reaches
  behaviour (hard-wired / event bus / command table), push vs. pull (Unity's own docs: polling
  "usually simpler", events for input "less frequent and directed to various different" objects;
  this repo already uses both: `KeyState` polls, `KeyInput` pushes), one table vs. contexts
  (Unreal mapping contexts with priority, VS Code `when` clauses), and how names are checked
  (Godot strings, Unity generated C# class, hand-written union, derived type). Pending the
  owner's answers on: build in the real app with the action files stubbed vs. a standalone page;
  worktree vs. committing the uncommitted host-game work first; scope (keyboard actions only).
  Note for building the branch: `Keymap`'s modifier half is used by `ToolInput`, `KeyState` and
  `coords.ts`, so only its action half can be stripped without breaking tools and the camera.
- 0011 shipped 2026-11-28: *build it: keyboard actions, from scratch*, the second exercise
  lesson. Branch `learn/keyboard-actions` (one commit, 792b9b5, not pushed; branched from
  `main` at e0e36fa after the owner pushed the hosting work) deletes `engine/actions/`, the
  action half of `Keymap` and `KeyInput`'s body, keeping `KeyInput`'s public shell
  (constructor, `update`, `dispose`) and `Keymap`'s modifier half. The client typechecks and
  bundles. The owner's uncommitted `.gitignore` change (now ignoring `.scratch/`) was left
  alone. `main` holds the reference answer, so the "no worked solution" rule does not apply to
  this one; the lesson says to look only after a task works.
- 0011 is 13 tasks in five stages, in the order the design was discovered: hard-wired (feel the
  tangle), actions as objects, the table (deliberately written with a subset match first so
  Ctrl+Shift+Z runs undo), exact match, `belongsToControl`, holds, guaranteed ends, the ramp
  and the factory, then names: a hand-written union first, derived union optional. Verified
  facts it rests on: StrictMode is on and the engine is created in a `useEffect` with
  `dispose` as cleanup, so a missing `removeEventListener` doubles every key in dev (react.dev
  quote); a derived `ActionId` with `id: ActionId` in the interfaces is circular (compiled:
  TS2456 and TS2502), which is *why* `main`'s interfaces say `string`; the timeline sends its
  own commands. New reusable asset: `assets/tasks.js` (checkboxes with progress in
  localStorage, try/catch wrapped) plus `.tasks` styles in `lesson.css`.
- Renumbered: "many inputs, one edit" is now 0012. 0010's Next section updated to point at
  0011 and say why it was added.
- When the owner comes back with a diff: review it without handing over the answer, and use
  each task's "Say why" as the questions. Their answers are the evidence for the next
  learning record.
- 2026-11-28, after 0011: the owner said "i am still missing a level of understanding here. can
  we start from all inputs in general and work our way up". Read as: 0009 to 0011 stood on the
  browser's event model without teaching it. New series, *input from the ground up*, framed as
  a six-stage pipeline (hardware/OS, browser, listeners, interpretation, meaning, effect), one
  layer per lesson: 0012 stages 1 to 3, 0013 the browser stage in depth (target, focus,
  capture and bubbling, default actions, why `KeyInput` is on window and `ToolInput` on the
  canvas, React's delegated `onClick`), 0014 interpretation, 0015 meaning and effect, then back
  to 0011's tasks. The "many inputs, one edit" lesson moves to after 0015.
- 0012 shipped 2026-11-28: *what arrives, and when*. Pipeline diagram; event as a change vs.
  state as the integral of changes (`KeyState` as the example, tying back to 0009's missed
  keyup); keyboard and pointer event fields; events arriving between frames (MDN
  run-to-completion, rAF "before the next repaint", Archibald's "rAF callbacks... happen as part
  of the render steps"); a table of every listener in the app, push or pull. Primary source:
  Archibald's "In The Loop" (YouTube cCOL7MC4Pl0, title confirmed by fetch). No warm-up from
  0011 on purpose: a new series for a learner who said they were lost, and recall of material
  that did not land is not spacing. Its Ask box asks where it clicked; use the answer to pace
  0013.
- Inventory facts for 0013, from grep: listeners on window are `KeyState`, `KeyInput`, the
  timeline dropdown (pointerdown, keydown for Escape) and `FileBar` (dragover, drop); on the
  canvas, `ToolInput`, `FlyController` (right button `=== 2`, wheel with `passive: false`,
  contextmenu) and three.js `MapControls`. React buttons use `onClick`. Nothing uses
  `getCoalescedEvents`.
- 0013 shipped 2026-11-28: *where an event goes*. Target (keys to focus, else body; pointers
  under the pointer or to the capture element), the route (capture opt-in, bubbling default;
  the page as a scene graph walked root to target and back), default actions and
  `preventDefault` vs. `stopPropagation` as independent switches, passive wheel listeners, and
  a table of why each listener sits where it does. Key fact it rests on: the canvas has no
  `tabindex`, so it can never be a key target; the window hears every key because keydown
  "can reach Document and Window" and nothing in the app calls `stopPropagation` (grep).
  The owner gave no feedback on 0012 beyond "next lesson"; still ask where it clicked.
- **Found while writing 0013, and fixed in 0011:** task 7's check (Tab to a toolbar button,
  press Enter) cannot work in the desktop app on macOS, because WebKit does not make buttons
  focusable by default (MDN on `activeElement`; Tauri uses WKWebView on macOS). The task now
  says to run that check in Chrome via `npm run server` plus `npm run dev`. Also caught: a
  `.note` sidenote nested inside a task would be absolutely positioned against the page and
  pile up at the top. Notes must be direct children of `.page`; inside tasks, use a
  `k-label` "Note" paragraph instead.
- Offered in 0013's Ask box: a few console lines that log every listener an event passes. Not
  written yet. If asked: `monitorEvents` is Chrome-devtools-only; a portable version adds
  capture and bubble listeners for `keydown` on window, document and body and logs
  `event.eventPhase` and `currentTarget`. Test it before handing it over.
- The cheat sheet `reference/input-path.html` now opens with the browser layer.
- 0014 shipped 2026-11-28: *from events to facts*. An interpreter is memory plus a rule (lexer
  analogy; click slop as a stick dead zone). Three interpreters: click or drag (`ToolInput`,
  state diagram), a held key (`KeyInput`, the push/pull bridge), and what Shift means
  (`Keymap`, stateless because every event carries the flags, hence `PressPoint` and the
  press-vs-release readings deferred from 0010). Section 06 proves the layering by search: no
  tool, gesture or action mentions a browser event type.
- New reusable asset: `assets/event-lab.js` plus `.event-lab` styles, a focusable pad with a raw
  events log and a facts log, adjustable slop, a press ring, holds and blur. Verified with
  synthetic events in headless Chrome (harness in the scratchpad): click with no fact from the
  trailing `lostpointercapture`, Shift-drag reporting different meanings at press and release,
  cancel on a lost press, repeats merged, blur ending a hold. Gotcha: it builds on
  `DOMContentLoaded`, so any script that pokes it must run after that. Its step 7 lets the owner
  test 0009's macOS Cmd prediction on raw events.
- The owner said "start again" mid-build. Asked rather than guessed: they meant carry on.
- **Safety fix in 0011, task 9:** its experiment said "hold Q, press Cmd". In the desktop app
  Cmd+Q quits, and auto-repeat with Cmd held could fire it. Now uses a temporary second
  binding, `KeyE`, removed again before task 10 gives E to turning right. The 0014 lab warns the
  same way. Use E for every Cmd experiment from now on.
- Hedged in 0014: a held letter key on macOS may not auto-repeat at all if the accent popup is
  enabled. Not verified either way; the lab shows the owner which.
- 2026-11-29: the owner asked "what is the point of toolinput when there is keyinput". Their model
  had "input" as one job split across two classes for no reason. Answered in chat with a
  comparison table; the crux is who picks the behaviour: a key picks its own verb through the
  bindings table, while the left button's verb is picked by the current tool in the store
  (`ToolInput.ts:56-59`), so `ToolInput` hands position and click-or-drag to the active tool.
  Also: different targets (window for keys because the canvas cannot focus; canvas for
  pointers), position vs. none, many holds vs. one press. Mentioned the real alternative
  (mouse buttons in the bindings table, as Godot's actions group any InputEvents) and why this
  app did not take it. Two check questions asked: a drag-to-measure feature (a new Tool with a
  gesture; `ToolInput` unchanged) and Delete (a new press action plus a binding; `KeyInput`
  unchanged). Record their answers. **Make "the key picks its verb; the toolbar picks the left
  button's verb" a load-bearing sentence in 0015.**
- 2026-11-29: the owner asked how keys could map to several actions in different contexts, such
  as a tool overriding a key. Good design instinct, unprompted (the contexts decision from the
  survey). Answered in chat: today `Keymap.action` returns the first match, so a shared key
  silently shadows the later action. Recommended a declarative `scope?: ToolId` on actions, with
  the active tool's scope beating global (Unreal mapping-context priority), `Keymap.matching`
  returning all matches, `EditorContext.tool()`, and a computed conflict check (same scope plus
  same binding is a bug; different scope is an override). Data rather than `when(context)`
  functions, so a settings menu can show it and conflicts are computable. Rules out
  user-written context rules (VS Code style). Holds survive a tool switch because ends are
  matched by code. **The real catch, worth a lesson later:** `KeyState` is a second, independent
  owner of W/A/S/D/R/F, so an action cannot override a camera key without moving camera movement
  into the action table. No current binding collides. Offered as an optional task 14 in 0011;
  pending the owner's answer.
