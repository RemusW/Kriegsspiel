//! Applying an umpire's command to the document: the checks that decide whether it is
//! applied or refused, and what it changes.
//!
//! This is an `impl Doc` block of its own. Being a child of `model`, it can use `Doc`'s
//! private edit, undo and turn methods, which nothing outside `model` can: from outside,
//! the board, the turns and each umpire's view change only through [`Doc::apply`].

use std::fmt;

use crate::{
    assets::{AssetId, AssetStore},
    protocol::{ClientMessage, Placement},
};

use super::{Board, Doc, Step, UmpireId};

/// The smallest and largest `Pawn::scale` a command may set.
const MIN_SCALE: f32 = 0.25;
const MAX_SCALE: f32 = 4.0;

/// What a command did to the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum Outcome {
    /// It changed the live board or the turn list, which are part of every umpire's view.
    Changed,
    /// It changed only which turn this umpire is looking at.
    ViewChanged,
    /// It was refused and changed nothing.
    Refused(Refusal),
    /// There was nothing to do: an undo or redo with an empty history.
    Unchanged,
}

/// Why a command was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A position or rotation that is not finite, or a scale outside the allowed range.
    InvalidValue,
    /// None of the units or maps it names are on the live board.
    NotOnBoard,
    /// It names an image that was never uploaded.
    UnknownImage,
    /// The umpire is viewing a recorded turn, which is read-only.
    ViewingTurn,
    /// A restore, while the umpire is not viewing a turn.
    NotViewingTurn,
    /// The turn asked for does not exist.
    NoSuchTurn,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Refusal::InvalidValue => "a value is not finite or out of range",
            Refusal::NotOnBoard => "nothing it names is on the live board",
            Refusal::UnknownImage => "it names an image that was never uploaded",
            Refusal::ViewingTurn => "the umpire is viewing a recorded turn",
            Refusal::NotViewingTurn => "the umpire is not viewing a turn",
            Refusal::NoSuchTurn => "there is no such turn",
        })
    }
}

