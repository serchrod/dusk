# Working on Dusk

Read [README.md](README.md), [architecture](docs/architecture.md), and the [roadmap](docs/roadmap.md) before changing behavior. Check Cargo.toml and src/ for the actual implementation. The roadmap describes future work.

## Scope and conventions

- Build a Linux Wayland drop-down terminal. Test COSMIC first and preserve a standard GTK window for desktops without Layer Shell.
- Use Rust 2024 and stable Rust. Prefer GTK4, VTE4 and gtk4-layer-shell through compatible Rust bindings. Check that the bindings use compatible GTK and GLib versions when adding them.
- Add modules and dependencies when a feature needs them. Keep policy decisions testable without a display. Avoid desktop-name checks when a capability probe exists.
- Keep GTK and VTE objects on the GTK main thread. Use asynchronous child spawning. Report startup and configuration errors with context instead of panicking.
- Hiding the terminal must preserve the child process. Treat quitting, window close and child exit as distinct events. Test with a disposable shell.
- Keep Cargo.lock under version control for this binary. Leave target/ ignored. Never commit local settings or terminal transcripts.

## Verify changes

For Rust changes run the relevant checks from the repository root.

```sh
cargo fmt --all -- --check
cargo check
cargo clippy --all-targets -- -D warnings
cargo test
```

For UI changes, exercise the relevant [roadmap checks](docs/roadmap.md) in a Wayland session. Report the desktop, backend and checks actually run. Flag missing display access or unavailable toolchains. A successful build alone does not verify focus or placement.

For documentation changes, check relative links and commands against the current tree. Update the README when user-visible behavior changes. Record changes to desktop support assumptions in the architecture guide.
