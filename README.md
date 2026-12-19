# Dusk

**Your shell, one keystroke away.**

Dusk is a drop-down terminal for Linux Wayland desktops, written in Rust and inspired by Guake. The goal is to let you bring a shell down from the top of the screen, start a long-running command, and hide the terminal while the command keeps running. Press the shortcut again to return to the same session.

> **Early prototype** — Dusk runs one shell in a VTE terminal. Hiding the window preserves the session. Exiting the shell closes Dusk.

## Commands

After building, run these from the repository root. The first launch stays in the foreground, so use another terminal for subsequent commands.

```sh
./target/debug/dusk show
./target/debug/dusk hide
./target/debug/dusk toggle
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

Save the file, then hide and reopen Dusk with F12. No rebuild is needed. Height is in logical pixels (120–8192), font size is in points (6–72), and opacity ranges from 0.0 (clear) to 1.0 (solid). Text stays opaque. Choose an installed font family. The cursor color also sets the bottom accent line.

Colors use six-digit RGB hex strings. The optional `palette` array takes 16 ANSI colors in the order shown in the theme file. Missing fields inherit bundled values. If a setting is invalid, Dusk keeps the previous theme or uses bundled defaults on startup and writes the error to stderr.

## Slide animation

Set `animation_ms` in `~/.config/dusk/config.toml` to the duration of each slide in milliseconds. Try `100` for a quick transition, `180` for the default, or `300` for a slower glide. Valid values are integers from 0 to 2000. Set it to `0` for an instant toggle.

Settings reload on opening. Press F12 during a slide to reverse it. The overlay releases keyboard focus at the end of the closing slide. Standard windows and GTK sessions with animations disabled switch instantly.

## Window modes

Dusk requests a top-edge overlay on desktops supporting Layer Shell. Otherwise it opens a standard GTK window. To force a standard window, quit the shell and launch with `DUSK_WINDOWED=1 cargo run`. The overlay keeps keyboard focus until hidden. Bind F12 to toggle it. If the compositor passes F12 through, the overlay handles it locally. In standard window mode, the desktop controls focus.

## Run the current code

Use a current stable Rust toolchain with Cargo. On Pop!_OS 26.04, install the GTK4 development files.

```sh
sudo apt install pkg-config libgtk-4-dev libvte-2.91-gtk4-dev libgtk4-layer-shell-dev
```

From the repository root, launch Dusk in a Wayland session.

```sh
GDK_BACKEND=wayland cargo run
```

Type `exit` in Dusk to end the session.

## Learn by building

Follow the [step-by-step guide](docs/learning.md) from the Rust starter to a drop-down terminal.

## Contributing

Start with the [roadmap](docs/roadmap.md) for milestones and acceptance tests. The [repository guide](AGENTS.md) covers coding conventions and verification commands. When reporting window behavior, include your desktop environment, compositor version, and steps to reproduce it.
