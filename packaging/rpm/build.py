#!/usr/bin/env python3
"""Build only the x86_64 Dusk RPM. Run with python3 packaging/rpm/build.py."""
import json
import os
from pathlib import Path
import platform
import re
import runpy
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ASSETS = HERE.parent / "debian"
APP = "io.github.serchrod.Dusk"


def output(*cmd):
    return subprocess.check_output(cmd, text=True).strip()


def run(*cmd):
    subprocess.run(cmd, check=True)


def main():
    os.chdir(ROOT)
    os.umask(0o022)
    if platform.machine() != "x86_64":
        raise SystemExit("This RPM targets native x86_64 builds.")
    run("cargo", "build", "--release", "--locked")
    host = next(line.split()[1] for line in output("rustc", "-vV").splitlines()
                if line.startswith("host:"))
    meta = json.loads(output("cargo", "metadata", "--format-version", "1",
                             "--filter-platform", host, "--locked"))
    version = next(p["version"] for p in meta["packages"]
                   if p["id"] == meta["resolve"]["root"])
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise SystemExit("Expected a numeric major.minor.patch version")
    target = Path(meta["target_directory"])
    dest = target / "rpm"
    dest.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target) as tmp:
        work = Path(tmp)
        stage = work / "payload"
        binary = stage / "usr/bin/dusk"
        entry = stage / "usr/share/applications" / f"{APP}.desktop"
        icon = stage / "usr/share/icons/hicolor/scalable/apps" / f"{APP}.svg"
        startup = stage / "usr/share/dusk/dusk-autostart.desktop"
        link = stage / "etc/xdg/autostart" / entry.name
        docs = stage / "usr/share/doc/dusk-terminal"
        for path in (binary, entry, icon, startup, link, docs / "examples/config.toml"):
            path.parent.mkdir(parents=True, exist_ok=True)
        run("install", "-m755", target / "release/dusk", binary)
        run("strip", "--strip-unneeded", binary)
        for path in (entry, icon, startup):
            run("install", "-m644", ASSETS / path.name, path)
        link.symlink_to(os.path.relpath(startup, link.parent))
        run("desktop-file-validate", entry, startup)
        shutil.copyfile(ROOT / "docs/workspace.md", docs / "workspace.md")
        shutil.copyfile(ROOT / "config.toml", docs / "examples/config.toml")
        # Reuse the notice generator without executing the Debian build.
        notices = runpy.run_path(str(ASSETS / "build.py"))["notices"]
        (docs / "copyright").write_text("\n".join(notices(meta)))
        db = work / "rpmdb"
        db.mkdir()
        run("rpmbuild", "-bb", "--define", f"_topdir {work}",
            "--define", f"_dbpath {db}", "--define", f"stage {stage}",
            "--define", f"dusk_version {version}", HERE / "dusk.spec")
        rpm, = (work / "RPMS").glob("x86_64/dusk-terminal-*.rpm")
        deps = output("rpm", "--dbpath", db, "-qpR", rpm)
        for lib in ("libgtk-4.so.1", "libgtk4-layer-shell.so.0", "libvte-2.91-gtk4.so.0"):
            if lib not in deps:
                raise RuntimeError(f"Missing RPM dependency: {lib}")
        shutil.copy2(rpm, dest / rpm.name)
        print(dest / rpm.name)


if __name__ == "__main__":
    main()
