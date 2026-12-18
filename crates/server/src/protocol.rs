//! Messages exchanged with clients, as JSON. Their TypeScript definitions are written to
//! `client/src/bindings/` when the tests run.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    assets::AssetId,
    model::{Board, Side, Turn, UnitKind},
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export, export_to = "protocol.ts")]
pub enum ServerMessage {
    /// Everything this client should show: the board, the recorded turns it may step
    /// through, and which of them it is looking at.
    Snapshot {
        board: Board,
        /// Every recorded turn, oldest first. Their boards are not sent; stepping to one
        /// asks the server for it.
        turns: Vec<TurnInfo>,
        /// The recorded turn this client is viewing, as an index into `turns`. `None` is the
        /// live board.
        viewing: Option<usize>,
        /// The number of the last command this connection sent that the server has dealt
        /// with, applied or refused; 0 before the first. The board already reflects it and
        /// every command before it.
        processed: Seq,
    },
    /// An upload the server would not take, with the reason to show the umpire. Nothing was
    /// stored, so the command that was going to use the image will be refused too.
    AssetRejected { reason: String },
}

/// What a client is told about one recorded turn: enough to list and label it, without the
/// board it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "protocol.ts")]
pub struct TurnInfo {
    /// Milliseconds since the Unix epoch, when an umpire recorded the turn.
    pub recorded_at: u64,
    /// How many units the recorded board holds.
    pub pawns: usize,
}

impl From<&Turn> for TurnInfo {
    fn from(turn: &Turn) -> Self {
        Self {
            recorded_at: turn.recorded_at,
            pawns: turn.board.pawns.len(),
        }
    }
}

/// Where one unit should end up and how it should sit. Every value is absolute, so a command
/// states the result it wants instead of how far a pointer or key moved it. A field left out
/// stays as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "protocol.ts")]
pub struct Placement {
    pub id: u64,
    /// Position on the map plane (world X, world Z).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pos: Option<[f32; 2]>,
    /// Rotation around the vertical axis, in radians.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rot: Option<f32>,
    /// Footprint multiplier, from [`MIN_SCALE`](crate::model::MIN_SCALE) to
    /// [`MAX_SCALE`](crate::model::MAX_SCALE).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub scale: Option<f32>,
}

/// The number a client gives each command it sends, counting from 1 on every new connection.
pub type Seq = u32;

/// One command as a client sends it, with its number.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "protocol.ts")]
pub struct ClientEnvelope {
    pub seq: Seq,
    pub command: ClientMessage,
}

/// A text frame from a client, read in two steps: the number first, then the command. A
/// command this server cannot read is still answered by its number, which is what settles
/// the edit the client is showing for it.
#[derive(Debug)]
pub struct Received {
    pub seq: Seq,
    pub command: Result<ClientMessage, serde_json::Error>,
}

