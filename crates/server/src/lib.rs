//! Game server: holds the game state and serves it to clients over WebSocket at `/ws`.
//!
//! Alongside the socket it serves the images a game uses from `/assets/{id}`, and whole save
//! files from `/save` and `/load`. Those are plain HTTP because a 16 MB map image belongs in
//! something the browser can cache and a save belongs in something it can download, neither
//! of which a WebSocket does for us.

pub mod assets;
pub mod model;
pub mod protocol;
pub mod save;

use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use axum::{
    Router,
    extract::{
        DefaultBodyLimit, Path, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use bytes::Bytes;
use tokio::sync::{RwLock, watch};
use tower_http::cors::{Any, CorsLayer};

use assets::{Asset, AssetId, AssetStore};
use model::{Doc, Outcome, UmpireId};
use protocol::{Received, Seq, ServerMessage, TurnInfo};
use save::{MAX_SAVE_BYTES, SAVE_MIME, SaveError};

pub const DEFAULT_PORT: u16 = 7878;

/// One running game. Cheap to clone; all clones share the same state.
///
/// Two locks, always taken in the order they are declared here: the document first, then the
/// images. Every path that needs both follows that order, which is what stops a save (which
/// reads both) deadlocking against a load (which replaces both).
#[derive(Clone)]
pub struct Game {
    doc: Arc<RwLock<Doc>>,
    /// The images the document names. Append-only while a game runs; replaced wholesale when
    /// a save is loaded.
    assets: Arc<RwLock<AssetStore>>,
    /// Wakes every connection after the document changes. It carries no data: each
    /// connection then reads the view its own client may see.
    changed: watch::Sender<()>,
    next_umpire: Arc<AtomicU64>,
}

impl Game {
    pub fn new(doc: Doc) -> Self {
        Self::with_assets(doc, AssetStore::default())
    }

    pub fn with_assets(doc: Doc, assets: AssetStore) -> Self {
        Self {
            doc: Arc::new(RwLock::new(doc)),
            assets: Arc::new(RwLock::new(assets)),
            changed: watch::Sender::new(()),
            next_umpire: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Store one uploaded image and return its id, or say why it was refused. The image is
    /// checked and hashed before the store is locked, so commands are not held up behind it.
    async fn add_asset(&self, bytes: Bytes) -> Result<AssetId, assets::AssetError> {
        let (id, asset) = blocking(move || Asset::read(bytes)).await?;
        self.assets.write().await.add(id.clone(), asset);
        Ok(id)
    }

    /// Write the whole game to a save file. The locks are held only to copy what goes in it,
    /// which shares the images' bytes rather than copying them, so edits carry on while the
    /// file is written.
    pub async fn save(&self) -> Result<Vec<u8>, SaveError> {
        let (board, turns, assets) = {
            let doc = self.doc.read().await;
            let assets = self.assets.read().await;
            (doc.board().clone(), doc.turns().to_vec(), assets.clone())
        };
        blocking(move || save::pack(&board, &turns, &assets)).await
    }

    /// Replace the game with the contents of a save file, and tell every client. Nothing is
    /// changed unless the whole file reads, so a damaged file leaves the game alone.
    /// Every umpire's undo history goes with the document that held it.
    pub async fn load(&self, bytes: Bytes) -> Result<(), SaveError> {
        // Read before any lock is taken: the game carries on while the file is checked.
        let (loaded, loaded_assets) = blocking(move || save::unpack(&bytes)).await?;
        {
            let mut doc = self.doc.write().await;
            let mut assets = self.assets.write().await;
            *doc = loaded;
            *assets = loaded_assets;
        }
        // Umpires viewing a turn are sent the live board: the turns they were stepping
        // through belong to the game that was just replaced.
        self.changed.send_replace(());
        Ok(())
    }

    /// Forget the umpire a finished connection was: see [`Doc::forget_umpire`]. Nothing a
    /// client is sent mentions an umpire, so alone among the writes to the document this one
    /// wakes nobody.
    async fn forget_umpire(&self, umpire: UmpireId) {
        self.doc.write().await.forget_umpire(umpire);
    }

    /// Parse and apply one message from a client, and return who must be told. Wakes every
    /// connection when the live board changed; otherwise the caller sends the board this
    /// umpire alone needs.
    ///
    /// `processed` is the connection's last command number dealt with. It is raised to this
    /// command's number once the command's change, if any, is in the document.
    async fn receive(&self, umpire: UmpireId, processed: &mut Seq, text: &str) -> Effect {
        let Received { seq, command } = match Received::parse(text) {
            Ok(received) => received,
            Err(err) => {
                eprintln!("ignoring a message with no command number from umpire {umpire}: {err}");
                return Effect::None;
            }
        };
        if seq <= *processed {
            // A client numbers its commands upwards from 1 on each connection, so this is a
            // client bug. Answering it would lower the number and unsettle edits already
            // settled.
            eprintln!(
                "ignoring command {seq} from umpire {umpire}: it does not follow {}",
                *processed
            );
            return Effect::None;
        }
        let message = match command {
            Ok(message) => message,
            Err(err) => {
                eprintln!("refusing malformed command {seq} from umpire {umpire}: {err}");
                // It changed nothing, but the sender is showing an edit for it until a board
                // carrying its number arrives.
                *processed = seq;
                return Effect::Me;
            }
        };
        // The document first, then the images, as everywhere else: see `Game`.
        let outcome = {
            let mut doc = self.doc.write().await;
            let assets = self.assets.read().await;
            doc.apply(umpire, message, &assets, now_millis())
        };
        *processed = seq;
        if let Outcome::Refused(reason) = outcome {
            // A snapshot cannot carry a reason: until commands have replies of their own,
            // the server's output is the only place a refusal is visible.
            eprintln!("refused command {seq} from umpire {umpire}: {reason}");
        }
        let effect = Effect::from(outcome);
        if effect == Effect::Everyone {
            // Unlike `send`, this does not fail when no connection is listening. It wakes this
            // connection too, which is how the sender gets its own board.
            self.changed.send_replace(());
        }
        effect
    }

    /// This umpire's view of the document, saying which of their commands it reflects.
    ///
    /// Everything in it is taken under one read, so the board and the turn it came from
    /// cannot disagree, and the lock is released before anything is sent: a slow client must
    /// never hold it.
    async fn snapshot(&self, umpire: UmpireId, processed: Seq) -> ServerMessage {
        let doc = self.doc.read().await;
        ServerMessage::Snapshot {
            board: doc.shown(umpire).clone(),
            turns: doc.turns().iter().map(TurnInfo::from).collect(),
            viewing: doc.viewing(umpire),
            processed,
        }
    }

    /// Send this umpire their [`snapshot`](Self::snapshot). Fails once the connection has
    /// closed.
    async fn send_view(
        &self,
        socket: &mut WebSocket,
        umpire: UmpireId,
        processed: Seq,
    ) -> Result<(), axum::Error> {
        let snapshot = self.snapshot(umpire, processed).await;
        send(socket, &snapshot).await
    }
}

/// Run slow, synchronous work (hashing images, zipping a save) on tokio's thread pool for
/// blocking work. On an async worker it would hold that thread until done, stalling every
/// connection the worker serves.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    tokio::task::spawn_blocking(work)
        .await
        .expect("blocking work does not panic")
}

/// Send one message to a client. Fails once the connection has closed.
async fn send(socket: &mut WebSocket, message: &ServerMessage) -> Result<(), axum::Error> {
    let text = serde_json::to_string(message).expect("server messages always serialize");
    socket.send(Message::Text(text.into())).await
}

/// Who has to be sent a board after a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Nothing changed and nobody needs telling.
    None,
    /// Only the umpire who sent the command: their view changed, or it was refused and their
    /// client is showing an edit that never happened.
    Me,
    /// The live board changed, so every connection needs its own view again.
    Everyone,
}

impl From<Outcome> for Effect {
    fn from(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Changed => Effect::Everyone,
            Outcome::ViewChanged => Effect::Me,
            // The sender's client is showing a pending edit for the command until a board
            // carrying its number arrives (ADR 0024), so a refusal is always answered.
            Outcome::Refused(_) => Effect::Me,
            // Undo and redo leave no pending edit, so with nothing done nobody needs telling.
            Outcome::Unchanged => Effect::None,
        }
    }
}

/// Wall-clock milliseconds since the Unix epoch, for stamping a recorded turn. A clock set
/// before 1970 stamps it 0 rather than failing the command.
fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

pub fn router(game: Game) -> Router {
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/ws", get(upgrade))
        .route("/assets/{id}", get(asset))
        .route("/save", get(download))
        .route(
            "/load",
            // A save is far larger than axum's default body limit, which exists to stop one
            // request eating the server's memory; this raises it for this one route.
            post(upload).layer(DefaultBodyLimit::max(MAX_SAVE_BYTES)),
        )
        .layer(cors())
        .with_state(game)
}

/// Let a page on another origin read these routes.
///
/// The client is never on the same origin as the game server: `localhost:1420` in
/// development, `tauri://localhost` in the packaged app, and the relay for a player. Without
/// these headers the browser refuses to hand the page a response the server did answer,
/// which is silent in a way that is easy to misread: three.js fetches a map image with
/// `crossOrigin`, so the image goes unused, and a `POST` of a save never leaves the browser
/// because the preflight `OPTIONS` is answered 405.
///
/// Any origin is allowed, which is no weaker than what is already true: CORS does not apply
/// to the WebSocket, so any page can already open one and send commands. Keeping strangers
/// out needs umpire identity, which is an open question, not CORS.
fn cors() -> CorsLayer {
    CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any)
}