impl Doc {
    /// Apply one umpire's command, or refuse it whole. `assets` is read-only: a command may
    /// only name an image that has already been uploaded. `now` (milliseconds since the Unix
    /// epoch) stamps a recorded turn.
    pub fn apply(
        &mut self,
        umpire: UmpireId,
        message: ClientMessage,
        assets: &AssetStore,
        now: u64,
    ) -> Outcome {
        match message {
            ClientMessage::Spawn { kind, side, pos } => {
                if !finite(&pos) {
                    return Outcome::Refused(Refusal::InvalidValue);
                }
                edited(self.edit(umpire, |board| {
                    board.spawn(kind, side, pos);
                }))
            }
            ClientMessage::Place { units } => {
                if !units.iter().all(valid_placement) {
                    return Outcome::Refused(Refusal::InvalidValue);
                }
                if !any_unit_on(&self.board, units.iter().map(|p| p.id)) {
                    return Outcome::Refused(Refusal::NotOnBoard);
                }
                edited(self.edit(umpire, |board| {
                    for p in &units {
                        if let Some(unit) = board.unit_mut(p.id) {
                            let pawn = &mut unit.pawn;
                            pawn.pos = p.pos.unwrap_or(pawn.pos);
                            pawn.rot = p.rot.unwrap_or(pawn.rot);
                            pawn.scale = p.scale.unwrap_or(pawn.scale);
                        }
                    }
                }))
            }
            // Each umpire has their own history, so an undo needs no checking: it can only take
            // back something this umpire did.
            ClientMessage::Undo => stepped(self.undo(umpire)),
            ClientMessage::Redo => stepped(self.redo(umpire)),
            ClientMessage::RecordTurn => {
                // The board that would be recorded is not the one this umpire is looking at.
                if self.viewing(umpire).is_some() {
                    return Outcome::Refused(Refusal::ViewingTurn);
                }
                self.record_turn(now);
                Outcome::Changed
            }
            // Even a step that goes nowhere is a view change: the umpire's client is showing
            // a timeline and must be told what it is really looking at.
            ClientMessage::StepTurn { forward } => {
                self.step_turn(umpire, forward);
                Outcome::ViewChanged
            }
            ClientMessage::ViewTurn { turn } => {
                if self.view_turn(umpire, turn) {
                    Outcome::ViewChanged
                } else {
                    Outcome::Refused(Refusal::NoSuchTurn)
                }
            }
            ClientMessage::RestoreTurn => {
                // Restoring leaves the turn view first, so the edit itself cannot be refused.
                if self.restore_viewed_turn(umpire) {
                    Outcome::Changed
                } else {
                    Outcome::Refused(Refusal::NotViewingTurn)
                }
            }
            ClientMessage::AddMap { asset } => {
                // The image's own size decides the map's shape.
                let Some(image) = assets.get(&asset) else {
                    return Outcome::Refused(Refusal::UnknownImage);
                };
                let pixels = (image.width, image.height);
                edited(self.edit(umpire, |board| {
                    board.add_map(asset, pixels);
                }))
            }
            ClientMessage::RemoveMaps { maps } => {
                if !any_map_on(&self.board, &maps) {
                    return Outcome::Refused(Refusal::NotOnBoard);
                }
                edited(self.edit(umpire, |board| board.remove_maps(&maps)))
            }
            ClientMessage::SetUnitImage { units, asset } => {
                if !known_image(assets, &asset) {
                    return Outcome::Refused(Refusal::UnknownImage);
                }
                if !any_unit_on(&self.board, units.iter().copied()) {
                    return Outcome::Refused(Refusal::NotOnBoard);
                }
                edited(self.edit(umpire, |board| {
                    for id in &units {
                        if let Some(unit) = board.unit_mut(*id) {
                            unit.pawn.image = asset.clone();
                        }
                    }
                }))
            }
        }
    }
}

/// `Doc::edit` refuses only while the umpire is viewing a recorded turn.
fn edited(applied: bool) -> Outcome {
    if applied {
        Outcome::Changed
    } else {
        Outcome::Refused(Refusal::ViewingTurn)
    }
}

fn stepped(step: Step) -> Outcome {
    match step {
        Step::Empty => Outcome::Unchanged,
        Step::ReadOnly => Outcome::Refused(Refusal::ViewingTurn),
        Step::Applied | Step::Partial => Outcome::Changed,
    }
}

/// A number too large for f32, such as 1e39, arrives as infinity.
fn finite(pos: &[f32; 2]) -> bool {
    pos.iter().all(|v| v.is_finite())
}

/// Every value is finite, and the scale is within the allowed range.
fn valid_placement(p: &Placement) -> bool {
    let pos_ok = p.pos.as_ref().is_none_or(finite);
    let rot_ok = p.rot.is_none_or(f32::is_finite);
    // NaN fails the range check too.
    let scale_ok = p.scale.is_none_or(|s| (MIN_SCALE..=MAX_SCALE).contains(&s));
    pos_ok && rot_ok && scale_ok
}

/// Whether any of these units is still on the live board. Another umpire may have removed
/// them mid-drag: the rest still change, but with nothing left to change the command is
/// refused rather than counted as a change for everyone.
fn any_unit_on(board: &Board, ids: impl IntoIterator<Item = u64>) -> bool {
    ids.into_iter()
        .any(|id| board.pawns.iter().any(|unit| unit.id == id))
}

/// Whether any of these maps is still on the live board, for the same reason as units.
fn any_map_on(board: &Board, ids: &[u64]) -> bool {
    board.maps.iter().any(|map| ids.contains(&map.id))
}