impl Received {
    /// Fails only when the frame has no number to answer.
    pub fn parse(text: &str) -> Result<Self, serde_json::Error> {
        #[derive(Deserialize)]
        struct Numbered {
            seq: Seq,
            // A missing command reads as null, which then fails as a command, not here.
            #[serde(default)]
            command: serde_json::Value,
        }
        let Numbered { seq, command } = serde_json::from_str(text)?;
        Ok(Self {
            seq,
            command: serde_json::from_value(command),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export, export_to = "protocol.ts")]
pub enum ClientMessage {
    /// Add a unit to the live board at a point on the map plane (world X, world Z).
    Spawn {
        kind: UnitKind,
        side: Side,
        pos: [f32; 2],
    },
    /// Set units' positions, rotations and sizes. One drag or one held key sends one command,
    /// so changing several units at once is one undo step. Ids that are no longer on the board
    /// are skipped.
    Place { units: Vec<Placement> },
    /// Take back this umpire's last edit. Other umpires' later changes stay, and any field
    /// one of them has changed since is left alone.
    Undo,
    /// Put back this umpire's last undone edit.
    Redo,
    /// Record the live board as a new turn, which every client may then step through.
    /// Refused while the sender is viewing a recorded turn, since that is not the board it
    /// would record.
    RecordTurn,
    /// Move this umpire's view one turn back or forward. Stepping back from the live board
    /// goes to the last turn; stepping forward past the last turn returns to the live board.
    StepTurn { forward: bool },
    /// Show this umpire one recorded turn, or the live board with `null`. Only this umpire's
    /// view changes; the others keep working on the live board.
    ViewTurn { turn: Option<usize> },
    /// Copy the turn this umpire is viewing into the live board, as one undoable edit, and
    /// return them to the live board.
    RestoreTurn,
    /// Lay a stored image on the table as a new map, beside the maps already there. Several
    /// may be down at once, so this adds one rather than replacing what is there.
    ///
    /// The image must already be in the store: upload the bytes first, then send this with
    /// the id. An id the store does not hold is refused, so the board can never name an
    /// image a save would not find. The server, which is the only side that knows the
    /// image's pixel size, gives the new map its place and its extent, in the image's own
    /// aspect ratio.
    AddMap { asset: AssetId },
    /// Take these maps off the table. One command for the lot, so it is one undo step; ids
    /// that are no longer on the table are skipped.
    RemoveMaps { maps: Vec<u64> },
    /// Put a stored image on these units' top faces, or `null` to go back to the generated
    /// symbol. One command for the whole selection, so it is one undo step.
    SetUnitImage {
        units: Vec<u64>,
        asset: Option<AssetId>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> ClientMessage {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn spawn_parses_from_client_json() {
        assert_eq!(
            parse(r#"{"type":"spawn","kind":"Infantry","side":"Blue","pos":[1.5,2]}"#),
            ClientMessage::Spawn {
                kind: UnitKind::Infantry,
                side: Side::Blue,
                pos: [1.5, 2.0],
            }
        );
    }

    #[test]
    fn place_parses_from_client_json() {
        assert_eq!(
            parse(r#"{"type":"place","units":[{"id":3,"pos":[1.5,-2]}]}"#),
            ClientMessage::Place {
                units: vec![Placement {
                    id: 3,
                    pos: Some([1.5, -2.0]),
                    ..Placement::default()
                }],
            }
        );
    }

    #[test]
    fn placement_json_leaves_out_unset_fields() {
        let p = Placement {
            id: 3,
            rot: Some(1.0),
            ..Placement::default()
        };
        assert_eq!(serde_json::to_string(&p).unwrap(), r#"{"id":3,"rot":1.0}"#);
    }

    #[test]
    fn history_commands_parse_from_client_json() {
        assert_eq!(parse(r#"{"type":"undo"}"#), ClientMessage::Undo);
        assert_eq!(parse(r#"{"type":"redo"}"#), ClientMessage::Redo);
    }

    #[test]
    fn turn_commands_parse_from_client_json() {
        assert_eq!(parse(r#"{"type":"recordTurn"}"#), ClientMessage::RecordTurn);
        assert_eq!(
            parse(r#"{"type":"stepTurn","forward":true}"#),
            ClientMessage::StepTurn { forward: true }
        );
        assert_eq!(
            parse(r#"{"type":"viewTurn","turn":2}"#),
            ClientMessage::ViewTurn { turn: Some(2) }
        );
        assert_eq!(
            parse(r#"{"type":"viewTurn","turn":null}"#),
            ClientMessage::ViewTurn { turn: None }
        );
        assert_eq!(
            parse(r#"{"type":"restoreTurn"}"#),
            ClientMessage::RestoreTurn
        );
    }

    #[test]
    fn image_commands_parse_from_client_json() {
        let id = AssetId::parse(&"a".repeat(64)).unwrap();
        assert_eq!(
            parse(&format!(r#"{{"type":"addMap","asset":"{id}"}}"#)),
            ClientMessage::AddMap { asset: id.clone() }
        );
        assert_eq!(
            parse(r#"{"type":"removeMaps","maps":[3,4]}"#),
            ClientMessage::RemoveMaps { maps: vec![3, 4] }
        );
        assert_eq!(
            parse(&format!(
                r#"{{"type":"setUnitImage","units":[1,2],"asset":"{id}"}}"#
            )),
            ClientMessage::SetUnitImage {
                units: vec![1, 2],
                asset: Some(id)
            }
        );
    }
}
