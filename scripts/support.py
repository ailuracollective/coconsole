"""Shared paths for repository scripts."""

from pathlib import Path

# Repository root: scripts/ lives directly under it.
ROOT = Path(__file__).resolve().parents[1]


def cfg_test_start(lines):
    """Index of the first ``#[cfg(test)]`` line, or ``len(lines)``.

    The head of a Rust source file before that boundary is production
    code; every checker that scans production heads uses this one rule.
    """
    return next(
        (
            index
            for index, line in enumerate(lines)
            if line.lstrip().startswith("#[cfg(test)]")
        ),
        len(lines),
    )
