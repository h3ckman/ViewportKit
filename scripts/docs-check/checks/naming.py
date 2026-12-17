# SPDX-License-Identifier: MPL-2.0
"""Names under docs/: kebab-case (name), dated reports (dated), no stutter with the folder (stutter)."""
from __future__ import annotations

import datetime
import re
from pathlib import PurePosixPath

from .common import Report
from .config import Context

KEBAB = re.compile(r"^[a-z0-9]+(-[a-z0-9]+)*$")
EXTENSION = re.compile(r"^[a-z0-9]+$")
DATED = re.compile(r"^(\d{4})-(\d{2})-(\d{2})-(.+)$")
# Names every repo spells this way by convention.
UPPER_STEMS = {"README", "AGENTS", "CLAUDE", "CONVENTIONS", "CONTRIBUTING", "LICENSE", "NOTICE"}
ALLOWED = {"layout.toml"}
REPORTS = "docs/reports"


def run(ctx: Context, report: Report) -> None:
    files = set(ctx.docs_files())
    entries = set()
    for rel in files:
        path = PurePosixPath(rel)
        entries.add(rel)
        entries.update(p.as_posix() for p in path.parents if p.as_posix().startswith("docs/"))
    entries = sorted(e for e in entries if not hidden(e) and not ctx.layout.is_asset(e))

    for rel in entries:
        is_file = rel in files
        stem, ext = split(PurePosixPath(rel).name, is_file)
        if not ctx.layout.is_exempt("name", rel):
            check_name(ctx, report, rel, stem, ext)
        if not ctx.layout.is_exempt("stutter", rel):
            check_stutter(ctx, report, rel, stem)
        if str(PurePosixPath(rel).parent) == REPORTS and not ctx.layout.is_exempt("dated", rel):
            check_dated(ctx, report, rel, stem, ext, is_file, files)


def hidden(rel: str) -> bool:
    return any(part.startswith(".") for part in rel.split("/"))


def split(name: str, is_file: bool) -> tuple[str, str | None]:
    """The stem (before the last extension) and the extension; a folder's whole name is its stem."""
    if is_file and "." in name:
        stem, ext = name.rsplit(".", 1)
        return stem, ext
    return name, None


def check_name(ctx: Context, report: Report, rel: str, stem: str, ext: str | None) -> None:
    name = PurePosixPath(rel).name
    if name in ALLOWED or stem in UPPER_STEMS:
        return
    if not KEBAB.match(stem):
        report("name", ctx.root / rel, 1, f"'{name}' isn't lowercase kebab-case: rename it (like-this)")
    elif ext is not None and not EXTENSION.match(ext):
        report("name", ctx.root / rel, 1, f"'{name}' has an extension that isn't lowercase: rename it (.{ext.lower()})")


def check_stutter(ctx: Context, report: Report, rel: str, stem: str) -> None:
    parent = PurePosixPath(rel).parent
    if parent.as_posix() == "docs" or stem in UPPER_STEMS:
        return
    folder = parent.name
    for word in {folder, singular(folder)}:
        if stem == word or stem.startswith(word + "-") or stem.endswith("-" + word):
            report("stutter", ctx.root / rel, 1,
                   f"'{PurePosixPath(rel).name}' repeats its folder's name '{folder}': drop '{word}' from it")
            return


def singular(word: str) -> str:
    if word.endswith("ies"):
        return word[:-3] + "y"
    if word.endswith("s"):
        return word[:-1]
    return word


def check_dated(ctx: Context, report: Report, rel: str, stem: str, ext: str | None, is_file: bool,
                files: set[str]) -> None:
    name = PurePosixPath(rel).name
    if is_file:
        if ext != "md" or stem == "README":
            return
        problem = date_problem(stem)
        if problem:
            report("dated", ctx.root / rel, 1, f"report '{name}' {problem}")
        return
    if DATED.match(stem):
        if f"{REPORTS}/{stem}.md" not in files:
            report("dated", ctx.root / rel, 1,
                   f"no report {stem}.md beside this folder: an image folder shares its report's name")
    else:
        report("dated", ctx.root / rel, 1,
               "folder in docs/reports/ isn't a report's image folder: name it after its report (YYYY-MM-DD-topic) or move it")


def date_problem(stem: str) -> str | None:
    """Why a report's stem isn't YYYY-MM-DD-topic with a real date not after today, or None."""
    m = DATED.match(stem)
    if not m or not KEBAB.match(m.group(4)):
        return "isn't named YYYY-MM-DD-topic.md: rename it"
    try:
        day = datetime.date(int(m.group(1)), int(m.group(2)), int(m.group(3)))
    except ValueError:
        return f"has no real date ({m.group(1)}-{m.group(2)}-{m.group(3)}): fix the date in its name"
    if day > datetime.date.today():
        return f"is dated {day.isoformat()}, after today: fix the date in its name"
    return None
