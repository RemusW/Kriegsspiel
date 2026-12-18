import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Unit } from "../model";
import type { ClientEnvelope, ClientMessage, ServerMessage } from "../protocol";
import { createClientStore, type ClientStore } from "../state/store";
import {
  CommandChannel,
  RETRY_MS,
  type OpenTransport,
  type PendingPawn,
  type Transport,
  type TransportEvents,
} from "./CommandChannel";

/** One socket the channel opened. The test plays the server's side of it. */
class FakeSocket implements Transport {
  sent: ClientEnvelope[] = [];
  bytes: ArrayBuffer[] = [];
  closed = false;

  constructor(private events: TransportEvents) {}

  send(envelope: ClientEnvelope) {
    this.sent.push(envelope);
  }
  sendBytes(bytes: ArrayBuffer) {
    this.bytes.push(bytes);
  }
  close() {
    this.closed = true;
  }

  open() {
    this.events.open();
  }
  deliver(message: ServerMessage) {
    this.events.message(message);
  }
  /** The connection was lost, or the close the channel asked for has finished. */
  drop() {
    this.events.close();
  }
}

/** Opens fake sockets in place of WebSockets and keeps every one it opened. */
function fakeServer() {
  const sockets: FakeSocket[] = [];
  const open: OpenTransport = (events) => {
    const socket = new FakeSocket(events);
    sockets.push(socket);
    return socket;
  };
  return {
    open,
    sockets,
    get last(): FakeSocket {
      return sockets[sockets.length - 1];
    },
  };
}

function unit(id: number, pos: [number, number], rot = 0): Unit {
  return {
    id,
    kind: "Infantry",
    side: "Blue",
    pos,
    rot,
    scale: 1,
    image: null,
  };
}

function snapshot(processed: number, pawns: Unit[]): ServerMessage {
  return {
    type: "snapshot",
    board: { maps: [], pawns, nextId: pawns.length },
    turns: [],
    viewing: null,
    processed,
  };
}

const edits = (...entries: [number, PendingPawn][]) => new Map(entries);

const moveTo = (id: number, pos: [number, number]): ClientMessage => ({
  type: "place",
  units: [{ id, pos }],
});

