#!/usr/bin/env python3
"""Usage: scripts/third-party-licenses.py <output-file>

Collects the license texts of every crate and font that ends up in the
released binaries. Crates published without one use the text of their repository,
kept in assets/licenses under the repository name; the script fails when that is
missing too.
"""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RELEASE_TARGETS = (
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "x86_64-unknown-linux-gnu",
    "x86_64-pc-windows-msvc",
)
LICENSE_PREFIXES = ("license", "licence", "copying", "copyright", "notice", "unlicense", "ofl", "ufl")
FONT_FOLDER = "fonts"
FONT_LICENSE_SUFFIX = ".txt"
SOURCE_SUFFIXES = (".rs", ".py", ".toml", ".json", ".html")
FONT_LICENSES = {"Inter (font)": ROOT / "assets/fonts/LICENSE-Inter.txt"}
REPOSITORY_LICENSES = ROOT / "assets/licenses"
SEPARATOR = "=" * 78


def metadata(target):
    command = ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target]
    return json.loads(subprocess.check_output(command, cwd=ROOT))


def runtime_packages(document):
    nodes = {node["id"]: node for node in document["resolve"]["nodes"]}
    pending = list(document["workspace_members"])
    reached = set()
    while pending:
        current = pending.pop()
        if current in reached:
            continue
        reached.add(current)
        pending.extend(
            dependency["pkg"]
            for dependency in nodes[current]["deps"]
            if any(kind["kind"] is None for kind in dependency["dep_kinds"])
        )
    return [package for package in document["packages"] if package["id"] in reached and package["source"]]


def is_license(path):
    if path.parent.name == FONT_FOLDER and path.suffix == FONT_LICENSE_SUFFIX:
        return True
    return path.name.lower().startswith(LICENSE_PREFIXES) and path.suffix.lower() not in SOURCE_SUFFIXES


def license_files(package):
    folder = Path(package["manifest_path"]).parent
    found = {path for path in folder.rglob("*") if path.is_file() and is_license(path)}
    if package.get("license_file"):
        found.add(folder / package["license_file"])
    return sorted(found)


def repository_license(package):
    owner_and_name = (package["repository"] or "").split("github.com/")[-1].split("/")
    name = owner_and_name[1] if len(owner_and_name) > 1 else package["name"]
    path = REPOSITORY_LICENSES / f"{name}.txt"
    return [path] if path.is_file() else []


def read(path):
    return path.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip()


def collect():
    packages = {
        (package["name"], package["version"]): package
        for target in RELEASE_TARGETS
        for package in runtime_packages(metadata(target))
    }
    users_by_text = {}
    missing = []
    for (name, version), package in sorted(packages.items()):
        texts = [read(path) for path in license_files(package) or repository_license(package)]
        if not texts:
            missing.append(f"{name} {version} ({package['license']}) {package['repository']}")
        for text in dict.fromkeys(texts):
            users_by_text.setdefault(text, []).append(f"{name} {version} ({package['license']})")
    for name, path in FONT_LICENSES.items():
        users_by_text.setdefault(read(path), []).append(name)
    return users_by_text, missing


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    users_by_text, missing = collect()
    if missing:
        sys.exit("no license text found for:\n  " + "\n  ".join(missing))
    sections = ["Requestor includes the following third-party software and fonts."]
    for text, users in sorted(users_by_text.items(), key=lambda entry: entry[1][0]):
        sections.append("\n".join([SEPARATOR, *users, SEPARATOR, "", text]))
    Path(sys.argv[1]).write_text("\n\n".join(sections) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
