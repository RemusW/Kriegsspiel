import type { EditorContext } from "../EditorContext";
import type { Keymap } from "./Keymap";

/**
 * The window's one owner of keys that ask for something: undo, stepping through turns,
 * turning and resizing the selection. `KeyState` is the other keyboard reader, and only
 * tracks which keys are held, for the camera.
 *
 * The engine constructs one, calls `update` every frame and `dispose` when it is torn down.
 * Everything else here is yours to build.
 */
export class KeyInput {
  constructor(
    readonly keymap: Keymap,
    readonly context: EditorContext,
  ) {}

  /** Called once a frame, with the seconds since the last frame. */
  update(_dt: number) {}

  dispose() {}
}
