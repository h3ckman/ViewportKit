# SPDX-License-Identifier: MPL-2.0
"""Where docs sit in docs/: loose docs, known folders, areas with enough docs, and how deep docs go."""
from __future__ import annotations

from collections import Counter

from .common import Report
from .config import Context


def run(ctx: Context, report: Report) -> None:
    layout = ctx.layout
    known = set(layout.areas) | set(layout.folders)
    folders: set[str] = set()
    per_folder: Counter[str] = Counter()
    for rel in ctx.docs_files():
        parts = rel.split("/")
        if len(parts) == 2:
            if rel.endswith(".md") and parts[1] not in layout.loose and not layout.is_exempt("loose", rel):
                report("loose", ctx.root / rel, 1,
                       "loose doc in docs/: move it into a folder, or add it to loose in docs/layout.toml")
            continue
        folders.add(parts[1])
        if not rel.endswith(".md") or layout.is_asset(rel):
            continue
        if len(parts) == 3 and parts[2] != "README.md":
            per_folder[parts[1]] += 1
        depth = len(parts) - 2
        if depth > layout.max_depth and not layout.is_exempt("depth", rel):
            report("depth", ctx.root / rel, 1,
                   f"doc sits {depth} folders below docs/ (at most {layout.max_depth}): move it up")

    for name in sorted(folders):
        rel = f"docs/{name}"
        if layout.is_asset(rel):
            continue
        if name not in known and not layout.is_exempt("folder", rel):
            report("folder", ctx.root / rel, 1,
                   "folder in docs/ isn't in docs/layout.toml: add it to areas or folders, or move its docs")
        if name in layout.areas and per_folder[name] < layout.min_docs and not layout.is_exempt("area", rel):
            report("area", ctx.root / rel, 1,
                   f"area holds {per_folder[name]} docs besides its README (at least {layout.min_docs}): "
                   "add docs, merge it into another area, or list it under folders")
