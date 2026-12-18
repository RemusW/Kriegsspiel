import type { TablePoint } from "../engine/coords";
import { EMPTY_BOARD, type Unit } from "../model";
import type { ClientEnvelope, ClientMessage, ServerMessage } from "../protocol";
import type { ClientStore, View } from "../state/store";

export const RETRY_MS = 1500;

/** What is shown while no server has sent anything: an empty table and no history. */
const BLANK_VIEW: View = { board: EMPTY_BOARD, turns: [], viewing: null };

/** The fields of one unit this client is showing as already changed. */
export interface PendingPawn {
  pos?: TablePoint;
  rot?: number;
  scale?: number;
}

/** One connection to the server, from opening until it closes. */
export interface Transport {
  send(envelope: ClientEnvelope): void;
  /** Raw bytes: an image for the server's store. */
  sendBytes(bytes: ArrayBuffer): void;
  close(): void;
}

/** What a transport reports. None of these is called before `OpenTransport` returns. */
export interface TransportEvents {
  open(): void;
  message(message: ServerMessage): void;
  /** Called once, whether the connection was lost or `close` was asked for. */
  close(): void;
}

/** Open a new connection. Called again for every reconnect. */
export type OpenTransport = (events: TransportEvents) => Transport;

/** The edits drawn for one command until a snapshot says it has been dealt with. */
interface Sent {
  seq: number;
  edits: ReadonlyMap<number, PendingPawn>;
}

/**
 * The way commands reach the server and boards come back. Numbers each command, keeps the
 * edits shown for it until a snapshot's `processed` covers its number, and writes the boards
 * the server sends into the store. Reconnects on its own between `connect` and `disconnect`.
 */
export class CommandChannel {
  private transport: Transport | null = null;
  private isOpen = false;
  private retry: ReturnType<typeof setTimeout> | undefined;
  /** The number of the last command sent on this connection. */
  private lastSeq = 0;
  /** Oldest first, which is also number order, since numbers only rise. */
  private sent: Sent[] = [];
  private listeners = new Set<() => void>();

  constructor(
    private store: ClientStore,
    private openTransport: OpenTransport,
  ) {}

  connect() {
    if (this.transport) return;
    this.start();
  }

  disconnect() {
    clearTimeout(this.retry);
    const transport = this.transport;
    this.transport = null;
    this.isOpen = false;
    transport?.close();
    const cleared = this.settleThrough(Infinity);
    this.store.getState().showView(BLANK_VIEW);
    if (cleared) this.notify();
  }

  /**
   * Send a command, with the edits to draw for it until the server has dealt with it. While
   * not connected the command is dropped and this returns false: replaying it after a
   * reconnect could apply it to a board that has changed since.
   */
  send(
    command: ClientMessage,
    edits?: ReadonlyMap<number, PendingPawn>,
  ): boolean {
    if (!this.transport || !this.isOpen) return false;
    const seq = ++this.lastSeq;
    this.transport.send({ seq, command });
    if (edits && edits.size > 0) {
      this.sent.push({ seq, edits: new Map(edits) });
      this.notify();
    }
    return true;
  }

  /**
   * Send an image for the server's store. Uploads are not commands, so they are not
   * numbered. A socket keeps order, so a command naming the image may be sent straight after.
   */
  sendBytes(bytes: ArrayBuffer): boolean {
    if (!this.transport || !this.isOpen) return false;
    this.transport.sendBytes(bytes);
    return true;
  }

  /** These units with the sent edits drawn on them. The same array comes back when none are. */
  withSentEdits(units: readonly Unit[]): readonly Unit[] {
    if (this.sent.length === 0) return units;
    const merged = new Map<number, PendingPawn>();
    for (const { edits } of this.sent) {
      for (const [id, edit] of edits) {
        merged.set(id, { ...merged.get(id), ...edit });
      }
    }
    return units.map((unit) => {
      const edit = merged.get(unit.id);
      return edit ? { ...unit, ...edit } : unit;
    });
  }

  /**
   * Call `listener` after the sent edits change. A snapshot's board reaches the store before
   * this is called, but a lost connection clears them with no board to follow.
   */
  onSentEditsChanged(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  private start() {
    this.store.getState().setConnection("connecting");
    // Each connection's events check that it is still the current one: a replaced one can
    // still finish closing, or deliver a board it had in flight.
    const transport: Transport = this.openTransport({
      open: () => {
        if (transport !== this.transport) return;
        this.isOpen = true;
        this.store.getState().setConnection("connected");
      },
      message: (message) => {
        if (transport !== this.transport) return;
        this.receive(message);
      },
      close: () => {
        if (transport !== this.transport) return;
        this.lost();
      },
    });
    this.transport = transport;
    this.lastSeq = 0;
  }

  private receive(message: ServerMessage) {
    switch (message.type) {
      case "snapshot": {
        // Settled before the board is stored: storing it redraws at once, and a refused
        // edit drawn on that board would stay until the next one.
        const settled = this.settleThrough(message.processed);
        this.store.getState().showView(message);
        if (settled) this.notify();
        break;
      }
      case "assetRejected":
        this.store.getState().setNotice(message.reason);
        break;
    }
  }

  /** The current connection closed without being asked to. */
  private lost() {
    this.isOpen = false;
    this.store.getState().setConnection("disconnected");
    // Their numbers belong to this connection, so no snapshot can settle them now.
    if (this.settleThrough(Infinity)) this.notify();
    this.retry = setTimeout(() => this.start(), RETRY_MS);
  }

  /** Forget the edits of every command up to `processed`. Returns whether any went. */
  private settleThrough(processed: number): boolean {
    const before = this.sent.length;
    this.sent = this.sent.filter((sent) => sent.seq > processed);
    return this.sent.length !== before;
  }

  private notify() {
    for (const listener of this.listeners) listener();
  }
}
