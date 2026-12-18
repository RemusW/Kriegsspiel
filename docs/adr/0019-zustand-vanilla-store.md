# Client state lives in a Zustand vanilla store

Components read it through `useClientStore`; the engine is handed the store and uses
`getState` and `subscribe`. Per-frame data (camera, drag positions, presence) and the
pending edits of a gesture still in progress stay inside the engine; pending edits already
sent are kept by the server connection (ADR 0024). The engine is a plain class outside React, and state
such as the selection changes from both sides, so the store has to be usable outside React.
