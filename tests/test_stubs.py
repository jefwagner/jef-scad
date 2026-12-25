"""The hand-written stub `jef_scad/_jef_scad.pyi` names the compiled module's API.

Spec `python-api.md` §9: the stub lists every public name, each with a docstring,
and ships with a `py.typed` marker. Signatures are checked by `mypy.stubtest`.
"""

import ast
import inspect
import subprocess
import sys
from pathlib import Path

import pytest

import jef_scad
import jef_scad._jef_scad as ext

PACKAGE = Path(jef_scad.__file__).parent
STUB = PACKAGE / "_jef_scad.pyi"
ALLOWLIST = Path(__file__).parent / "stubtest_allowlist.txt"


def _stub() -> ast.Module:
    return ast.parse(STUB.read_text(encoding="utf-8"))


def _public(name: str) -> bool:
    return not name.startswith("_")


def _stub_top_level() -> dict[str, ast.AST]:
    """The stub's module-level definitions, by name."""
    out: dict[str, ast.AST] = {}
    for node in _stub().body:
        if isinstance(node, (ast.ClassDef, ast.FunctionDef)):
            out[node.name] = node
        elif isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name):
            out[node.target.id] = node
        elif isinstance(node, ast.Assign):
            for target in node.targets:
                if isinstance(target, ast.Name):
                    out[target.id] = node
    return out


def _runtime_public() -> set[str]:
    return {n for n in dir(ext) if _public(n)} | {"__version__"}


def test_the_stub_and_marker_are_in_the_package():
    assert STUB.is_file(), f"missing {STUB}"
    assert (PACKAGE / "py.typed").is_file(), f"missing {PACKAGE / 'py.typed'}"


def test_the_stub_names_every_public_name():
    stub = {n for n in _stub_top_level() if _public(n) or n == "__version__"}
    runtime = _runtime_public()
    assert not runtime - stub, f"exported but not in the stub: {sorted(runtime - stub)}"
    assert not stub - runtime, f"in the stub but not exported: {sorted(stub - runtime)}"


def test_each_stub_class_names_every_public_member():
    top = _stub_top_level()
    classes = [n for n in _runtime_public() if inspect.isclass(getattr(ext, n, None))]
    assert sorted(classes) == ["Color", "Mesh", "Node", "Path2D"]
    for name in classes:
        node = top[name]
        assert isinstance(node, ast.ClassDef)
        stub = {d.name for d in node.body if isinstance(d, ast.FunctionDef) and _public(d.name)}
        runtime = {a for a in vars(getattr(ext, name)) if _public(a)}
        assert stub == runtime, (
            f"{name}: missing from the stub {sorted(runtime - stub)}, "
            f"not at runtime {sorted(stub - runtime)}"
        )


def test_every_stub_name_has_a_docstring():
    missing = []
    for name, node in _stub_top_level().items():
        if not _public(name):
            continue
        if isinstance(node, (ast.ClassDef, ast.FunctionDef)):
            doc = ast.get_docstring(node)
            if not doc or not doc.splitlines()[0].strip():
                missing.append(name)
        if isinstance(node, ast.ClassDef):
            for member in node.body:
                if isinstance(member, ast.FunctionDef) and _public(member.name):
                    doc = ast.get_docstring(member)
                    if not doc or not doc.splitlines()[0].strip():
                        missing.append(f"{name}.{member.name}")
    assert not missing, f"no docstring: {missing}"


def test_jef_scad_reexports_resolve_in_the_stub():
    init = ast.parse((PACKAGE / "__init__.py").read_text(encoding="utf-8"))
    source_of: dict[str, str] = {}
    for node in init.body:
        if isinstance(node, ast.ImportFrom) and node.module == "_jef_scad" and node.level == 1:
            for alias in node.names:
                source_of[alias.asname or alias.name] = alias.name
    stub = _stub_top_level()
    unresolved = [
        name
        for name in jef_scad.__all__
        if source_of.get(name) not in stub
    ]
    assert not unresolved, f"jef_scad.__all__ names with no stub definition: {unresolved}"


def test_stubtest_finds_no_drift():
    pytest.importorskip("mypy")
    run = subprocess.run(
        [
            sys.executable,
            "-m",
            "mypy.stubtest",
            "jef_scad._jef_scad",
            "--allowlist",
            str(ALLOWLIST),
        ],
        capture_output=True,
        text=True,
    )
    assert run.returncode == 0, f"stubtest:\n{run.stdout}{run.stderr}"


def test_each_allowlist_entry_has_a_reason():
    lines = ALLOWLIST.read_text(encoding="utf-8").splitlines()
    unexplained = [
        line
        for previous, line in zip([""] + lines, lines)
        if line.strip()
        and not line.lstrip().startswith("#")
        and not previous.lstrip().startswith("#")
    ]
    assert not unexplained, f"allowlist entries with no reason above them: {unexplained}"
