# Lua scripting for umpires (future goal)

Status: needs-triage

## Goal

Umpires write Lua to customise rules: actions run on a selection (resolve fire, roll morale),
end-of-turn processing, and later visibility rules. Not needed soon, and a first version can
be small, such as actions only.

It comes after step 4 of the order of work at the earliest, since it needs edit commands,
umpire identity (issue 03) and the filtering step (issue 02).

## Planned runtime

Luau through the `mlua` crate, with its sandbox, a memory cap and a time limit. Luau is C++,
so reconsider (Rhai and Starlark are pure Rust) if the server ever has to compile to
WebAssembly.

## Keeping it cheap to add

The first, third and fifth points bind code written today, and are kept short in `CLAUDE.md`
under Architecture rules.

- Scripts run only on the server, never in player clients. Only umpires can upload or trigger
  them.
- A script run is one edit: run it on a copy of the live board, then pass the result to
  `Doc::edit`. A failing script changes nothing, and undo needs no script support. Keep
  `Doc::edit` accepting any board change; do not narrow it to a fixed set of edit types when
  commands are added.
- Scripts change units only through an API. `spawn` assigns ids; scripts never set `id` or
  `nextId`. Check the board after each run (unique ids, finite numbers).
- Rule data such as strength or morale goes in a per-unit property map (`props`: names to
  numbers, text or booleans), and undo merges it per key. This changes `Unit` on both sides
  and the save format, so add it before save files have to stay loadable.
- Keep per-side filtering in one server function, so a visibility script can replace it.
  Filtering may need to hide properties, not only units.
- Script source is stored in the save. Dice rolls come from the server and are logged for
  umpires.
- Scripts declare their actions and properties as data, and the React client renders them.
  Scripts never draw UI.
- A script holds the document lock while it runs, so its time limit must be short.
