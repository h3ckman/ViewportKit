# SPDX-License-Identifier: MPL-2.0
"""frozen: reports and finished plans are frozen records (D-46); only their link targets may change.

Runs with --staged or --since REF. A file that lands in docs/reports/ or docs/plans/done/, new or
moved in from elsewhere, is fine: that's how a report lands and a plan finishes. Deleting one, moving
one, or changing it beyond its link targets is reported.
"""
from __future__ import annotations

import re
import subprocess

from .common import Report, git
from .config import Context
from .core import LINK, REF_DEF

FROZEN = ("docs/reports/", "docs/plans/done/")
HUNK = re.compile(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")


def frozen(rel: str) -> bool:
    return rel.startswith(FROZEN)


def run(ctx: Context, report: Report) -> None:
    if not ctx.staged and not ctx.since:
        return
    base = ["diff", "--cached"] if ctx.staged else ["diff", f"{ctx.since}...HEAD"]
    try:
        # The whole tree, so a file moved in from outside the frozen folders shows as a rename.
        out = git(ctx.root, *base, "--name-status", "-z", "-M", "--no-color")
    except (OSError, subprocess.CalledProcessError):
        return
    fields = out.split("\0")
    i = 0
    while i < len(fields) and fields[i]:
        status = fields[i]
        if status[0] in "RC":
            old, new = fields[i + 1], fields[i + 2]
            i += 3
        else:
            old = new = fields[i + 1]
            i += 2
        if status[0] == "R" and frozen(old) and not ctx.layout.is_exempt("frozen", old):
            where = "moved within them" if frozen(new) else f"moved out to {new}"
            report("frozen", ctx.root / old, 1,
                   f"frozen doc {where}: reports and finished plans stay where they are")
        elif status[0] == "D" and frozen(old) and not ctx.layout.is_exempt("frozen", old):
            report("frozen", ctx.root / old, 1,
                   "frozen doc deleted: reports and finished plans stay where they are")
        elif status[0] == "M" and frozen(new) and not ctx.layout.is_exempt("frozen", new):
            check_hunks(ctx, base, new, report)


def check_hunks(ctx: Context, base: list[str], rel: str, report: Report) -> None:
    """Report each hunk that changes more than link targets."""
    try:
        out = git(ctx.root, *base, "-U0", "--no-color", "--no-ext-diff", "--", rel)
    except (OSError, subprocess.CalledProcessError):
        return
    if "\nBinary files " in out or out.startswith("Binary files "):
        report("frozen", ctx.root / rel, 1, "frozen file changed: reports and finished plans stay as they are")
        return
    hunks: list[tuple[int, list[str], list[str]]] = []
    in_body = False
    for line in out.splitlines():
        m = HUNK.match(line)
        if m:
            old_start, new_start, new_count = int(m.group(1)), int(m.group(3)), m.group(4)
            at = new_start if new_count != "0" else old_start
            hunks.append((at, [], []))
            in_body = True
        elif in_body and line.startswith("-"):
            hunks[-1][1].append(line[1:])
        elif in_body and line.startswith("+"):
            hunks[-1][2].append(line[1:])
    for at, removed, added in hunks:
        if [without_targets(l) for l in removed] != [without_targets(l) for l in added]:
            report("frozen", ctx.root / rel, at,
                   "frozen doc changed beyond link targets: in reports/ and plans/done/ only fix links")


def without_targets(line: str) -> str:
    """The line with every Markdown link target emptied, its text kept."""
    def empty(m: re.Match) -> str:
        s, start = m.group(0), m.start()
        return s[:m.start(1) - start] + s[m.end(1) - start:]
    return REF_DEF.sub(empty, LINK.sub(empty, line))