/// Whether an image a command names can be used: either it is already in the store, or the
/// command is clearing the image. A board that named an image the store does not hold would
/// save to a file that could not be loaded back.
fn known_image(assets: &AssetStore, asset: &Option<AssetId>) -> bool {
    asset.as_ref().is_none_or(|id| assets.contains(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        assets::test_png,
        model::{Side, UnitKind},
    };

    /// Apply a command with no images in the store, at time 0.
    fn apply(doc: &mut Doc, umpire: UmpireId, message: ClientMessage) -> Outcome {
        doc.apply(umpire, message, &AssetStore::default(), 0)
    }

    fn spawn_at(pos: [f32; 2]) -> ClientMessage {
        ClientMessage::Spawn {
            kind: UnitKind::Infantry,
            side: Side::Blue,
            pos,
        }
    }

    fn place(units: &[Placement]) -> ClientMessage {
        ClientMessage::Place {
            units: units.to_vec(),
        }
    }

    fn move_to(moves: &[(u64, [f32; 2])]) -> ClientMessage {
        let units: Vec<_> = moves
            .iter()
            .map(|&(id, pos)| Placement {
                id,
                pos: Some(pos),
                ..Placement::default()
            })
            .collect();
        place(&units)
    }

    /// A board with an infantry unit at the origin and a cavalry unit at [1, 1].
    fn two_units() -> Doc {
        let mut board = Board::default();
        board.spawn(UnitKind::Infantry, Side::Blue, [0.0, 0.0]);
        board.spawn(UnitKind::Cavalry, Side::Red, [1.0, 1.0]);
        Doc::new(board, Vec::new())
    }

    /// `two_units`, with the live board recorded as turn 0 and umpire 0 viewing it.
    fn viewing_a_turn() -> Doc {
        let mut doc = two_units();
        let _ = apply(&mut doc, 0, ClientMessage::RecordTurn);
        let _ = apply(&mut doc, 0, ClientMessage::ViewTurn { turn: Some(0) });
        doc
    }

    #[test]
    fn spawn_adds_one_undoable_unit() {
        let mut doc = Doc::default();
        assert_eq!(apply(&mut doc, 0, spawn_at([3.0, -4.0])), Outcome::Changed);
        assert_eq!(doc.board().pawns.len(), 1);
        assert_eq!(doc.board().pawns[0].pawn.pos, [3.0, -4.0]);
        assert_eq!(apply(&mut doc, 0, ClientMessage::Undo), Outcome::Changed);
        assert!(doc.board().pawns.is_empty());
    }

    #[test]
    fn spawn_rejects_non_finite_positions() {
        let mut doc = Doc::default();
        assert_eq!(
            apply(&mut doc, 0, spawn_at([f32::INFINITY, 0.0])),
            Outcome::Refused(Refusal::InvalidValue)
        );
        assert!(doc.board().pawns.is_empty());
    }

    #[test]
    fn move_places_every_unit_in_one_undo_step() {
        let mut doc = two_units();
        let outcome = apply(&mut doc, 0, move_to(&[(0, [5.0, 6.0]), (1, [-2.0, 3.0])]));
        assert_eq!(outcome, Outcome::Changed);
        assert_eq!(doc.board().pawns[0].pawn.pos, [5.0, 6.0]);
        assert_eq!(doc.board().pawns[1].pawn.pos, [-2.0, 3.0]);

        // One drag is one undo step, however many units it moved.
        assert_eq!(apply(&mut doc, 0, ClientMessage::Undo), Outcome::Changed);
        assert_eq!(doc.board().pawns[0].pawn.pos, [0.0, 0.0]);
        assert_eq!(doc.board().pawns[1].pawn.pos, [1.0, 1.0]);
    }

    #[test]
    fn move_skips_ids_that_left_the_board() {
        let mut doc = two_units();
        let outcome = apply(&mut doc, 0, move_to(&[(1, [4.0, 4.0]), (99, [7.0, 7.0])]));
        assert_eq!(outcome, Outcome::Changed);
        assert_eq!(doc.board().pawns.len(), 2);
        assert_eq!(doc.board().pawns[1].pawn.pos, [4.0, 4.0]);
    }

    #[test]
    fn move_of_unknown_ids_only_is_refused() {
        let mut doc = two_units();
        assert_eq!(
            apply(&mut doc, 0, move_to(&[(99, [7.0, 7.0])])),
            Outcome::Refused(Refusal::NotOnBoard)
        );
        assert_eq!(doc.board().pawns[0].pawn.pos, [0.0, 0.0]);
    }

    #[test]
    fn move_rejects_non_finite_positions() {
        let mut doc = two_units();
        let outcome = apply(
            &mut doc,
            0,
            move_to(&[(0, [3.0, 3.0]), (1, [f32::NAN, 0.0])]),
        );
        assert_eq!(outcome, Outcome::Refused(Refusal::InvalidValue));
        // The whole command is refused, so the valid part is not applied either.
        assert_eq!(doc.board().pawns[0].pawn.pos, [0.0, 0.0]);
    }

    #[test]
    fn an_edit_while_viewing_a_turn_is_refused() {
        let mut doc = viewing_a_turn();
        assert_eq!(
            apply(&mut doc, 0, move_to(&[(0, [9.0, 9.0])])),
            Outcome::Refused(Refusal::ViewingTurn)
        );
        assert_eq!(doc.board().pawns[0].pawn.pos, [0.0, 0.0]);
    }

    #[test]
    fn place_sets_only_the_fields_it_carries() {
        let mut doc = two_units();
        let turn = Placement {
            id: 0,
            pos: Some([2.0, 3.0]),
            rot: Some(0.5),
            ..Placement::default()
        };
        let grow = Placement {
            id: 1,
            scale: Some(2.0),
            ..Placement::default()
        };
        assert_eq!(apply(&mut doc, 0, place(&[turn, grow])), Outcome::Changed);

        let [a, b] = [&doc.board().pawns[0].pawn, &doc.board().pawns[1].pawn];
        assert_eq!((a.pos, a.rot, a.scale), ([2.0, 3.0], 0.5, 1.0));
        assert_eq!((b.pos, b.rot, b.scale), ([1.0, 1.0], 0.0, 2.0));

        // Rotating a formation moves and turns its units in one undo step.
        assert_eq!(apply(&mut doc, 0, ClientMessage::Undo), Outcome::Changed);
        let [a, b] = [&doc.board().pawns[0].pawn, &doc.board().pawns[1].pawn];
        assert_eq!((a.pos, a.rot), ([0.0, 0.0], 0.0));
        assert_eq!(b.scale, 1.0);
    }

    #[test]
    fn place_rejects_bad_rotations_and_scales() {
        let bad = [
            Placement {
                id: 0,
                rot: Some(f32::INFINITY),
                ..Placement::default()
            },
            Placement {
                id: 0,
                scale: Some(f32::NAN),
                ..Placement::default()
            },
            Placement {
                id: 0,
                scale: Some(0.0),
                ..Placement::default()
            },
            Placement {
                id: 0,
                scale: Some(MAX_SCALE * 2.0),
                ..Placement::default()
            },
        ];
        for p in bad {
            let mut doc = two_units();
            assert_eq!(
                apply(&mut doc, 0, place(&[p])),
                Outcome::Refused(Refusal::InvalidValue),
                "{p:?}"
            );
            assert_eq!(doc.board().pawns[0].pawn.rot, 0.0);
            assert_eq!(doc.board().pawns[0].pawn.scale, 1.0);
        }
    }

    #[test]
    fn undo_takes_back_the_last_move_and_redo_puts_it_back() {
        let mut doc = two_units();
        let _ = apply(&mut doc, 0, move_to(&[(0, [5.0, 6.0])]));

        assert_eq!(apply(&mut doc, 0, ClientMessage::Undo), Outcome::Changed);
        assert_eq!(doc.board().pawns[0].pawn.pos, [0.0, 0.0]);
        assert_eq!(apply(&mut doc, 0, ClientMessage::Redo), Outcome::Changed);
        assert_eq!(doc.board().pawns[0].pawn.pos, [5.0, 6.0]);
    }

    #[test]
    fn undo_only_takes_back_the_senders_own_edits() {
        let mut doc = two_units();
        let _ = apply(&mut doc, 0, move_to(&[(0, [5.0, 6.0])]));
        let _ = apply(&mut doc, 1, move_to(&[(1, [7.0, 8.0])]));

        // Umpire 1 undoing leaves umpire 0's move where it is.
        assert_eq!(apply(&mut doc, 1, ClientMessage::Undo), Outcome::Changed);
        assert_eq!(doc.board().pawns[0].pawn.pos, [5.0, 6.0]);
        assert_eq!(doc.board().pawns[1].pawn.pos, [1.0, 1.0]);
    }

    #[test]
    fn an_undo_another_umpire_overtook_still_counts_as_a_change() {
        let mut doc = two_units();
        let _ = apply(&mut doc, 0, move_to(&[(0, [5.0, 6.0])]));
        let _ = apply(&mut doc, 1, move_to(&[(0, [7.0, 8.0])]));

        // Umpire 1 has moved the unit since, so umpire 0's undo skips it. It is still a
        // change, not a refusal: an undo that is partly skipped can still change the board.
        assert_eq!(apply(&mut doc, 0, ClientMessage::Undo), Outcome::Changed);
        assert_eq!(doc.board().pawns[0].pawn.pos, [7.0, 8.0]);
    }

    #[test]
    fn an_edit_that_changes_nothing_is_still_a_change() {
        let mut doc = two_units();
        // Telling it apart would mean comparing boards; answering everyone costs a snapshot.
        assert_eq!(
            apply(&mut doc, 0, move_to(&[(0, [0.0, 0.0])])),
            Outcome::Changed
        );
        // But it leaves nothing to undo.
        assert_eq!(apply(&mut doc, 0, ClientMessage::Undo), Outcome::Unchanged);
    }

    #[test]
    fn undo_with_nothing_to_take_back_is_not_a_refusal() {
        let mut doc = two_units();
        assert_eq!(apply(&mut doc, 0, ClientMessage::Undo), Outcome::Unchanged);
        assert_eq!(apply(&mut doc, 0, ClientMessage::Redo), Outcome::Unchanged);
    }

    #[test]
    fn a_new_edit_drops_what_was_undone() {
        let mut doc = two_units();
        let _ = apply(&mut doc, 0, move_to(&[(0, [5.0, 6.0])]));
        let _ = apply(&mut doc, 0, ClientMessage::Undo);
        let _ = apply(&mut doc, 0, move_to(&[(0, [1.0, 2.0])]));

        assert_eq!(apply(&mut doc, 0, ClientMessage::Redo), Outcome::Unchanged);
        assert_eq!(doc.board().pawns[0].pawn.pos, [1.0, 2.0]);
    }

    #[test]
    fn undo_while_viewing_a_turn_is_refused() {
        let mut doc = two_units();
        let _ = apply(&mut doc, 0, move_to(&[(0, [5.0, 6.0])]));
        let _ = apply(&mut doc, 0, ClientMessage::RecordTurn);
        let _ = apply(&mut doc, 0, ClientMessage::StepTurn { forward: false });

        assert_eq!(
            apply(&mut doc, 0, ClientMessage::Undo),
            Outcome::Refused(Refusal::ViewingTurn)
        );
        assert_eq!(doc.board().pawns[0].pawn.pos, [5.0, 6.0]);
    }

    #[test]
    fn recording_a_turn_stamps_it_with_the_time_given() {
        let mut doc = two_units();
        let now = 1_700_000_000_000;
        assert_eq!(
            doc.apply(0, ClientMessage::RecordTurn, &AssetStore::default(), now),
            Outcome::Changed
        );
        assert_eq!(doc.turns().len(), 1);
        assert_eq!(doc.turns()[0].board.pawns.len(), 2);
        assert_eq!(doc.turns()[0].recorded_at, now);

        // The recorded turn is a copy: later edits leave it alone.
        let _ = apply(&mut doc, 0, move_to(&[(0, [9.0, 9.0])]));
        assert_eq!(doc.turns()[0].board.pawns[0].pawn.pos, [0.0, 0.0]);
    }

    #[test]
    fn recording_while_viewing_a_turn_is_refused() {
        let mut doc = viewing_a_turn();
        assert_eq!(
            apply(&mut doc, 0, ClientMessage::RecordTurn),
            Outcome::Refused(Refusal::ViewingTurn)
        );
        assert_eq!(doc.turns().len(), 1);
    }

    #[test]
    fn stepping_turns_changes_only_the_senders_view() {
        let mut doc = two_units();
        let _ = apply(&mut doc, 0, ClientMessage::RecordTurn);
        let _ = apply(&mut doc, 0, move_to(&[(0, [5.0, 5.0])]));

        // Back from the live board goes to the last turn, which that umpire alone sees.
        assert_eq!(
            apply(&mut doc, 0, ClientMessage::StepTurn { forward: false }),
            Outcome::ViewChanged
        );
        assert_eq!(doc.viewing(0), Some(0));
        assert_eq!(doc.viewing(1), None);
        assert_eq!(doc.shown(0).pawns[0].pawn.pos, [0.0, 0.0]);
        assert_eq!(doc.shown(1).pawns[0].pawn.pos, [5.0, 5.0]);

        // Forward past the last turn returns to the live board.
        let _ = apply(&mut doc, 0, ClientMessage::StepTurn { forward: true });
        assert_eq!(doc.viewing(0), None);
    }

    #[test]
    fn a_step_that_goes_nowhere_still_changes_the_view() {
        let mut doc = two_units();
        assert_eq!(
            apply(&mut doc, 0, ClientMessage::StepTurn { forward: false }),
            Outcome::ViewChanged,
            "no turns to step back to, but the client is told where it is"
        );
        assert_eq!(doc.viewing(0), None);
    }

    #[test]
    fn viewing_a_turn_that_does_not_exist_is_refused() {
        let mut doc = two_units();
        let _ = apply(&mut doc, 0, ClientMessage::RecordTurn);

        let jump = |turn| ClientMessage::ViewTurn { turn };
        assert_eq!(apply(&mut doc, 0, jump(Some(0))), Outcome::ViewChanged);
        assert_eq!(doc.viewing(0), Some(0));
        assert_eq!(
            apply(&mut doc, 0, jump(Some(7))),
            Outcome::Refused(Refusal::NoSuchTurn)
        );
        assert_eq!(doc.viewing(0), Some(0), "the view is left as it was");
        assert_eq!(apply(&mut doc, 0, jump(None)), Outcome::ViewChanged);
        assert_eq!(doc.viewing(0), None);
    }

    #[test]
    fn restoring_a_turn_is_one_undoable_change() {
        let mut doc = two_units();
        let _ = apply(&mut doc, 0, ClientMessage::RecordTurn);
        let _ = apply(&mut doc, 0, move_to(&[(0, [5.0, 5.0])]));
        let _ = apply(&mut doc, 0, ClientMessage::ViewTurn { turn: Some(0) });

        assert_eq!(
            apply(&mut doc, 0, ClientMessage::RestoreTurn),
            Outcome::Changed
        );
        assert_eq!(doc.viewing(0), None, "back on the live board");
        assert_eq!(doc.board().pawns[0].pawn.pos, [0.0, 0.0]);

        // A restore made by mistake is taken back like any other edit.
        assert_eq!(apply(&mut doc, 0, ClientMessage::Undo), Outcome::Changed);
        assert_eq!(doc.board().pawns[0].pawn.pos, [5.0, 5.0]);
    }

    #[test]
    fn restoring_without_viewing_a_turn_is_refused() {
        let mut doc = two_units();
        assert_eq!(
            apply(&mut doc, 0, ClientMessage::RestoreTurn),
            Outcome::Refused(Refusal::NotViewingTurn)
        );
        assert!(doc.turns().is_empty());
    }

    #[test]
    fn laying_a_map_is_one_undoable_edit_and_takes_the_image_s_shape() {
        let mut doc = two_units();
        let mut store = AssetStore::default();
        let map = store.insert(test_png(2048, 1024)).unwrap();
        let apply = |doc: &mut Doc, message| doc.apply(0, message, &store, 0);
        let add = || ClientMessage::AddMap { asset: map.clone() };

        assert_eq!(apply(&mut doc, add()), Outcome::Changed);
        assert_eq!(doc.board().maps[0].asset, map);
        // Twice as wide as it is tall, as the image is: the client is never asked.
        assert_eq!(doc.board().maps[0].size, [100.0, 50.0]);

        // The same image again is a second map, not a replacement.
        assert_eq!(apply(&mut doc, add()), Outcome::Changed);
        assert_eq!(doc.board().maps.len(), 2);
        assert!(
            doc.board().maps[1].pos[0] > doc.board().maps[0].pos[0],
            "and it is laid clear of the first"
        );

        // Undo puts the table back as it was, like any other edit.
        assert_eq!(apply(&mut doc, ClientMessage::Undo), Outcome::Changed);
        assert_eq!(doc.board().maps.len(), 1);
        assert_eq!(apply(&mut doc, ClientMessage::Redo), Outcome::Changed);

        // And a map can be taken off again, in one step for the lot.
        let ids: Vec<u64> = doc.board().maps.iter().map(|m| m.id).collect();
        let remove = ClientMessage::RemoveMaps { maps: ids };
        assert_eq!(apply(&mut doc, remove), Outcome::Changed);
        assert!(doc.board().maps.is_empty());
    }

    #[test]
    fn taking_off_maps_that_are_not_there_is_refused() {
        let mut doc = two_units();
        let remove = ClientMessage::RemoveMaps { maps: vec![9, 10] };
        assert_eq!(
            apply(&mut doc, 0, remove),
            Outcome::Refused(Refusal::NotOnBoard)
        );
    }

    #[test]
    fn an_image_the_store_does_not_hold_is_refused() {
        let mut doc = two_units();
        let stranger = AssetId::of(b"never uploaded");

        let map = ClientMessage::AddMap {
            asset: stranger.clone(),
        };
        assert_eq!(
            apply(&mut doc, 0, map),
            Outcome::Refused(Refusal::UnknownImage)
        );
        assert!(
            doc.board().maps.is_empty(),
            "the board names no missing image"
        );

        let unit = ClientMessage::SetUnitImage {
            units: vec![0],
            asset: Some(stranger),
        };
        assert_eq!(
            apply(&mut doc, 0, unit),
            Outcome::Refused(Refusal::UnknownImage)
        );
        assert_eq!(doc.board().pawns[0].pawn.image, None);
    }

    #[test]
    fn one_image_covers_the_whole_selection_in_one_step() {
        let mut doc = two_units();
        let mut store = AssetStore::default();
        let badge = store.insert(test_png(64, 64)).unwrap();

        let message = ClientMessage::SetUnitImage {
            // An id that has left the board is skipped, as with a move.
            units: vec![0, 1, 99],
            asset: Some(badge.clone()),
        };
        assert_eq!(doc.apply(0, message, &store, 0), Outcome::Changed);
        assert_eq!(doc.board().pawns[0].pawn.image, Some(badge.clone()));
        assert_eq!(doc.board().pawns[1].pawn.image, Some(badge));

        assert_eq!(
            doc.apply(0, ClientMessage::Undo, &store, 0),
            Outcome::Changed
        );
        assert!(doc.board().pawns.iter().all(|u| u.pawn.image.is_none()));
    }
}
