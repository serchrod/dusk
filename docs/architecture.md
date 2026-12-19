# Dusk architecture

This is a design for the first Linux release. The current entry point is a standalone Rust starter in `src/main.rs`.

## Application and session

Use a single GTK application instance on the user session bus. Route later invocations to that instance through GApplication actions or command-line handling. The proposed commands are `dusk show`, `dusk hide` and `dusk toggle`. Bind a desktop shortcut to `dusk toggle` so the compositor handles the global key.

The primary instance owns a window containing a VTE terminal widget. VTE handles the pseudoterminal, terminal emulation and rendering. Spawn the user's shell once, asynchronously, using an argument vector. Keep the widget and window alive while hidden.

| Event | Intended result |
| --- | --- |
| Show or toggle while stopped | Create the window, start one shell and show it |
| Hide while stopped | Exit without creating a shell |
| Show while visible or hide while hidden | Leave the session unchanged |
| Toggle while running | Change visibility and retain the same shell |
| Shell exits while hidden or visible | Release the finished session and quit the single-session app |

Keep GTK callbacks short. Surface spawn failures to the user and allow a fresh launch. Decide how to confirm explicit quit with active processes before adding a quit action.

## Window selection

Probe Layer Shell support on the active display before realizing the GTK window. Select the window behavior independently of the terminal widget.

- **Layer Shell** — Initialize the surface before mapping it. Anchor the top, left and right edges, choose an overlay layer and avoid reserving desktop space. Test keyboard focus when shown and release it when hidden.
- **Standard GTK window** — Present a normal window and let the compositor place it. Focus requests may be declined. Use this path on GNOME Wayland when Layer Shell is absent. A future GNOME Shell extension could provide closer integration.

Provide a way to force the standard path during development so both modes can be tested on COSMIC. A runtime capability check handles missing protocol support. A missing dynamically linked library can prevent startup before that check, so packages must include the required runtime dependencies.

## Proposed code boundaries

| Module | Responsibility |
| --- | --- |
| main | Application lifecycle, action dispatch and single-instance routing |
| terminal | VTE creation, shell spawning and child exit |
| window | Visibility, focus and widget ownership |
| platform | Capability detection and surface setup |
| config | Future Serde/TOML settings, defaults and validation |

Start with one session. Add configuration after the visibility lifecycle works. Keep desktop-specific behavior out of shell management.

## Design references

[GTK for Rust](https://gtk-rs.org/gtk4-rs/stable/latest/docs/gtk4/), [VTE4 bindings](https://docs.rs/vte4/), [GTK4 Layer Shell bindings](https://docs.rs/gtk4-layer-shell/) and [GApplication](https://docs.gtk.org/gio/class.Application.html).
