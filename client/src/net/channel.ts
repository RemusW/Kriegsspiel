import { clientStore } from "../state/store";
import { CommandChannel } from "./CommandChannel";
import { openWebSocket } from "./WebSocketTransport";

/** The app's one channel to the game server, writing into the app's store. */
export const commandChannel = new CommandChannel(clientStore, openWebSocket);
