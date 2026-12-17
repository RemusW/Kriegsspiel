import type { Unit } from "../model";
import type { Placement } from "../protocol";
import type { TablePoint } from "./coords";

/** The fields of one unit this client is showing as already changed. */
export interface PendingPawn {
  pos?: TablePoint;
  rot?: number;
  scale?: number;
}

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
 * The difference between the board the server sent and what is on screen: the edits this
 * client has asked for and not yet seen in a board.
 */
export class PendingEdits {
  private held = new Map<number, PendingPawn>();
  private sent = new Map<number, PendingPawn>();

  /** Show these edits for a gesture that is still running. Each carries only what it changes. */
  hold(edits: Map<number, PendingPawn>) {
    this.held = new Map(edits);
  }

  /** The gesture is over and its command was sent: its edits stand until the next board. */
  release() {
    for (const [id, edit] of this.held) {
      this.sent.set(id, { ...this.sent.get(id), ...edit });
    }
    this.held.clear();
  }

  /** Stop showing the gesture's edits now, because no command was sent. */
  discard() {
    this.held.clear();
  }

  /**
   * A board arrived. The socket keeps order, so it answers every command sent before it,
   * whether that command was applied, refused or clamped.
   */
  settle() {
    this.sent.clear();
  }

  /** These units as they are drawn. The same array comes back when nothing is pending. */
  applyTo(units: readonly Unit[]): readonly Unit[] {
    if (this.held.size === 0 && this.sent.size === 0) return units;
    return units.map((unit) => {
      const sent = this.sent.get(unit.id);
      const held = this.held.get(unit.id);
      if (!sent && !held) return unit;
      return { ...unit, ...sent, ...held };
    });
  }
}
