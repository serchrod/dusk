# Dusk

**Your shell, one keystroke away.**

Dusk is a drop-down terminal for Linux Wayland desktops, written in Rust and inspired by Guake. The goal is to let you bring a shell down from the top of the screen, start a long-running command, and hide the terminal while the command keeps running. Press the shortcut again to return to the same session.

**Preview** — Organize shells in tabs and resizable panes. Search scrollback, launch named profiles and switch between Afterglow, Tide and Orchard using the toolbar.

Choose **Duplicate Tab** from the menu or press **Ctrl+Shift+D** to start a fresh shell in the focused pane’s local directory. Press **F11** for fullscreen. Drag a tab title to reorder tabs. Right-click a pane for **Copy**, **Paste** and **Select All** (VTE 0.76 or newer). Press **Ctrl+Shift+T** for a tab, **Ctrl+Shift+E** for a side-by-side split or **Ctrl+Shift+H** for a stacked split. [See all shortcuts and settings](docs/workspace.md).

## Install a local Debian package

With the amd64 package in your current directory, run

```sh
sudo apt install ./dusk-terminal_0.1.0-8_amd64.deb
```

Before upgrading, finish running jobs and choose **Save and quit**. Check the running version at the bottom of the sessions menu after relaunching.

Open **Dusk** from your application menu or run `dusk show`. Set a custom desktop shortcut for F12 to `/usr/bin/dusk toggle`. No Rust toolchain is needed. APT resolves the runtime libraries where available. See [Debian packages](docs/packaging.md) for build and compatibility details.

## Start hidden at login

The Debian package registers Dusk with XDG Autostart. It waits in the background until you show it. No shell starts and no keyboard focus is requested at login. Set `start_at_login = false` at the top of `~/.config/dusk/config.toml` to opt out from the next login. Removing the package removes its startup entry. [Startup and removal details](docs/packaging.md#login-behavior).

## Session recovery

Tabs, nested panes and local working directories reopen on the next launch. Use **Save and quit** to stop Dusk and keep the layout. Use the **×** inside a tab to close it. A single shell with no detected child processes closes immediately. Multiple panes and detected jobs require confirmation. The last normal close clears the saved layout. [Recovery details](docs/workspace.md#restoring-a-workspace).

## Commands

After building, run these from the repository root. The first launch stays in the foreground, so use another terminal for subsequent commands.

```sh
./target/debug/dusk show
./target/debug/dusk hide
./target/debug/dusk toggle
./target/debug/dusk new-tab
./target/debug/dusk split-right
./target/debug/dusk split-down
./target/debug/dusk reload
```

For a desktop shortcut, bind the absolute path to the binary followed by `toggle`. GTK forwards commands to the existing instance on your session bus.

## Appearance

Dusk reads `~/.config/dusk/config.toml` (or `$XDG_CONFIG_HOME/dusk/config.toml`) each time it opens. Start with the [Afterglow theme](config.toml) or set just the fields you want.

```toml
height = 460
animation_ms = 180
font = "Fira Mono"
font_size = 12
opacity = 0.94
background = "#151522"
foreground = "#ECEAF6"
cursor = "#FFBC92"
selection = "#494369"
```

Use the gear button or edit the file. Dusk watches the configuration directory and reloads on opening. No rebuild is needed. Height is in logical pixels (120–8192), font size is in points (6–72), and opacity ranges from 0.0 (clear) to 1.0 (solid). Text stays opaque. Choose an installed font family. The cursor color also sets the bottom accent line.

Colors use six-digit RGB hex strings. The optional `palette` array takes 16 ANSI colors in the order shown in the theme file. Missing fields inherit bundled values. If a setting is invalid, Dusk keeps the previous theme or uses bundled defaults on startup and shows the error in the window.

## Slide animation

Set `animation_ms` in `~/.config/dusk/config.toml` to the duration of each slide in milliseconds. Try `100` for a quick transition, `180` for the default, or `300` for a slower glide. Valid values are integers from 0 to 2000. Set it to `0` for an instant toggle.

Settings reload on opening. Press F12 during a slide to reverse it. Fullscreen overlays, standard windows and GTK sessions with animations disabled switch instantly.

## Window modes

Dusk requests a top-edge overlay on desktops supporting Layer Shell. Otherwise it opens a standard GTK window. To force a standard window, choose **Save and quit** and launch with `DUSK_WINDOWED=1 cargo run`. The overlay requests focus on demand. Click another app to copy text while Dusk stays visible. Depending on your desktop, you may need to click a pane after opening Dusk. Bind F12 to toggle it. If the compositor passes F12 through, the overlay handles it locally. In standard window mode, the desktop controls focus.

## Run the current code

Use a current stable Rust toolchain with Cargo. On Pop!_OS 26.04, install the GTK4 development files.

```sh
sudo apt install pkg-config libgtk-4-dev libvte-2.91-gtk4-dev libgtk4-layer-shell-dev
```

From the repository root, launch Dusk in a Wayland session.

```sh
GDK_BACKEND=wayland cargo run
```

Type `exit` to end one shell. The last shell exit hides Dusk by default. F12 then starts a fresh shell. Set `on_last_exit = "quit"` or `on_last_exit = "restart"` to change this behavior. [Details](docs/workspace.md#last-shell-exit).

## Learn by building

Follow the [step-by-step guide](docs/learning.md) from the Rust starter to a drop-down terminal.

## Contributing

Start with the [roadmap](docs/roadmap.md) for milestones and acceptance tests. The [repository guide](AGENTS.md) covers coding conventions and verification commands. When reporting window behavior, include your desktop environment, compositor version, and steps to reproduce it.
