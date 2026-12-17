# Visibility rules: what each side sees

Status: needs-triage

## Question

How does the umpire decide what each side sees: manually per unit, by per-side ownership, by
line of sight? Not designed yet.

## Constraints

- Filtering happens on the server (Architecture rules in `CLAUDE.md`): a player's client never
  receives data for units it may not see.
- Keep per-side filtering in one server function, so a Lua visibility script (issue 06) can
  replace it. Filtering may need to hide unit properties, not only units.
