# SPDX-License-Identifier: MPL-2.0
"""What every check shares: the repo's files, the changes, and Markdown outside code."""
from __future__ import annotations

import re
import subprocess
from pathlib import Path
from typing import Callable

# report(kind, path, line, message): one finding, printed by check.py.
Report = Callable[[str, Path, int, str], None]

SKIP_DIRS = {"third_party", "node_modules", "build", ".build", "DerivedData", "Pods", "vendor"}
INLINE_CODE = re.compile(r"(`+)(?:(?!\1).)+?\1")
FENCE = re.compile(r"^\s*(```+|~~~+)")


def git(root: Path, *args: str) -> str:
    return subprocess.run(["git", "-C", str(root), *args], check=True, capture_output=True, text=True).stdout


def skipped(rel_parts: tuple[str, ...]) -> bool:
    """A folder the checks never look in: vendored code, build output, hidden folders but .github."""
    return any(p in SKIP_DIRS or (p.startswith(".") and p != ".github") for p in rel_parts)


def tracked_files(root: Path, *patterns: str) -> list[Path] | None:
    """Files git tracks or would track (not ignored), or None outside a git checkout."""
    try:
        out = git(root, "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", *patterns)
    except (OSError, subprocess.CalledProcessError):
        return None
    return [root / p for p in out.split("\0") if p]


def markdown_files(root: Path) -> list[Path]:
    files = tracked_files(root, "*.md")
    if files is None:
        files = list(root.rglob("*.md"))
    keep = []
    for f in files:
        if skipped(f.relative_to(root).parts[:-1]):
            continue
        if f.is_file():
            keep.append(f)
    return sorted(keep)


def changed_files(root: Path, staged: bool, since: str | None) -> list[str] | None:
    if not staged and not since:
        return None
    try:
        out = git(root, "diff", "--cached", "--name-only") if staged else git(root, "diff", "--name-only", f"{since}...HEAD")
    except (OSError, subprocess.CalledProcessError):
        return None
    return [p for p in out.splitlines() if p]


def strip_code(lines: list[str]) -> list[tuple[int, str]]:
    """Lines outside fenced code blocks, with inline code removed, numbered from 1."""
    return [(n, INLINE_CODE.sub("", line)) for n, line in prose_lines(lines)]


def prose_lines(lines: list[str]) -> list[tuple[int, str]]:
    """Lines outside fenced code blocks, as written, numbered from 1."""
    result, fence = [], None
    for n, line in enumerate(lines, 1):
        m = FENCE.match(line)
        if m:
            marker = m.group(1)[0] * 3
            if fence is None:
                fence = marker
            elif marker == fence:
                fence = None
            continue
        if fence is None:
            result.append((n, line))
    return result
