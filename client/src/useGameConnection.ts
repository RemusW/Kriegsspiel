import { useEffect } from "react";
import { commandChannel } from "./net/channel";

/** Keep the connection to the game server open while the calling component is mounted. */
export function useGameConnection() {
  useEffect(() => {
    commandChannel.connect();
    return () => commandChannel.disconnect();
  }, []);
}
