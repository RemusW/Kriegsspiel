# Lesson 0010 overshot; build the design before typing it

2026-11-28. After lesson 0010 the owner said: "i am not really understanding the design here.
the typechecking is confusing to me", and asked to implement the keyboard action system from
scratch on a branch, from a task list, after first hearing what other designs exist.

**What went wrong.** 0010 put two separate things in one lesson: a runtime design (keys to
meanings through a data table, exact vs. subset matching) and a compile-time trick (deriving
`ActionId` from the list, and the widening rules that broke it). The second depends on the
first being solid, and it was not yet. The type material was also new ground (LR-0005 had
already flagged annotation vs. `satisfies` as unfamiliar), so the lesson stacked two unknowns.

**Implications.**
- Separate runtime design from type-level guarantees. Teach the runtime design by building it
  with plain `string` ids, and add type checking only at the end, and in two steps: first a
  hand-written union (easy to read, one more list to keep in sync), then optionally the derived
  type (no second list, but needs literals to survive).
- This owner learns designs by building them, consistent with the 2026-11-24 note ("wants to
  write code, not read it"). Reading-heavy lessons on code they did not write land less well
  than a task list with a working app after every step.
- Before building, they asked for the alternatives. That is the senior-engineer instinct the
  mission wants: compare designs before adopting one. Answer such requests with the decisions
  every design makes (dispatch, push vs. pull, contexts, name checking) rather than a flat
  list, so the comparison transfers.

Related: [[0005-static-vs-instantiated-and-type-widening]].
