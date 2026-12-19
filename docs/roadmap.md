# Dusk roadmap

These milestones describe planned behavior. Check off each item after verifying it.

## 1. Interactive shell on Wayland

- [ ] Open a standard GTK4 window with a VTE terminal on COSMIC using `GDK_BACKEND=wayland cargo run`.
- [ ] Start the user's shell, run `pwd`, resize the window and verify text input and scrolling.
- [ ] Verify that `exit` ends the single-session application and a failed shell launch gives a useful error.

## 2. Drop-down on COSMIC

- [ ] Select Layer Shell when available. Verify top-edge placement and that maximized applications retain their work area.
- [ ] Route show, hide and toggle to one instance. Verify that repeated show or hide commands are idempotent.
- [ ] Bind a shortcut to toggle. Run `echo $$` in a POSIX shell, hide and restore the terminal, then compare the PID and scrollback. Verify that another application receives keyboard input while Dusk is hidden.
- [ ] Confirm that hiding a stopped instance starts no shell and that a shell exiting while hidden leaves no stale window.

## 3. Portability and packaging

- [ ] Force standard window mode on COSMIC and repeat the session checks.
- [ ] Test on GNOME Wayland without extensions and on a second Layer Shell desktop such as KDE Plasma. Record focus and placement differences.
- [ ] Install a native package on a clean system without Rust. Verify the shortcut works from outside the source directory.

## Later work

Consider TOML settings for height and font, multiple monitors, tabs and an optional GNOME Shell extension. Evaluate each against the [architecture](architecture.md) before expanding scope.
