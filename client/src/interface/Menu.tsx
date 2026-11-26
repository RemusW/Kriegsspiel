import { useState } from "react";
import styles from "./Menu.module.css";
import { canHost, hostGame } from "../net/host";

interface MenuProps {
  onEnterGame: () => void;
}

export function Menu({ onEnterGame }: MenuProps) {
  const [menuNotice, setMenuNotice] = useState<string | null>(null);

  const host = () => {
    setMenuNotice(null);
    hostGame().then(
      () => onEnterGame(),
      (reason) => setMenuNotice(String(reason)),
    );
  };

  return (
    <MenuPanel
      onHost={canHost ? host : undefined}
      onJoin={onEnterGame}
      onSettings={() => {}}
      notice={menuNotice}
    />
  );
}

interface MenuPanelProps {
  onHost?: () => void;
  onJoin: () => void;
  onSettings: () => void;
  /** Why the last choice failed, such as a game that could not be hosted. */
  notice?: string | null;
}

function MenuPanel({
  onHost,
  onJoin,
  onSettings,
  notice,
}: MenuPanelProps) {
  return (
    <div className={styles.backdrop}>
      <div className={styles.menu}>
        <h1 className={styles.title}>Kriegsspiel</h1>
        {onHost && (
          <button type="button" className={styles.button} onClick={onHost}>
            Host Game
          </button>
        )}
        <button type="button" className={styles.button} onClick={onJoin}>
          Join Game
        </button>
        <button type="button" className={styles.button} onClick={onSettings}>
          Settings
        </button>
        {notice && (
          <p className={styles.notice} role="alert">
            {notice}
          </p>
        )}
      </div>
    </div>
  );
}
