"""Smoke-test a built jef-scad wheel in a clean virtual environment.

    python scripts/smoke_wheel.py dist/jef_scad-0.1.0-cp312-abi3-....whl

Creates a new venv, installs the wheel with no extras, checks that nothing else came with
it, then builds a box minus a cylinder, checks its volume and exports a STEP file. Exits
non-zero on any failure. It uses only the standard library and the wheel, and runs on
Linux, macOS and Windows with the interpreter that starts it.
"""

import argparse
import os
import subprocess
import sys
import tempfile
import venv
from pathlib import Path

# Runs inside the new venv, with the scratch directory as its only argument.
CHECK = r'''
import importlib.metadata as metadata
import math
import re
import sys
from pathlib import Path

scratch = Path(sys.argv[1]).resolve()

import jef_scad as js


def check(ok, message):
    if not ok:
        sys.exit(f"FAILED: {message}")


origin = Path(js.__file__).resolve()
check(scratch in origin.parents, f"jef_scad was imported from {origin}, not from the wheel")
installed = {d.metadata["Name"].lower() for d in metadata.distributions()} - {"pip"}
check(installed == {"jef-scad"}, f"the wheel installed more than jef-scad: {sorted(installed)}")
for name in ("_jef_scad.pyi", "py.typed"):
    check((origin.parent / name).is_file(), f"{name} is not in the package")
shipped = {f.name for f in metadata.files("jef-scad")}
for name in ("LICENSE", "THIRD-PARTY-LICENSES"):
    check(name in shipped, f"{name} is not in the wheel")

# A 40 x 30 x 10 box with a through hole of radius 5.
part = js.difference(js.cuboid(40, 30, 10), js.cylinder(5, 30).translate(20, 15, -10))
check(part.num_solids() == 1, f"expected 1 solid, got {part.num_solids()}")
check(any(f["surface"] == "cylinder" for f in part.faces()), "the hole's wall is not a cylinder")
mesh = part.mesh()
check(mesh.is_watertight(), "the mesh is not watertight")
exact = 40 * 30 * 10 - math.pi * 5**2 * 10
volume = mesh.volume()
check(abs(volume - exact) < 1e-3 * exact, f"volume {volume}, expected about {exact}")

step = scratch / "part.step"
part.export_step(str(step))
text = step.read_text(encoding="utf-8")
check(text.startswith("ISO-10303-21;"), "the STEP file has no header")
check(text.rstrip().endswith("END-ISO-10303-21;"), "the STEP file is cut short")
check(text.count("ENDSEC;") == 2, "the STEP file's sections are not closed")
for entity in ("MANIFOLD_SOLID_BREP", "CYLINDRICAL_SURFACE", "PLANE"):
    check(re.search(rf"\b{entity}\s*\(", text), f"the STEP file has no {entity}")
data = text.split("DATA;", 1)[1]
defined = set(re.findall(r"^\s*#(\d+)\s*=", data, re.M))
missing = set(re.findall(r"#(\d+)", data)) - defined
check(not missing, f"the STEP file refers to undefined entities: {sorted(missing)[:5]}")
print(f"ok: jef-scad {metadata.version('jef-scad')}, volume {volume:.3f}, STEP {len(text)} bytes")
'''


def main() -> int:
    parser = argparse.ArgumentParser(description="Smoke-test a jef-scad wheel in a clean venv.")
    parser.add_argument("wheel", type=Path)
    wheel = parser.parse_args().wheel.resolve()
    if not wheel.is_file():
        print(f"FAILED: no wheel at {wheel}", file=sys.stderr)
        return 1

    # A checkout or another environment on the path must not stand in for the wheel.
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith(("PYTHON", "PIP_"))}
    # On Windows a file can stay locked for a moment after its process ends.
    with tempfile.TemporaryDirectory(prefix="jef-scad-smoke-", ignore_cleanup_errors=True) as tmp:
        scratch = Path(tmp).resolve()
        venv.create(scratch / "venv", with_pip=True)
        python = scratch / "venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
        script = scratch / "check.py"
        script.write_text(CHECK, encoding="utf-8")
        install = [python, "-m", "pip", "install", "--no-index", "--disable-pip-version-check", wheel]
        for command in (install, [python, script, scratch]):
            done = subprocess.run([str(c) for c in command], cwd=scratch, env=env)
            if done.returncode != 0:
                print(f"FAILED: {wheel.name} (exit {done.returncode})", file=sys.stderr)
                return 1
    print(f"passed: {wheel.name}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
