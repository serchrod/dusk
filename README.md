# Dusk

**Your shell, one keystroke away.**

Dusk is a drop-down terminal for Linux Wayland desktops, written in Rust and inspired by Guake. The goal is to let you bring a shell down from the top of the screen, start a long-running command, and hide the terminal while the command keeps running. Press the shortcut again to return to the same session.

> **Early development** — The current binary prints `Hello, world!` and exits. The first milestone is an interactive shell in a native Wayland window.

## Planned behavior

- Bind a desktop shortcut to `dusk toggle` to show or hide the terminal.
- Use `dusk show` and `dusk hide` from scripts without having to track whether the window is visible.
- Keep the shell, working directory, and scrollback intact while the window is hidden.
- Return keyboard focus to the desktop when the terminal disappears.

## Desktop support goals

Dusk will use GTK4 for the window and VTE for terminal emulation. Window placement will depend on the Wayland protocols available in the current session.

| Desktop | Planned behavior |
| --- | --- |
| COSMIC | First test target for a top-edge overlay using Wayland Layer Shell |
| KDE Plasma and other Layer Shell desktops | Same overlay where supported, with placement and focus tested per desktop |
| GNOME Wayland and desktops without Layer Shell | Standard GTK window with desktop-controlled placement |

An optional GNOME Shell extension is under consideration for full drop-down behavior. See the [architecture guide](docs/architecture.md) for details.

## Run the current code

Use stable Rust 1.85 or newer with Cargo. From the repository root, run

```sh
cargo run
```

The starter has no graphical dependencies. To prepare for GTK4, VTE and Layer Shell development on Pop!_OS 26.04, install the native development packages.

```sh
sudo apt install build-essential pkg-config libgtk-4-dev libvte-2.91-gtk4-dev libgtk4-layer-shell-dev
```

## Contributing

Start with the [roadmap](docs/roadmap.md) for milestones and acceptance tests. The [repository guide](AGENTS.md) covers coding conventions and verification commands. When reporting window behavior, include your desktop environment, compositor version, and steps to reproduce it.
