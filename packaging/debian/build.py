#!/usr/bin/env python3
"""Build a native Debian package with Cargo and dpkg, without sudo."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
APP = "io.github.serchrod.Dusk"
PACKAGE = "dusk-terminal"
REVISION = "8"


def output(*cmd):
    return subprocess.check_output(cmd, text=True).strip()


def run(*cmd):
    subprocess.run(cmd, check=True)


def notices(metadata):
    yield "Dusk\nSource: https://github.com/serchrod/dusk\n"
    license_path = ROOT / "LICENSE"
    if license_path.is_file():
        yield license_path.read_text()
    else:
        yield "Dusk has no project license file in this source snapshot."
    yield "\nThird-party Rust components (including build dependencies)\n"
    for crate in sorted(metadata["packages"], key=lambda p: p["name"]):
        if crate["id"] == metadata["resolve"]["root"]:
            continue
        name = crate["name"]
        yield f"\n{name} {crate['version']} — {crate['license']}"
        directory = Path(crate["manifest_path"]).parent
        files = [p for p in sorted(directory.iterdir()) if p.is_file() and
                 p.name.lower().startswith(("license", "copying", "notice"))]
        if not files and name in ("gtk4-layer-shell", "gtk4-layer-shell-sys"):
            files = [HERE / "gtk-layer-license"]
        if not files and crate["license"] == "Apache-2.0":
            yield "See /usr/share/common-licenses/Apache-2.0"
        elif not files:
            raise RuntimeError(f"Review missing license text for {name}")
        for file in files:
            yield file.read_text()


def main():
    os.chdir(ROOT)
    os.umask(0o022)
    arch = output("dpkg", "--print-architecture")
    host = next(line.split()[1] for line in output("rustc", "-vV").splitlines()
                if line.startswith("host:"))
    os.environ["DUSK_DEB_REVISION"] = REVISION
    run("cargo", "build", "--release", "--locked")
    meta = json.loads(output("cargo", "metadata", "--format-version", "1",
                             "--locked", "--filter-platform", host))
    version = next(p["version"] for p in meta["packages"]
                   if p["id"] == meta["resolve"]["root"])
    target = Path(meta["target_directory"])
    dest = target / "debian"
    dest.mkdir(exist_ok=True)
    artifact = dest / f"{PACKAGE}_{version}-{REVISION}_{arch}.deb"
    with tempfile.TemporaryDirectory(dir=dest) as work:
        base = Path(work)
        pkg = base / "root"
        binary = pkg / "usr/bin/dusk"
        docs = pkg / "usr/share/doc" / PACKAGE
        entry = pkg / "usr/share/applications" / f"{APP}.desktop"
        icon = pkg / "usr/share/icons/hicolor/scalable/apps" / f"{APP}.svg"
        for directory in (binary.parent, docs / "examples", entry.parent,
                          icon.parent, pkg / "DEBIAN", base / "debian"):
            directory.mkdir(parents=True, exist_ok=True)
        run("install", "-m755", target / "release/dusk", binary)
        run("strip", "--strip-unneeded", binary)
        for source, path in [(HERE / entry.name, entry), (HERE / icon.name, icon),
                             (ROOT / "docs/workspace.md", docs / "workspace.md"),
                             (ROOT / "config.toml", docs / "examples/config.toml")]:
            run("install", "-m644", source, path)
        # dpkg removes this package-owned link on remove, not only on purge.
        startup = pkg / "usr/share/dusk/dusk-autostart.desktop"
        link = pkg / "etc/xdg/autostart" / f"{APP}.desktop"
        startup.parent.mkdir(parents=True)
        link.parent.mkdir(parents=True)
        run("install", "-m644", HERE / startup.name, startup)
        link.symlink_to(os.path.relpath(startup, link.parent))
        run("desktop-file-validate", entry, startup)
        (docs / "copyright").write_text("\n".join(notices(meta)) + "\n")
        os.chdir(base)
        (base / "debian/control").write_text(
            f"Source: {PACKAGE}\n\nPackage: {PACKAGE}\nArchitecture: any\n")
        deps = output("dpkg-shlibdeps", "-O", binary).removeprefix("shlibs:Depends=")
        if not deps or "libvte" not in deps or "layer-shell" not in deps:
            raise RuntimeError(f"Unexpected dependency list: {deps}")
        size = output("du", "-sk", pkg / "usr").split()[0]
        (pkg / "DEBIAN/control").write_text(f"""Package: {PACKAGE}
Version: {version}-{REVISION}
Section: utils
Priority: optional
Architecture: {arch}
Maintainer: Dusk maintainers <serchrod@users.noreply.github.com>
Installed-Size: {size}
Depends: {deps}
Homepage: https://github.com/serchrod/dusk
Description: Wayland drop-down terminal with tabs and split panes
 Dusk uses GTK and VTE to provide a toggleable terminal with persistent
 layouts and a standard window fallback. Bind dusk toggle to a shortcut.
""")
        run("dpkg-deb", "--root-owner-group", "--build", pkg, artifact)
    print(artifact)


if __name__ == "__main__":
    main()
