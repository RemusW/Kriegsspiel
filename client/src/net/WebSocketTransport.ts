import type { ServerMessage } from "../protocol";
import type { OpenTransport } from "./CommandChannel";
import { socketEndpoint } from "./endpoint";

/** A connection to the game server over a WebSocket, with every message as JSON. */
export const openWebSocket: OpenTransport = (events) => {
  const socket = new WebSocket(socketEndpoint());
  socket.onopen = () => events.open();
  socket.onmessage = (event) =>
    events.message(JSON.parse(event.data as string) as ServerMessage);
  // A socket that fails to connect closes too, so this also covers that.
  socket.onclose = () => events.close();
  return {
    send: (envelope) => socket.send(JSON.stringify(envelope)),
    sendBytes: (bytes) => socket.send(bytes),
    close: () => socket.close(),
  };
};
