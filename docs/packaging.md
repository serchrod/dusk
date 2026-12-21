# Debian packages

## Install and remove

Download the package matching your architecture. Check it with `dpkg --print-architecture`. The first build targets amd64 and was tested on Pop!_OS 26.04. From the download directory, run

```sh
sudo apt install ./dusk-terminal_0.1.0-8_amd64.deb
dusk show
```

APT needs compatible GTK4, VTE for GTK4 and GTK4 Layer Shell runtime packages. If APT cannot resolve a version, use a compatible distribution or build on that release. Standard window mode still needs the Layer Shell shared library. The terminal uses the available font fallback if Fira Mono is missing.

Before upgrading, finish running jobs and choose **Save and quit**. F12 hides the window and leaves the current executable running. Reinstalling a package can leave an older process answering F12. Check the running version at the bottom of the sessions menu after reopening Dusk. Starting with 0.1.0-8, Dusk shows a warning when the running executable has been replaced on disk.

The launcher appears as Dusk. Bind F12 to `/usr/bin/dusk toggle` in desktop settings. When switching from a development build, quit it first using **Save and quit**. Both builds use the same application ID. Installation leaves existing shortcuts and user settings untouched.

The optional sample is in `/usr/share/doc/dusk-terminal/examples/config.toml`. To uninstall, run `sudo apt remove dusk-terminal`. Personal configuration and saved workspace data remain in your home directory.

## Login behavior

The package installs an [XDG Autostart](https://specifications.freedesktop.org/autostart/latest/) entry at `/etc/xdg/autostart/io.github.serchrod.Dusk.desktop` linking to the packaged desktop file in `/usr/share/dusk`. Desktops honoring the entry run `/usr/bin/dusk startup` at login. Dusk holds a single background instance without opening a window or restoring shells until first use. Repeating the startup command leaves a running workspace alone.

To disable the resident instance, set `start_at_login = false` before the first table in your TOML configuration. The startup command then returns immediately. This preference applies at the next login. Running `dusk show` and `dusk toggle` still works.

APT removes the package-owned entry with `sudo apt remove dusk-terminal`. No uninstall script edits home directories. Manually created shortcuts, per-user startup overrides and already-running processes are separate. Use **Save and quit** before uninstalling to preserve your layout and exit.

## Build a package

On the build computer, use native stable Rust with Cargo and the committed lockfile. Install the packaging tools and GTK development libraries. From the repository root run

```sh
sudo apt install build-essential pkg-config python3 dpkg-dev desktop-file-utils libgtk-4-dev libvte-2.91-gtk4-dev libgtk4-layer-shell-dev
python3 packaging/debian/build.py
```

The script builds the release executable, strips the staged copy, collects dependency notices, validates the desktop entry, and generates runtime dependencies with dpkg-shlibdeps. It writes a root-owned archive under Cargo’s target/debian directory without root privileges. It uses the version in Cargo.toml, Debian revision 8, and the host architecture. Use a native build environment without cross-compilation overrides.

## Release checks

```sh
cd target/debian
dpkg-deb --info dusk-terminal_0.1.0-8_amd64.deb
apt-get -s install ./dusk-terminal_0.1.0-8_amd64.deb
sha256sum dusk-terminal_0.1.0-8_amd64.deb > SHA256SUMS
```

Before publishing, verify the maintainer address and add the project license you intend to grant. Review dependency notices after updating Cargo.lock. The GTK Layer Shell bindings notice comes from pentamassiv/gtk4-layer-shell-gir commit c9ff4ba89735403e343c3503caf99e2dccdf4e16. Test a real installation, toggle and removal on a clean machine for each supported release.
