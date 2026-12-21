# Using Dusk

Press F12 to show your workspace. Click a pane if your desktop leaves focus in the previous app. You can click outside Dusk and copy text while it stays visible.

Drag a tab title onto another tab to move it to that position. The saved workspace remembers the order. Use F11 or the fullscreen button to fill the screen, then use it again to restore the configured size.

Use the plus button for another shell or either split button to keep two commands in view. Drag the divider to resize the panes. Click a pane to focus it. The highlighted tab identifies the current session group.

## Mouse controls

Right-click inside any pane to **Copy**, **Paste** or **Select All**. Copy requires a selection. Paste uses the system clipboard and targets the pane you clicked. For applications that capture mouse input, use Ctrl+Shift+C and Ctrl+Shift+V.

## Keyboard reference

| Shortcut | Action | TOML key |
| --- | --- | --- |
| F11 | Toggle fullscreen | fullscreen |
| Ctrl+Shift+Page Up / Page Down | Move tab left / right | move-tab-left / move-tab-right |
| Ctrl+Shift+D | Duplicate tab in the focused pane’s directory | duplicate-tab |
| Ctrl+Shift+T | New tab | new-tab |
| Ctrl+Page Up / Page Down | Previous / next tab | prev-tab / next-tab |
| Ctrl+Shift+E / H | Split to the right / below | split-right / split-down |
| Alt+Right / Left | Next / previous pane | pane / back-pane |
| Ctrl+Shift+W | Ask to close the current pane | close |
| Ctrl+Shift+C / V | Copy selection / paste clipboard | copy / paste |
| Ctrl+Shift+F | Find literal text in the active pane | find |
| Enter / Shift+Enter | Next / previous match while searching | |
| Ctrl++ / Ctrl+- / Ctrl+0 | Zoom in / out / reset per pane | in / out / reset |
| Escape | Dismiss search, error or confirmation | |
| Ctrl+click | Open an HTTP or HTTPS link in the default browser | |

The two-page button beside **+** and the **Duplicate Tab** menu item both open a single fresh shell in the focused pane’s current local directory. It leaves the original tab untouched. Running commands, SSH connections and split layouts stay in the original tab. If Dusk cannot read the directory, it shows a message and leaves the tab list unchanged.

F12 hides the entire workspace. Running shells survive until they exit or you close their panes. Explicitly closing the final pane with × or Ctrl+Shift+W quits Dusk. Use the × inside a tab to close it without selecting it. A single default shell with no detected children closes immediately. Split tabs, running jobs and unknown process states require confirmation. Ctrl+Shift+W closes only one pane. Closing a pane can interrupt running commands. Use Enter to confirm or Escape to cancel.

## Last shell exit

Set this option near the top of `~/.config/dusk/config.toml`, before any bracketed tables.

```toml
on_last_exit = "hide"
```

| Value | Behavior after the last shell exits normally |
| --- | --- |
| `hide` (default) | Hide Dusk and wait for F12 to start a fresh shell. |
| `quit` | End the Dusk process. |
| `restart` | Immediately start the default shell. Repeated exits within one second pause automatic restarts and hide Dusk. |

The setting applies to normal exits such as `exit` or Ctrl+D. Other tabs and panes keep running. To preserve a layout for next time, choose **Save and quit** before exiting your shells.

## Restoring a workspace

Leave Dusk running or hidden when you restart your computer. The first launch after login restores your last saved tabs, pane layout, approximate divider positions, selected tab and focused pane in each tab. To end Dusk deliberately and keep the layout, choose **Save and quit** in the menu and confirm. To start fresh, close all tabs normally.

Dusk checks local process directories once per second and when hiding. Changes are saved privately to `$XDG_STATE_HOME/dusk/session.toml` (normally `~/.local/state/dusk/session.toml`). Recent changes may be lost on unexpected shutdown. This file contains local paths. A malformed file is kept in place and autosave pauses until you move or repair it and restart Dusk.

Each pane starts a fresh default shell. Missing directories fall back to home. Running programs, SSH connections, remote paths, scrollback and shell variables are not restored. Profiles and previous commands are never replayed.

## Appearance and launchers

Use the gear button to choose a preset, change size, adjust opacity and set the slide duration. Save writes to `~/.config/dusk/config.toml` and preserves unrelated keys. External edits reload automatically when the directory exists at startup. Use `dusk reload` to force a refresh.

The following example shows optional settings. Keep the general settings above the bracketed tables. The bundled [config.toml](../config.toml) contains the full color palette.

```toml
theme = "tide"
width_percent = 92
height_percent = 45
scrollback = 30000
cursor_shape = "beam"
cursor_blink = true
# monitor = "DP-1"

[profiles]
Bash = ["/bin/bash", "-l"]
# Server = ["ssh", "my-host"]

[shortcuts]
new-tab = "<Control><Shift>n"
pane = "<Alt>Right"
```

- Select `afterglow` for custom colors. `tide` and `orchard` override the main background, text, cursor and selection. The ANSI palette remains configurable.
- Overlay width accepts 25–100 percent. Height accepts 15–100 percent, or 0 to use logical pixels. Changing pixel height from the gear switches back to pixels. Optional `monitor` uses a connector name on the next show. Without a match, the compositor chooses an output. Percentage calculations can use the first display before mapping.
- Scrollback is in lines per pane, from 0 to 1,000,000. Reducing this can discard existing history. Cursor shapes are `block`, `beam` and `underline`.
- The menu lists launchers under `[profiles]`. Each array holds an executable and separate arguments. No shell expansion is performed. Use trusted commands and keep credentials out of this file.
- Shortcuts use GTK accelerator names. Set an action to an empty string to disable its default. Tooltips show defaults. The desktop controls the global F12 binding.
