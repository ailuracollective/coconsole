#!/usr/bin/env python3
"""Generate every CLI template variant and verify it with Cargo.

Each case is written to a temporary directory with a path dependency on this
workspace's facade, then checked (and tested when it ships tests). The last
case also runs every generator and the doctor before checking.

The workspace target directory is reused so the check stays warm; override it
with CARGO_TARGET_DIR. Offline resolution works after `cargo fetch --locked`.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
FACADE = ROOT / "crates" / "coconsole"
CLI_PACKAGE = "coconsole-cli"


@dataclass(frozen=True)
class Case:
    """One generated project to verify."""

    name: str
    template: str | None = None
    parts: tuple[str, ...] = ()
    test: bool = False
    generate: bool = False
    generated: tuple[tuple[str, ...], ...] = field(default=())


CASES = (
    Case("minimal"),
    Case("standard", template="standard"),
    Case("advanced", template="advanced", test=True),
    Case(
        "custom",
        template="custom",
        parts=("command", "group", "service", "singleton", "hook", "test"),
        test=True,
    ),
    Case("capabilities", parts=("config", "json"), test=True),
    Case(
        "generated",
        test=True,
        generate=True,
        generated=(
            ("command", "hello"),
            ("service", "clock"),
            ("singleton", "store"),
            ("hook", "guard", "--phase", "after"),
        ),
    ),
)


def run(
    args: list[str], cwd: Path, env: dict[str, str] | None = None
) -> subprocess.CompletedProcess[str]:
    """Runs one command and captures its text output."""
    return subprocess.run(
        args,
        cwd=cwd,
        env=env,
        check=True,
        text=True,
        capture_output=True,
    )


def cargo_environment() -> dict[str, str]:
    """Environment for nested Cargo calls, reusing the workspace target."""
    metadata = json.loads(
        run(["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"], ROOT).stdout
    )
    target = os.environ.get("CARGO_TARGET_DIR", metadata["target_directory"])
    return dict(os.environ, CARGO_TARGET_DIR=target)


def cli_binary(environment: dict[str, str]) -> Path:
    """Builds the developer CLI and returns its binary path."""
    run(["cargo", "build", "--locked", "-p", CLI_PACKAGE], ROOT)
    target = Path(environment["CARGO_TARGET_DIR"])
    name = "coconsole.exe" if os.name == "nt" else "coconsole"
    return target / "debug" / name


def verify(case: Case, binary: Path, workspace: Path, environment: dict[str, str]) -> None:
    """Generates one case and checks (and tests) it."""
    new = [str(binary), "new", case.name, "--directory", str(workspace)]
    if case.template:
        new += ["--template", case.template]
    for part in case.parts:
        new += ["--with", part]
    new += ["--facade-path", str(FACADE)]
    run(new, ROOT)

    project = workspace / case.name
    if case.generate:
        for generated in case.generated:
            run([str(binary), "generate", *generated], project)
        run([str(binary), "doctor"], project)

    run(["cargo", "check", "--offline"], project, environment)
    if case.test:
        run(["cargo", "test", "--offline", "--quiet"], project, environment)


def main() -> int:
    """Runs every case, reporting one line each."""
    environment = cargo_environment()
    binary = cli_binary(environment)
    failures = 0
    with tempfile.TemporaryDirectory(prefix="coconsole-templates-") as temporary:
        workspace = Path(temporary)
        for case in CASES:
            try:
                verify(case, binary, workspace, environment)
            except subprocess.CalledProcessError as error:
                failures += 1
                print(f"FAIL  {case.name}", file=sys.stderr)
                if error.stdout:
                    print(error.stdout, file=sys.stderr)
                if error.stderr:
                    print(error.stderr, file=sys.stderr)
            else:
                print(f"ok    {case.name}")
    if failures:
        print(f"{failures} template case(s) failed", file=sys.stderr)
        return 1
    print(f"{len(CASES)} template cases passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
