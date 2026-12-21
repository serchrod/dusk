# Dusk architecture

The GTK application owns one workspace on the session bus. The first invocation constructs it lazily. Later commands target the same instance. Running hide or reload while stopped never starts a shell.

## Ownership and events

- `main.rs` handles CLI validation and command forwarding. `workspace.rs` owns the window, tab strip, GTK stack, focus history, shortcuts and configuration monitor.
- Each tab has one root box. A leaf is a VTE terminal with its own pseudoterminal. Interior nodes are GTK Paned widgets. Splitting replaces one leaf with two children. Closing one child promotes its sibling. GTK owns the widgets and callbacks use weak references to avoid cycles.
- A shell exits asynchronously. Only its pane disappears. On normal exit of the final shell, `on_last_exit` chooses between hiding the empty workspace, quitting or starting a new shell. Explicitly closing the last pane destroys the window. Window close and hide preserve all running sessions. The close shortcut requests confirmation before removing a pane.
- `terminal.rs` implements literal case-insensitive scrollback search and HTTP(S) link handling. `config.rs` merges defaults with user TOML. `preferences.rs` edits specific fields and validates the result before saving. `style.css` supplies the toolbar and overlay styles.

## Session state

`src/workspace/session.rs` serializes the pane tree, split ratios, focus indices and local directories. It tracks shell PIDs from VTE spawn callbacks and reads Linux `/proc/<pid>/cwd`. A one-second timer saves changed snapshots by private file replacement. Explicit close removes the corresponding subtree. Save and quit freezes the snapshot before destroying the window. Restoration only launches default shells.

## Wayland

Layer Shell is initialized before mapping the surface. The overlay uses on-demand keyboard focus so other apps can accept input. Fullscreen anchors all four edges and ignores reserved space. It skips the slide to avoid resizing panes during animation. Standard windows use GTK fullscreen. Tab moves update the header strip and the ordered list used for navigation and session storage. Hiding unmaps the surface. `slide.rs` moves the top margin over time without resizing terminals. A second toggle reverses direction.

The fallback is a conventional GTK window. Set `DUSK_WINDOWED=1` before the first launch to test it. The compositor controls placement and focus. Runtime detection still requires the Layer Shell library to be installed.

See [workspace controls](workspace.md) and [test goals](roadmap.md).
