# Building Dusk one behavior at a time

Run each command from the repository root. Stop after each goal and check what changed before adding another dependency.

## 1. Follow a Rust program from source to output

The original starter printed a greeting and returned. To see it without changing your checkout, run `git show HEAD:src/main.rs` if the window changes are still uncommitted. The current version runs a GTK event loop.

**Try it** — Compare `cargo check` with `cargo run`. Which command opens a window?

## 2. Keep a window open

GTK needs two pieces. Your operating system supplies GTK and its development files. Cargo supplies the Rust bindings that call GTK. On Pop!_OS, prepare this step with

```sh
sudo apt install pkg-config libgtk-4-dev
pkg-config --modversion gtk4
```

We used `cargo add gtk4` to add the bindings to Cargo.toml. This earlier example shows the window before adding VTE. The current code includes the shell.

```rust
use gtk4::prelude::*;
use gtk4::{Application, ApplicationWindow, glib};

fn main() -> glib::ExitCode {
    let app = Application::builder()
        .application_id("io.github.serchrod.Dusk")
        .build();

    app.connect_activate(|app| {
        let window = ApplicationWindow::builder()
            .application(app)
            .title("Dusk")
            .default_width(800)
            .default_height(400)
            .build();
        window.present();
    });

    app.run()
}
```

Run `GDK_BACKEND=wayland cargo run`. The example above produces an empty window titled Dusk. Close it and check that the prompt returns.

**Why it stays open** — `connect_activate` registers a callback. The expression `|app| { ... }` is a Rust closure that GTK calls on activation. The final expression `app.run()` starts the event loop and eventually returns the exit code from `main`.

**Try it** — Change the title and width. Predict when the callback runs by adding a print statement inside it and another just before `app.run()`.

## 3. Put a shell inside the window

Add VTE and spawn a shell asynchronously. Run `pwd`, resize the window, then type `exit`. Check that the application closes. VTE draws terminal output while the shell interprets your commands.

## 4. Hide the window without ending the shell

Reuse the same window on activation. Add show, hide and toggle actions. In Bash, run `echo $$` before and after hiding. The number identifies your shell process and should stay the same.

## 5. Make it drop down

Use Layer Shell to anchor the window on COSMIC. Bind a desktop shortcut to toggle it. Check keyboard focus after hiding it, then repeat the session test in standard window mode.

See the [roadmap](roadmap.md) for the complete acceptance checks.
