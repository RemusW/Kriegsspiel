# The two dispatch models landed: the key picks its verb, the toolbar picks the button's

2026-11-29, after lessons 0012 to 0014 and a chat answer to "what is the point of toolinput when
there is keyinput". Asked where two new features would plug in, the owner answered both
correctly in shape, unprompted by code:

- Drag to measure: "toolinput. it will satisfy the Tool interface."
- Delete: "keymap that maps delete key to delete action. when delete is pressed, it goes through
  keyinput and finds the keymapping then fires the action."

**What this shows.** The bottom-up series did what the top-down lessons (0009 to 0011) did not:
the owner can now place a feature in the right pipeline and name the dispatch path. Compare
LR-0006, where the same material was "confusing".

**Still imprecise, and corrected in chat:**
- Called the new tool a class. Tools are plain objects in `TOOLS`; the *gesture* a tool begins
  is the class, because it holds per-drag state. Same gap as LR-0005 (count vs. state as the
  reason for instances). Third time it has come up; make it a warm-up question in 0015.
- Said "keymap that maps": the mapping is data (`DEFAULT_BINDINGS`), and neither `Keymap` nor
  `KeyInput` changes. Worth one check question.
- Did not say whether the interpreters change. They do not, and that was the point of the
  question: extension by adding to `TOOLS` / `ACTIONS` (named in chat as the open-closed
  principle).

**Implications.** 0015 can assume the dispatch model and spend its time on stages 5 and 6.
Delete makes a good worked example there, because it is the first feature where the input side
is trivial and the effect side (a new server command; none removes units today) is the real
work. It also fits the mission's original network thread. Mac's delete key is code `Backspace`,
so it needs two bindings.

Related: [[0005-static-vs-instantiated-and-type-widening]], [[0006-0010-overshot-build-before-types]].
