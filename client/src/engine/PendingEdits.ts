import type { Unit } from "../model";
import type { PendingPawn } from "../net/CommandChannel";
import type { Placement } from "../protocol";

/**
 * The placements a command asks for, as edits to draw until the server answers. Only the
 * fields a placement carries are copied, so the rest of each unit is drawn as it is.
 */
export function previewOf(
  units: readonly Placement[],
): Map<number, PendingPawn> {
  return new Map(
    units.map(({ id, pos, rot, scale }) => {
      const edit: PendingPawn = {};
      if (pos !== undefined) edit.pos = pos;
      if (rot !== undefined) edit.rot = rot;
      if (scale !== undefined) edit.scale = scale;
      return [id, edit];
    }),
  );
}

/**
 * The edits of a gesture still running, which nothing has been sent for yet. Once its command
 * is sent, the command channel draws its edits until the server has dealt with it.
 */
export class PendingEdits {
  private held: ReadonlyMap<number, PendingPawn> = new Map();

  /** Show these edits for the gesture. Each carries only what it changes. */
  hold(edits: ReadonlyMap<number, PendingPawn>) {
    this.held = edits;
  }

  /** Stop showing the gesture's edits: it is over. */
  discard() {
    this.held = new Map();
  }

  /** These units with the held edits drawn on them. The same array comes back when none are. */
  applyTo(units: readonly Unit[]): readonly Unit[] {
    if (this.held.size === 0) return units;
    return units.map((unit) => {
      const held = this.held.get(unit.id);
      return held ? { ...unit, ...held } : unit;
    });
  }
}