describe("CommandChannel", () => {
  let store: ClientStore;
  let server: ReturnType<typeof fakeServer>;
  let channel: CommandChannel;

  /** The units as the engine would draw them, held edits aside. */
  const drawn = () => channel.withSentEdits(store.getState().board.pawns);

  beforeEach(() => {
    vi.useFakeTimers();
    store = createClientStore();
    server = fakeServer();
    channel = new CommandChannel(store, server.open);
    channel.connect();
    server.last.open();
    server.last.deliver(snapshot(0, [unit(7, [0, 0])]));
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("keeps an edit through another umpire's board and settles it on our own", () => {
    expect(channel.send(moveTo(7, [5, 5]), edits([7, { pos: [5, 5] }]))).toBe(
      true,
    );
    expect(server.last.sent).toEqual([{ seq: 1, command: moveTo(7, [5, 5]) }]);
    expect(drawn()[0].pos).toEqual([5, 5]);

    // Another umpire's change woke the server before it read our command.
    server.last.deliver(snapshot(0, [unit(7, [0, 0]), unit(8, [1, 1])]));
    expect(drawn()[0].pos).toEqual([5, 5]);

    server.last.deliver(snapshot(1, [unit(7, [5, 5]), unit(8, [1, 1])]));
    expect(drawn()[0].pos).toEqual([5, 5]);
    expect(drawn()).toBe(store.getState().board.pawns);
  });

  it("settles a refused command, showing the board as the server has it", () => {
    channel.send(moveTo(7, [5, 5]), edits([7, { pos: [5, 5] }]));
    server.last.deliver(snapshot(1, [unit(7, [0, 0])]));
    expect(drawn()[0].pos).toEqual([0, 0]);
  });

  it("settles every command up to the number a board carries", () => {
    channel.send(moveTo(7, [1, 1]), edits([7, { pos: [1, 1] }]));
    channel.send(moveTo(7, [2, 2]), edits([7, { pos: [2, 2] }]));
    channel.send(moveTo(7, [3, 3]), edits([7, { pos: [3, 3] }]));
    expect(server.last.sent.map((envelope) => envelope.seq)).toEqual([1, 2, 3]);

    // The boards for 1 were skipped; this one answers 1 and 2.
    server.last.deliver(snapshot(2, [unit(7, [2, 2])]));
    expect(drawn()[0].pos).toEqual([3, 3]);

    server.last.deliver(snapshot(3, [unit(7, [3, 3])]));
    expect(drawn()).toBe(store.getState().board.pawns);
  });

  it("draws later edits over earlier ones field by field, and settles them one at a time", () => {
    channel.send(moveTo(7, [5, 5]), edits([7, { pos: [5, 5] }]));
    channel.send(
      { type: "place", units: [{ id: 7, rot: 1.5 }] },
      edits([7, { rot: 1.5 }]),
    );
    expect(drawn()[0]).toMatchObject({ pos: [5, 5], rot: 1.5 });

    server.last.deliver(snapshot(1, [unit(7, [5, 5])]));
    expect(drawn()[0]).toMatchObject({ pos: [5, 5], rot: 1.5 });
  });

  it("sends commands without edits, numbered with the rest", () => {
    channel.send({ type: "undo" });
    channel.send(moveTo(7, [5, 5]), edits([7, { pos: [5, 5] }]));
    expect(server.last.sent.map((envelope) => envelope.seq)).toEqual([1, 2]);

    server.last.deliver(snapshot(1, [unit(7, [0, 0])]));
    expect(drawn()[0].pos).toEqual([5, 5]);
  });

  it("hands the server's board to the store only once its edits are settled", () => {
    channel.send(moveTo(7, [5, 5]), edits([7, { pos: [5, 5] }]));
    const seen: Unit[][] = [];
    store.subscribe((state) => {
      seen.push([...channel.withSentEdits(state.board.pawns)]);
    });

    server.last.deliver(snapshot(1, [unit(7, [0, 0])]));
    expect(seen.map((units) => units[0].pos)).toEqual([[0, 0]]);
  });

  it("neither numbers nor keeps a command it could not send", () => {
    const offline = new CommandChannel(createClientStore(), server.open);
    offline.connect();
    const socket = server.last;

    expect(offline.send(moveTo(7, [5, 5]), edits([7, { pos: [5, 5] }]))).toBe(
      false,
    );
    expect(offline.withSentEdits([unit(7, [0, 0])])[0].pos).toEqual([0, 0]);

    socket.open();
    offline.send({ type: "undo" });
    expect(socket.sent).toEqual([{ seq: 1, command: { type: "undo" } }]);
  });

  it("drops sent edits when the connection is lost, then reconnects and counts from 1", () => {
    const changed = vi.fn();
    channel.onSentEditsChanged(changed);
    channel.send(moveTo(7, [5, 5]), edits([7, { pos: [5, 5] }]));
    changed.mockClear();

    const first = server.last;
    first.drop();
    expect(store.getState().connection).toBe("disconnected");
    expect(drawn()[0].pos).toEqual([0, 0]);
    // No board arrives to redraw from, so the engine has to be told.
    expect(changed).toHaveBeenCalledOnce();
    expect(channel.send({ type: "undo" })).toBe(false);

    vi.advanceTimersByTime(RETRY_MS);
    expect(server.sockets).toHaveLength(2);
    expect(store.getState().connection).toBe("connecting");
    server.last.open();
    expect(store.getState().connection).toBe("connected");
    channel.send({ type: "undo" });
    expect(server.last.sent).toEqual([{ seq: 1, command: { type: "undo" } }]);
  });

  it("ignores what a replaced socket still delivers", () => {
    const old = server.last;
    channel.disconnect();
    expect(old.closed).toBe(true);
    channel.connect();
    server.last.open();
    server.last.deliver(snapshot(0, [unit(7, [0, 0])]));
    channel.send(moveTo(7, [5, 5]), edits([7, { pos: [5, 5] }]));

    // The old socket's close finishes late, and a board it had in flight lands.
    old.deliver(snapshot(9, [unit(7, [9, 9])]));
    old.drop();
    expect(store.getState().connection).toBe("connected");
    expect(store.getState().board.pawns[0].pos).toEqual([0, 0]);
    expect(drawn()[0].pos).toEqual([5, 5]);
    vi.advanceTimersByTime(RETRY_MS);
    expect(server.sockets).toHaveLength(2);
  });

  it("clears the table and stops reconnecting when told to disconnect", () => {
    channel.send(moveTo(7, [5, 5]), edits([7, { pos: [5, 5] }]));
    channel.disconnect();
    server.sockets[0].drop();

    expect(store.getState().board.pawns).toEqual([]);
    expect(channel.withSentEdits([unit(7, [0, 0])])[0].pos).toEqual([0, 0]);
    vi.advanceTimersByTime(RETRY_MS * 3);
    expect(server.sockets).toHaveLength(1);
  });

  it("uploads bytes unnumbered, and shows why the server refused one", () => {
    const bytes = new ArrayBuffer(4);
    expect(channel.sendBytes(bytes)).toBe(true);
    expect(server.last.bytes).toEqual([bytes]);
    expect(server.last.sent).toEqual([]);

    server.last.deliver({ type: "assetRejected", reason: "too large" });
    expect(store.getState().notice).toBe("too large");
  });
});