/// Serve one image. The id is the hash of the bytes, so a URL can never come to mean a
/// different image and the browser may keep it for good.
async fn asset(Path(id): Path<String>, State(game): State<Game>) -> Response {
    let Some(id) = AssetId::parse(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    // Cloned out of the store so the lock is released before the bytes are written to the
    // socket; `Asset` holds its bytes behind a refcount, so this copies nothing.
    let Some(asset) = game.assets.read().await.get(&id).cloned() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    (
        [
            (header::CONTENT_TYPE, asset.kind.mime()),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
        asset.bytes,
    )
        .into_response()
}

/// The whole game as one save file, offered as a download.
async fn download(State(game): State<Game>) -> Response {
    match game.save().await {
        // No `Content-Disposition`: the client names the file when it hands it to the browser.
        Ok(file) => ([(header::CONTENT_TYPE, SAVE_MIME)], file).into_response(),
        Err(error) => {
            // Saving reads state the server already holds, so a failure here is a bug in the
            // writer rather than anything the umpire did.
            eprintln!("could not write a save file: {error}");
            (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response()
        }
    }
}

/// Replace the game with an uploaded save file. The body is the file itself.
async fn upload(State(game): State<Game>, body: Bytes) -> Response {
    match game.load(body).await {
        // The board that comes back over the socket is the answer.
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        // The file came from whoever is at the keyboard, so the reason goes back to be shown.
        Err(error) => (StatusCode::BAD_REQUEST, error.to_string()).into_response(),
    }
}

/// Serve `game` on a listener the caller has already bound, so the caller learns of a port
/// already in use before it tells anyone the game is up.
pub async fn serve(listener: tokio::net::TcpListener, game: Game) -> std::io::Result<()> {
    axum::serve(listener, router(game)).await
}

async fn upgrade(ws: WebSocketUpgrade, State(game): State<Game>) -> Response {
    // An uploaded image can arrive as one frame, so both limits have to clear the largest
    // image the store would accept; the store itself does the refusing, with a reason. The
    // frame limit defaults to 16 MiB, well under that, and overrunning it kills the
    // connection instead of answering, so it has to be raised alongside the message limit.
    let limit = assets::MAX_ASSET_BYTES + 1024;
    ws.max_message_size(limit)
        .max_frame_size(limit)
        .on_upgrade(|socket| client(socket, game))
}

/// Serve one connected client until it disconnects, then forget the umpire it was.
async fn client(mut socket: WebSocket, game: Game) {
    // Every connection is a new umpire until umpires can identify themselves.
    let umpire = game.next_umpire.fetch_add(1, Ordering::Relaxed);
    serve_client(&mut socket, &game, umpire).await;
    // Losing a connection loses the undo history with it, by decision: see
    // `Doc::forget_umpire`. Done here, where every way out of the loop below meets, rather
    // than at each of them.
    game.forget_umpire(umpire).await;
}

/// Send this client its view whenever the document changes, and apply the messages it
/// sends, until either end closes the socket.
async fn serve_client(socket: &mut WebSocket, game: &Game, umpire: UmpireId) {
    // Subscribe before the first send, so a change made in between still wakes this loop.
    let mut changed = game.changed.subscribe();
    let mut processed: Seq = 0;
    if game.send_view(socket, umpire, processed).await.is_err() {
        return;
    }
    loop {
        tokio::select! {
            message = socket.recv() => match message {
                Some(Ok(Message::Text(text))) => {
                    let effect = game.receive(umpire, &mut processed, &text).await;
                    // `Everyone` arrives through the watch channel below, like any other change.
                    if effect == Effect::Me
                        && game.send_view(socket, umpire, processed).await.is_err()
                    {
                        break;
                    }
                }
                // A binary frame is an image being uploaded: the only thing a client sends
                // that is not JSON. The command that uses it follows as its own message, and
                // a WebSocket keeps order, so the image is always in the store by the time
                // that command is applied. Only a refusal is answered: the client hashed the
                // file itself, so an acceptance would tell it nothing.
                Some(Ok(Message::Binary(bytes))) => {
                    if let Err(error) = game.add_asset(bytes).await {
                        let reply = ServerMessage::AssetRejected {
                            reason: error.to_string(),
                        };
                        if send(socket, &reply).await.is_err() {
                            break;
                        }
                    }
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                // Pings are answered by axum itself.
                Some(Ok(_)) => {}
            },
            Ok(()) = changed.changed() => {
                if game.send_view(socket, umpire, processed).await.is_err() {
                    break;
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use assets::test_png;
    use protocol::ClientMessage;

    /// A command's JSON as a client sends it, wrapped with its number.
    fn numbered(seq: Seq, command: &str) -> String {
        format!(r#"{{"seq":{seq},"command":{command}}}"#)
    }

    #[test]
    fn an_envelope_parses_its_number_then_its_command() {
        let received = Received::parse(&numbered(7, r#"{"type":"undo"}"#)).unwrap();
        assert_eq!(received.seq, 7);
        assert_eq!(received.command.unwrap(), ClientMessage::Undo);
    }

    #[test]
    fn an_envelope_round_trips_through_its_wire_type() {
        let envelope = protocol::ClientEnvelope {
            seq: 3,
            command: ClientMessage::Redo,
        };
        let received = Received::parse(&serde_json::to_string(&envelope).unwrap()).unwrap();
        assert_eq!(received.seq, 3);
        assert_eq!(received.command.unwrap(), ClientMessage::Redo);
    }

    #[test]
    fn a_command_that_does_not_parse_keeps_its_number() {
        let unknown = Received::parse(&numbered(4, r#"{"type":"teleport"}"#)).unwrap();
        assert_eq!(unknown.seq, 4);
        assert!(unknown.command.is_err());

        let missing = Received::parse(r#"{"seq":5}"#).unwrap();
        assert_eq!(missing.seq, 5);
        assert!(missing.command.is_err());
    }

    #[test]
    fn a_frame_without_a_number_is_not_a_command() {
        assert!(Received::parse(r#"{"type":"undo"}"#).is_err());
        assert!(Received::parse(r#"{"seq":-1,"command":{"type":"undo"}}"#).is_err());
        assert!(Received::parse("not json").is_err());
    }

    #[tokio::test]
    async fn receiving_raises_the_number_dealt_with() {
        let game = Game::new(Doc::default());
        let mut processed = 0;
        let spawn = r#"{"type":"spawn","kind":"Infantry","side":"Blue","pos":[0,0]}"#;
        let effect = game.receive(0, &mut processed, &numbered(1, spawn)).await;
        assert_eq!((effect, processed), (Effect::Everyone, 1));

        // Refused, and still answered, so the sender's edit for it goes.
        let effect = game
            .receive(0, &mut processed, &numbered(2, r#"{"type":"teleport"}"#))
            .await;
        assert_eq!((effect, processed), (Effect::Me, 2));

        // Nothing to undo tells nobody; the next board's number covers it anyway. Numbers may
        // skip: only their order matters.
        let undo = r#"{"type":"undo"}"#;
        game.receive(0, &mut processed, &numbered(3, undo)).await;
        let effect = game.receive(0, &mut processed, &numbered(5, undo)).await;
        assert_eq!((effect, processed), (Effect::None, 5));

        let effect = game.receive(0, &mut processed, undo).await;
        assert_eq!((effect, processed), (Effect::None, 5), "no number");
    }

    #[tokio::test]
    async fn a_command_numbered_out_of_order_is_ignored() {
        let game = Game::new(Doc::demo());
        let mut processed = 0;
        let spawn = r#"{"type":"spawn","kind":"Infantry","side":"Blue","pos":[0,0]}"#;
        game.receive(0, &mut processed, &numbered(2, spawn)).await;
        let pawns = game.doc.read().await.board().pawns.len();

        for stale in [2, 1] {
            let effect = game
                .receive(0, &mut processed, &numbered(stale, spawn))
                .await;
            assert_eq!((effect, processed), (Effect::None, 2), "seq {stale}");
        }
        assert_eq!(
            game.doc.read().await.board().pawns.len(),
            pawns,
            "not applied"
        );
    }

    #[tokio::test]
    async fn a_snapshot_carries_the_turn_list_and_the_turn_being_viewed() {
        let game = Game::new(Doc::demo());
        let mut processed = 0;
        for (seq, command) in [
            (1, r#"{"type":"recordTurn"}"#),
            (2, r#"{"type":"stepTurn","forward":false}"#),
        ] {
            game.receive(0, &mut processed, &numbered(seq, command))
                .await;
        }

        let json = serde_json::to_value(game.snapshot(0, processed).await).unwrap();
        assert_eq!(json["type"], "snapshot");
        assert_eq!(json["processed"], 2);
        assert_eq!(json["viewing"], 0);
        assert_eq!(json["turns"][0]["pawns"], 4);
        assert!(json["turns"][0]["recordedAt"].is_number());
        // The recorded boards stay on the server.
        assert!(json["turns"][0]["board"].is_null());

        // Another umpire sees the same turn list from the live board.
        let other = serde_json::to_value(game.snapshot(1, 0).await).unwrap();
        assert!(other["viewing"].is_null());
        assert_eq!(other["turns"], json["turns"]);
    }

    #[test]
    fn a_refusal_answers_its_sender_and_an_empty_undo_answers_nobody() {
        use model::Refusal;
        assert_eq!(Effect::from(Outcome::Changed), Effect::Everyone);
        assert_eq!(Effect::from(Outcome::ViewChanged), Effect::Me);
        assert_eq!(
            Effect::from(Outcome::Refused(Refusal::NotOnBoard)),
            Effect::Me
        );
        assert_eq!(Effect::from(Outcome::Unchanged), Effect::None);
    }

    #[tokio::test]
    async fn a_game_saves_and_loads_itself() {
        let game = Game::new(Doc::default());
        let id = game.add_asset(test_png(1024, 512)).await.unwrap();
        let commands = [
            r#"{"type":"spawn","kind":"Cavalry","side":"Red","pos":[4,5]}"#.to_string(),
            format!(r#"{{"type":"addMap","asset":"{id}"}}"#),
            r#"{"type":"recordTurn"}"#.to_string(),
        ];
        let mut processed = 0;
        for (seq, command) in (1..).zip(&commands) {
            game.receive(0, &mut processed, &numbered(seq, command))
                .await;
        }

        let file = game.save().await.unwrap();

        // Into a different game, to show the file carries everything and needs nothing of
        // the server that wrote it.
        let other = Game::new(Doc::default());
        other.load(file.into()).await.unwrap();
        let doc = other.doc.read().await;
        assert_eq!(doc.board().maps[0].asset, id);
        assert_eq!(doc.board().maps[0].size, [100.0, 50.0], "1024 x 512 pixels");
        assert_eq!(doc.board().pawns[0].pawn.pos, [4.0, 5.0]);
        assert_eq!(doc.turns().len(), 1);
        // The image came with it, so the new game can serve it to its own clients.
        assert!(other.assets.read().await.contains(&id));
    }

    #[tokio::test]
    async fn a_damaged_save_leaves_the_game_alone() {
        let game = Game::new(Doc::demo());
        let before = game.doc.read().await.board().pawns.len();

        let error = game
            .load(Bytes::from_static(b"not a save file"))
            .await
            .unwrap_err();
        assert!(matches!(error, SaveError::Archive(_)), "{error}");
        assert_eq!(game.doc.read().await.board().pawns.len(), before);
    }

    #[tokio::test]
    async fn the_http_routes_may_be_read_from_the_client_s_origin() {
        use axum::{body::Body, http::Request};
        use tower::ServiceExt;

        let game = Game::new(Doc::default());
        let id = game.add_asset(test_png(8, 8)).await.unwrap();
        let app = router(game);

        let from_the_page = |method: &str, uri: String| {
            Request::builder()
                .method(method)
                .uri(uri)
                .header("origin", "http://localhost:1420")
                .header("access-control-request-method", "POST")
                .body(Body::empty())
                .unwrap()
        };

        // What the browser asks before it will POST a save file. Answered 405 before the
        // headers were added, which aborts the upload without it ever being sent.
        let preflight = app
            .clone()
            .oneshot(from_the_page("OPTIONS", "/load".into()))
            .await
            .unwrap();
        assert!(preflight.status().is_success(), "{}", preflight.status());
        assert_eq!(preflight.headers()["access-control-allow-origin"], "*");

        // And a map image, which three.js fetches with `crossOrigin` and cannot use without
        // the same header, however well the request itself went.
        let image = app
            .oneshot(from_the_page("GET", format!("/assets/{id}")))
            .await
            .unwrap();
        assert_eq!(image.status(), StatusCode::OK);
        assert_eq!(image.headers()["access-control-allow-origin"], "*");
    }

    #[tokio::test]
    async fn an_upload_is_not_an_edit() {
        let game = Game::new(Doc::default());
        let changed = game.changed.subscribe();

        let id = game.add_asset(test_png(8, 8)).await.unwrap();
        // Storing an image changes no board, so no client is sent one: a 16 MB map arriving
        // must not make every player redraw. The command that uses it is what they hear.
        assert!(!changed.has_changed().unwrap());

        let lay = format!(r#"{{"type":"addMap","asset":"{id}"}}"#);
        game.receive(0, &mut 0, &numbered(1, &lay)).await;
        assert!(changed.has_changed().unwrap(), "laying it down is an edit");
    }

    #[tokio::test]
    async fn an_upload_that_is_not_an_image_is_refused() {
        let game = Game::new(Doc::default());
        let error = game
            .add_asset(Bytes::from_static(b"<svg/>"))
            .await
            .unwrap_err();
        assert_eq!(error, assets::AssetError::Unsupported);
        assert!(game.assets.read().await.is_empty());
    }
}
