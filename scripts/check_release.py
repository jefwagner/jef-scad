"""Check a release before anything is uploaded: PyPI never takes the same file twice.

    python3 scripts/check_release.py source --tag v0.1.0
    python3 scripts/check_release.py files dist

`source` checks the commit: one version in pyproject.toml and Cargo.toml, a tag that is "v"
and that version, and a commit that is on origin/main. Without --tag, for a rehearsal, it
leaves the tag out. `files` checks that dist holds this version's sdist and its five abi3
wheels, and nothing else. Prints every problem and exits with 1 if there are any. It uses
only the standard library and git; .github/workflows/release.yml runs it.
"""

import argparse
import re
import subprocess
import sys
import tomllib
from pathlib import Path

# The platform tag of each wheel. PyPI refuses plain linux_* wheels, so Linux needs manylinux.
PLATFORMS = {
    "Linux x86_64": r"manylinux_\d+_\d+_x86_64",
    "Linux aarch64": r"manylinux_\d+_\d+_aarch64",
    "macOS x86_64": r"macosx_\d+_\d+_x86_64",
    "macOS arm64": r"macosx_\d+_\d+_arm64",
    "Windows amd64": r"win_amd64",
}


def _versions(root: Path) -> tuple[str, str]:
    """The versions in pyproject.toml and in Cargo.toml."""
    python = tomllib.loads((root / "pyproject.toml").read_text(encoding="utf-8"))
    rust = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    return python["project"]["version"], rust["package"]["version"]


def check_source(root: Path, tag: str | None, main: str = "origin/main") -> list[str]:
    """What is wrong with the commit: its versions, its tag, or that it isn't on main."""
    problems = []
    version, rust = _versions(root)
    if version != rust:
        problems.append(f"pyproject.toml has version {version}, Cargo.toml has {rust}")
    if tag is not None and tag != f"v{version}":
        problems.append(f"the tag is {tag!r}, but version {version} needs 'v{version}'")
    git = subprocess.run(
        ["git", "merge-base", "--is-ancestor", "HEAD", main],
        cwd=root,
        capture_output=True,
        text=True,
    )
    if git.returncode == 1:
        problems.append(f"the commit isn't on {main}")
    elif git.returncode != 0:
        problems.append(f"git can't compare the commit with {main}: {git.stderr.strip()}")
    return problems


def check_files(root: Path, dist: Path) -> list[str]:
    """What is wrong with dist: it must hold the five abi3 wheels and the sdist, only."""
    version = re.escape(_versions(root)[0])
    expected = {
        f"{platform} wheel": rf"jef_scad-{version}-cp312-abi3-{tag}\.whl"
        for platform, tag in PLATFORMS.items()
    }
    expected["sdist"] = rf"jef_scad-{version}\.tar\.gz"

    names = sorted(path.name for path in dist.iterdir())
    problems = []
    for what, pattern in expected.items():
        found = [name for name in names if re.fullmatch(pattern, name)]
        if not found:
            problems.append(f"no {what}")
        elif len(found) > 1:
            problems.append(f"more than one {what}: {', '.join(found)}")
        names = [name for name in names if name not in found]
    problems += [f"unexpected file: {name}" for name in names]
    return problems


def main() -> None:
    parser = argparse.ArgumentParser(description="Check a release before it is uploaded.")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    commands = parser.add_subparsers(dest="command", required=True)
    source = commands.add_parser("source", help="check the commit's versions, tag and branch")
    source.add_argument("--tag", help="the release's tag; leave it out for a rehearsal")
    files = commands.add_parser("files", help="check the built files")
    files.add_argument("dist", type=Path)
    args = parser.parse_args()

    if args.command == "source":
        problems = check_source(args.root, args.tag)
    else:
        problems = check_files(args.root, args.dist)
    for problem in problems:
        print(f"FAILED: {problem}", file=sys.stderr)
    if problems:
        sys.exit(1)
    print(f"{args.command}: OK, version {_versions(args.root)[0]}")


if __name__ == "__main__":
    main()
