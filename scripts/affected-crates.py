#!/usr/bin/env python3
"""Decides which workspace packages CI checks for a change; prints `key=value` lines and
appends them to $GITHUB_OUTPUT when it is set.

    python3 scripts/affected-crates.py <base> [<head>]

A package is affected when a changed file is under its folder or under a path it reads
from outside it (EXTRA), and so is every workspace package that depends on it, directly
or not. A change to the shared build inputs (GLOBAL) affects all of them; a base that is
missing, all zeros or unknown, or a diff that fails, does too. Files that no package reads
(docs, changelog fragments, scripts CI does not build with) affect none.

Output: packages=-p a -p b, all=true|false, none=true|false, web=true|false (the web
client, built by scripts/build-web.sh).
"""

import json
import os
import subprocess
import sys

# Inputs of every build: a change here checks the whole workspace.
GLOBAL_FILES = {"Cargo.toml", "Cargo.lock", "deny.toml", "clippy.toml", ".clippy.toml",
                "rustfmt.toml", ".rustfmt.toml", ".github/workflows/ci.yml",
                "scripts/affected-crates.py"}
GLOBAL_PREFIXES = (".cargo/", "rust-toolchain")

# Paths outside a package's folder that the package compiles in or its tests read.
EXTRA = {
    "resources/": "dusk_core",
    "CHANGELOG.md": "dusk_core",
    "projects/clients/desktop/src/dev/media/": "dusk_core",
    "docs/api/": "dusk_protocol",
    # The Compact web files are embedded by the server and tested with it.
    "projects/clients/compact/": "dusk_server",
}

# Files the web job builds with besides the packages.
WEB_FILES = {"scripts/build-web.sh"}
WEB_PACKAGE = "dusk_browser"


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout


def workspace():
    """Package name -> folder relative to the root, and package -> its workspace dependents."""
    root = git("rev-parse", "--show-toplevel").strip()
    meta = json.loads(subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"],
        check=True, capture_output=True, text=True, cwd=root).stdout)
    root = os.path.realpath(meta["workspace_root"])
    folders, dependents = {}, {}
    by_folder = {}
    for package in meta["packages"]:
        folder = os.path.relpath(os.path.dirname(os.path.realpath(package["manifest_path"])), root)
        folders[package["name"]] = folder
        by_folder[os.path.realpath(os.path.join(root, folder))] = package["name"]
        dependents.setdefault(package["name"], set())
    for package in meta["packages"]:
        for dep in package["dependencies"]:
            target = by_folder.get(os.path.realpath(dep["path"])) if dep.get("path") else None
            if target:
                dependents[target].add(package["name"])
    return folders, dependents


def changed_files(base, head):
    """The files changed since `base`, or None when they cannot be known."""
    if not base or set(base) == {"0"}:
        return None
    try:
        git("rev-parse", "--verify", "--quiet", base + "^{commit}")
        return [line for line in git("diff", "--name-only", f"{base}...{head}").splitlines() if line]
    except subprocess.CalledProcessError:
        return None


def affected(files, folders, dependents):
    """The affected packages, and whether the web build inputs changed, or None for all."""
    hit, web = set(), False
    for path in files:
        if path in GLOBAL_FILES or path.startswith(GLOBAL_PREFIXES):
            return None, True
        web |= path in WEB_FILES
        for name, folder in folders.items():
            if path.startswith(folder.rstrip("/") + "/"):
                hit.add(name)
        for prefix, name in EXTRA.items():
            if path == prefix or (prefix.endswith("/") and path.startswith(prefix)):
                hit.add(name)
    queue = list(hit)
    while queue:
        for user in dependents[queue.pop()]:
            if user not in hit:
                hit.add(user)
                queue.append(user)
    return hit, web or WEB_PACKAGE in hit


def main():
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    base, head = sys.argv[1], sys.argv[2] if len(sys.argv) == 3 else "HEAD"
    folders, dependents = workspace()
    files = changed_files(base, head)
    packages, web = (None, True) if files is None else affected(files, folders, dependents)
    every = packages is None
    names = sorted(folders) if every else sorted(packages)
    lines = [
        "packages=" + " ".join(f"-p {name}" for name in names),
        f"all={str(every).lower()}",
        f"none={str(not names).lower()}",
        f"web={str(web).lower()}",
    ]
    print("\n".join(lines))
    if os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
            out.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
