#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Render every SCAD probe, fixture and corpus file with OpenSCAD, and record what it did.

The SCAD oracle (docs/scad/oracle.md) runs this in CI only, on Linux, with OpenSCAD as a black
box: never on a Mac and never in an app. For each file it renders a binary STL with the Manifold
back end (or, for an echo-only file, an .echo file), keeps the ECHO, WARNING and ERROR lines in
order, measures the mesh with scad-measure, and times the render. Everything goes into
<out>/expectations.json; the meshes go into <out>/meshes/.

Which files:
  spec/scad/probe/*.scad      the numbers probe (names starting with "_" are helpers)
  spec/scad/fixtures/*.scad   our own fixtures
  corpus files with render = true in spec/scad/corpus.toml, fetched first by
  scripts/scad-oracle-fetch.py into --cache
A file whose header has the line "// Oracle: echo" is rendered to .echo, every other to STL.

Usage: scripts/scad-oracle-run.py --openscad PATH --measure PATH --out DIR
         [--cache DIR] [--manifest FILE] [--timeout SECONDS] [--only ID,ID...]
Exit status: 0 when expectations.json is written (a file that fails to render is a result, not
a failure), 1 when OpenSCAD or scad-measure can't run at all, 2 on a usage error.
"""

import argparse
import datetime
import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MESSAGE_KINDS = (("ECHO:", "echo"), ("WARNING:", "warnings"), ("DEPRECATED:", "warnings"),
                 ("ERROR:", "errors"), ("TRACE:", "trace"))


def header_field(path: Path, name: str) -> str | None:
    """The value of a "// Name: value" line among the file's leading comments."""
    pattern = re.compile(rf"^//\s*{re.escape(name)}:\s*(.+?)\s*$", re.IGNORECASE)
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.startswith("//"):
            break
        match = pattern.match(line)
        if match:
            return match.group(1)
    return None


def our_files(folder: Path, prefix: str) -> list[dict]:
    entries = []
    for path in sorted(folder.glob("*.scad")):
        if path.name.startswith("_"):
            continue
        kind = "echo" if (header_field(path, "Oracle") or "").lower() == "echo" else "geometry"
        entries.append({
            "id": f"{prefix}/{path.stem}",
            "file": path,
            "path": str(path.relative_to(ROOT)),
            "kind": kind,
            "phase": header_field(path, "Phase"),
            "defines": [],
            "library_path": None,
        })
    return entries


def corpus_files(manifest_path: Path, cache: Path) -> list[dict]:
    manifest = tomllib.loads(manifest_path.read_text(encoding="utf-8"))
    entries = []
    for entry in manifest["file"]:
        if not entry.get("render"):
            continue
        source_root = cache / entry["source"]
        driver = entry.get("driver")
        entries.append({
            "id": f"corpus/{entry['id']}",
            "file": ROOT / driver if driver else source_root / entry["path"],
            "path": f"{entry['source']}/{entry['path']}",
            "driver": driver,
            "kind": "geometry",
            "phase": entry.get("phase"),
            "defines": entry.get("defines", []),
            "library_path": source_root,
        })
    return entries


def sort_messages(lines: list[str]) -> dict:
    messages = {"echo": [], "warnings": [], "errors": [], "trace": []}
    for line in lines:
        for prefix, kind in MESSAGE_KINDS:
            if line.startswith(prefix):
                messages[kind].append(line)
                break
    return messages


def render(entry: dict, args: argparse.Namespace, work: Path, meshes: Path) -> dict:
    work.mkdir(parents=True, exist_ok=True)
    echo_only = entry["kind"] == "echo"
    output = work / ("out.echo" if echo_only else "out.stl")
    summary = work / "summary.json"
    command = [str(args.openscad), "--backend", "Manifold", "-o", str(output)]
    if not echo_only:
        command += ["--export-format", "binstl", "--summary", "all", "--summary-file", str(summary)]
    for define in entry["defines"]:
        command += ["-D", define]
    command.append(str(entry["file"]))
    env = dict(os.environ, QT_QPA_PLATFORM="offscreen")
    if entry["library_path"]:
        env["OPENSCADPATH"] = str(entry["library_path"])

    result = {key: entry[key] for key in ("id", "path", "kind", "phase", "defines")}
    if entry.get("driver"):
        result["driver"] = entry["driver"]
    started = time.monotonic()
    try:
        run = subprocess.run(command, cwd=entry["file"].parent, env=env, capture_output=True,
                             text=True, errors="replace", timeout=args.timeout)
        exit_code, stdout, stderr, timed_out = run.returncode, run.stdout, run.stderr, False
    except subprocess.TimeoutExpired as expired:
        exit_code, timed_out = None, True
        stdout = expired.stdout.decode(errors="replace") if isinstance(expired.stdout, bytes) else (expired.stdout or "")
        stderr = expired.stderr.decode(errors="replace") if isinstance(expired.stderr, bytes) else (expired.stderr or "")
    result["render_seconds"] = round(time.monotonic() - started, 3)
    result["exit_code"] = exit_code
    result["timed_out"] = timed_out

    console = (stderr + stdout).splitlines()
    if echo_only and output.is_file():
        result.update(sort_messages(output.read_text(encoding="utf-8", errors="replace").splitlines()))
        console_messages = sort_messages(console)
        for kind in ("warnings", "errors"):
            if not result[kind]:
                result[kind] = console_messages[kind]
    else:
        result.update(sort_messages(console))
    result["log_tail"] = console[-40:]

    result["measure"] = None
    if not echo_only and exit_code == 0 and output.is_file():
        stored = meshes / (entry["id"].replace("/", "__") + ".stl")
        shutil.copyfile(output, stored)
        measured = subprocess.run([str(args.measure), str(output)], capture_output=True, text=True)
        if measured.returncode == 0:
            result["measure"] = json.loads(measured.stdout)
        else:
            result["measure_error"] = measured.stderr.strip()
    result["openscad_summary"] = None
    if summary.is_file():
        try:
            result["openscad_summary"] = json.loads(summary.read_text(encoding="utf-8"))
        except json.JSONDecodeError:
            result["openscad_summary"] = summary.read_text(encoding="utf-8", errors="replace")
    return result


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def step_summary(report: dict) -> str:
    lines = [f"## SCAD oracle: {report['openscad']['version']}", "",
             "| File | Exit | Seconds | Volume | Surface | Pieces | Echo | Warnings | Errors |",
             "|---|---|---|---|---|---|---|---|---|"]
    for f in report["files"]:
        m = f.get("measure") or {}
        volume = f"{m['volume']:.6g}" if "volume" in m else ""
        surface = f"{m['surface']:.6g}" if "surface" in m else ""
        exit_text = "timeout" if f["timed_out"] else str(f["exit_code"])
        lines.append(f"| {f['id']} | {exit_text} | {f['render_seconds']} | {volume} | {surface} | "
                     f"{m.get('pieces', '')} | {len(f['echo'])} | {len(f['warnings'])} | {len(f['errors'])} |")
    return "\n".join(lines) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--openscad", type=Path, required=True)
    parser.add_argument("--measure", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--manifest", type=Path, default=ROOT / "spec/scad/corpus.toml")
    default_cache = os.environ.get("SCAD_CORPUS_CACHE") or str(Path(tempfile.gettempdir()) / "scad-corpus")
    parser.add_argument("--cache", type=Path, default=Path(default_cache))
    parser.add_argument("--timeout", type=int, default=600, help="seconds per file")
    parser.add_argument("--only", default="", help="comma-separated ids")
    args = parser.parse_args()
    # Each render runs in its file's folder, so paths given relative to here are made absolute.
    args.openscad = args.openscad.resolve() if args.openscad.exists() else args.openscad
    args.measure = args.measure.resolve()
    args.out = args.out.resolve()
    args.cache = args.cache.resolve()

    try:
        version = subprocess.run([str(args.openscad), "--version"], capture_output=True, text=True,
                                 env=dict(os.environ, QT_QPA_PLATFORM="offscreen"), timeout=120)
    except (OSError, subprocess.TimeoutExpired) as error:
        print(f"scad-oracle-run: OpenSCAD doesn't run: {error}", file=sys.stderr)
        return 1
    version_text = (version.stdout + version.stderr).strip().splitlines()
    if version.returncode != 0 or not version_text:
        print(f"scad-oracle-run: OpenSCAD --version failed: {version.stderr}", file=sys.stderr)
        return 1
    if not args.measure.is_file():
        print(f"scad-oracle-run: no scad-measure at {args.measure}", file=sys.stderr)
        return 1

    entries = (our_files(ROOT / "spec/scad/probe", "probe")
               + our_files(ROOT / "spec/scad/fixtures", "fixture")
               + corpus_files(args.manifest, args.cache))
    wanted = {i for i in args.only.split(",") if i}
    if wanted:
        entries = [e for e in entries if e["id"] in wanted]

    meshes = args.out / "meshes"
    meshes.mkdir(parents=True, exist_ok=True)
    files = []
    with tempfile.TemporaryDirectory(prefix="scad-oracle-") as scratch:
        for index, entry in enumerate(entries, 1):
            print(f"[{index}/{len(entries)}] {entry['id']}", flush=True)
            files.append(render(entry, args, Path(scratch) / str(index), meshes))

    report = {
        "about": "What OpenSCAD did with each SCAD probe, fixture and corpus file (docs/scad/oracle.md). "
                 "Volume in cubic millimetres, surface in square millimetres, bounds in millimetres, "
                 "measured by scad-measure on the binary STL after welding; echo, warnings and errors "
                 "in OpenSCAD's order; render_seconds is wall time on the runner.",
        "openscad": {
            "version": version_text[0],
            "binary": os.environ.get("OPENSCAD_RELEASE_FILE", str(args.openscad)),
            "sha256": os.environ.get("OPENSCAD_RELEASE_SHA256", ""),
            "backend": "Manifold",
        },
        "generated": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
        "runner": {"platform": platform.platform(), "machine": platform.machine(),
                   "libc": " ".join(platform.libc_ver())},
        "manifest_sha256": sha256(args.manifest),
        "files": files,
    }
    (args.out / "expectations.json").write_text(json.dumps(report, indent=1, ensure_ascii=False) + "\n",
                                                encoding="utf-8")
    summary_path = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary_path:
        with open(summary_path, "a", encoding="utf-8") as summary:
            summary.write(step_summary(report))
    failed = [f["id"] for f in files if f["timed_out"] or f["exit_code"] != 0]
    print(f"scad-oracle-run: {len(files)} files, {len(failed)} didn't render cleanly: {', '.join(failed) or 'none'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
