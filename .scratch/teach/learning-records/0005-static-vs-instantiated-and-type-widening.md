# Tools and actions are static states; annotation vs `satisfies` is new ground

2026-11-26, the first evidence from the input thread. The owner asked why tools and actions
are plain objects in a list rather than classes, guessed "identified by name only and can be
triggered in any sort of way" (the Command pattern's point, unprompted), then answered three
quiz questions.

**What landed.** The lifetime half of lesson 0009: "MoveDrag is instantiated whenever a user
tries to move a unit. There is only one select tool so a plain object works." Correct on
count and lifetime. **What did not, yet:** *why* a drag needs a fresh instance, which is
because it carries data for that one drag (`origin`, `input`). Count is a consequence of state,
not the reason. A singleton class would also give one select tool. Re-ask this in 0010's
warm-up as "what does `MoveDrag` hold that `selectTool` does not?"

**Partial:** named the `manipulateAction` ids as the only literal ones, but not the mechanism
(the generic `Id` parameter, whose properties do not widen).

**Gap:** did not know why `const x: PressAction = { id: "undo" as const, … }` loses the
literal. Annotation versus `satisfies` versus `as const` is new material, not review. 0010
must teach it from the ground up, and the C++ upcast analogy (a derived object seen through a
base reference) was used in chat, so build on it rather than replacing it.

**Implications.** 0010's planned TypeScript section is now its centre: the derived `ActionId`
that collapsed to `string` (see NOTES, 2026-11-26) is the worked example, and the owner has a
real fix waiting on understanding it. Related: [[0004-latest-state-wins-is-the-spine]] for the
habit of tying a rule back to an earlier lesson.
