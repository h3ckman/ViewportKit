#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Look up library docs for a session, in at most 2,000 tokens (D-68, h3ckman/forge#230).

  lookup.py find <library> [<question>]          the top five Context7 library IDs
  lookup.py docs <library-id> "<question>" [--version V] [--max-tokens N]
  lookup.py apple <framework>/<symbol path>       Apple's Markdown page for a symbol

Context7's REST API (v2) answers find and docs; every request sends X-Context7-Benchmark: skip
so the query isn't kept for benchmarking. A key, if the Keychain holds one under the service
context7-api-key, raises the rate limit; without one the lookups still work. The key is never
printed, logged or written. Tokens are estimated as characters / 4. Standard library only.
"""
import argparse
import html
import http.client
import json
import re
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request

CONTEXT7 = "https://context7.com/api/v2"
APPLE = "https://developer.apple.com/documentation/"
MAX_TOKENS = 2000
CHARS_PER_TOKEN = 4
TIMEOUT = 20
CHUNK_SEPARATOR = re.compile(r"\n-{20,}\n")
FENCE_LINE = re.compile(r"(^```[^\n]*$)", re.M)
MIN_REPEAT = 80


class LookupError_(Exception):
    """A failure to report in one line, with a non-zero exit."""


def api_key():
    """The Context7 key from the Keychain, or None. Never printed."""
    try:
        out = subprocess.run(
            ["security", "find-generic-password", "-s", "context7-api-key", "-w"],
            capture_output=True, text=True, timeout=5, check=False)
    except (OSError, subprocess.SubprocessError):
        return None
    key = out.stdout.strip() if out.returncode == 0 else ""
    return key or None


def fetch(url, key=None):
    """GET url and return the body as text; raise LookupError_ with one line on failure."""
    headers = {"X-Context7-Benchmark": "skip", "User-Agent": "docs-lookup/1"}
    request = urllib.request.Request(url, headers=headers)
    if key:
        # Unredirected: urllib copies ordinary headers to a redirect's target, whatever its host.
        request.add_unredirected_header("Authorization", "Bearer " + key)
    host = urllib.parse.urlsplit(url).netloc
    try:
        with urllib.request.urlopen(request, timeout=TIMEOUT) as response:
            return response.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        # The error holds the response; left open, Python 3.15 warns when it's collected.
        e.close()
        if e.code == 401:
            raise LookupError_(f"{host} refused the request (401): the key in the Keychain is not accepted; "
                               "delete it or replace it, or the lookups run without one") from None
        if e.code == 429:
            raise LookupError_(f"{host} rate limit reached (429); try later, or answer without the lookup") from None
        if e.code == 404:
            raise LookupError_(f"not found (404) at {host}: {not_found_hint(url)}") from None
        raise LookupError_(f"{host} answered HTTP {e.code}") from None
    except (urllib.error.URLError, http.client.HTTPException, TimeoutError, OSError) as e:
        reason = getattr(e, "reason", None) or type(e).__name__
        raise LookupError_(f"network error reaching {host}: {reason}") from None


def not_found_hint(url):
    if url.startswith(APPLE):
        return "check the symbol path, or find it with lookup.py find"
    return "check the library ID with lookup.py find"



def cmd_find(library, question, get=None, key=None):
    params = {"libraryName": library}
    if question:
        params["query"] = question
    body = (get or fetch)(f"{CONTEXT7}/libs/search?{urllib.parse.urlencode(params)}", key)
    try:
        results = json.loads(body).get("results") or []
    except (ValueError, AttributeError):
        raise LookupError_("Context7 answered with something that isn't the expected JSON") from None
    if not results:
        return f"No library matches {library!r}."
    lines = []
    for r in results[:5]:
        updated = (r.get("lastUpdateDate") or "")[:10] or "?"
        trust = r.get("trustScore")
        versions = r.get("versions") or []
        line = f"{r.get('id')}  {r.get('title', '')}  trust {trust if trust is not None else '?'}  updated {updated}"
        if versions:
            line += "  versions " + ", ".join(str(v) for v in versions[:5])
        lines.append(line)
    return "\n".join(lines)


def drop_repeats(text):
    """Split Context7's text answer into chunks; drop chunks and code blocks seen before."""
    chunks = [c.strip() for c in CHUNK_SEPARATOR.split(text) if c.strip()]
    seen_chunks, seen_code, kept = set(), set(), []
    for chunk in chunks:
        norm = " ".join(chunk.split())
        if norm in seen_chunks:
            continue
        seen_chunks.add(norm)

        kept.append(drop_repeated_code(chunk, seen_code))
    return kept


def drop_repeated_code(chunk, seen):
    """Replace a stretch between fence lines that appeared before with a short marker.

    Context7 nests fences (an APIDOC block holds code blocks), so the text is cut at every
    fence line rather than matched as pairs; the fence lines themselves are kept."""
    parts = FENCE_LINE.split(chunk)
    for i in range(0, len(parts), 2):
        norm = " ".join(parts[i].split())
        if len(norm) < MIN_REPEAT:
            continue
        if norm in seen:
            parts[i] = "\n(same as above)\n"
        else:
            seen.add(norm)
    return "".join(parts)


def cap(chunks, max_tokens, reserve=0):
    """Join chunks within max_tokens (characters / 4), cutting at a chunk or line boundary."""
    budget = max_tokens * CHARS_PER_TOKEN - 24 - reserve  # room for sized()'s line and what follows
    note_room = 160
    out, used = [], 0
    for i, chunk in enumerate(chunks):
        piece = chunk if not out else "\n\n---\n\n" + chunk
        if used + len(piece) <= budget - (note_room if i < len(chunks) - 1 else 0):
            out.append(piece)
            used += len(piece)
            continue
        room = budget - note_room - used
        if room > 400:
            partial = piece[:room].rsplit("\n", 1)[0]
            if partial.count("```") % 2:
                partial += "\n```"
            out.append(partial)
            shown = f"{i} whole and 1 partial of {len(chunks)}"
        else:
            shown = f"{i} of {len(chunks)}"
        out.append(f"\n\n[cut at ~{max_tokens} tokens: {shown} chunks shown; "
                   "ask a narrower question for the rest]")
        break
    return "".join(out)


def cmd_docs(library_id, question, version=None, max_tokens=MAX_TOKENS, get=None, key=None):
    library_id = "/" + library_id.strip().strip("/")
    params = {"libraryId": library_id, "query": question, "type": "txt"}
    if version:
        params["version"] = version
    body = (get or fetch)(f"{CONTEXT7}/context?{urllib.parse.urlencode(params)}", key)
    chunks = drop_repeats(body)
    if not chunks:
        return f"Context7 has nothing on that question in {library_id}."
    return sized(cap(chunks, max_tokens))


APPLE_PATH = re.compile(r"^[A-Za-z0-9_.~()/:,+\-]+$")


def apple_url(path):
    path = path.strip()
    for prefix in ("https://developer.apple.com/documentation/", "developer.apple.com/documentation/",
                   "/documentation/", "documentation/"):
        if path.lower().startswith(prefix):
            path = path[len(prefix):]
            break
    path = path.strip("/")
    if path.endswith(".md"):
        path = path[:-3]
    if not path or ".." in path or not APPLE_PATH.match(path):
        raise LookupError_("give Apple's symbol path as <framework>/<symbol path>, e.g. swiftui/view/swipeactionscontainer()")
    return APPLE + urllib.parse.quote(path.lower(), safe="/():,_.~+-") + ".md"


def tidy_apple(text):
    """Replace the page's JSON metadata comment with one availability line."""
    match = re.match(r"\s*<!--\s*(\{.*?\})\s*-->\s*", text, re.S)
    if not match:
        return text.strip()
    rest = text[match.end():].strip()
    try:
        meta = json.loads(match.group(1))
    except ValueError:
        return rest
    available = meta.get("availability") or []
    if not available:
        return rest
    line = "Available: " + ", ".join(re.sub(r"(\.0)*\s*-\s*$", "+", a).replace(": ", " ") for a in available)
    title, _, body = rest.partition("\n")
    if title.startswith("#"):
        return f"{title}\n\n{line}\n{body}"
    return f"{line}\n\n{rest}"


def cmd_apple(path, max_tokens=MAX_TOKENS, get=None):
    url = apple_url(path)
    text = tidy_apple((get or fetch)(url, None))
    source = f"\n\nSource: {url[:-3]}"
    return sized(cap([unescape_prose(text)], max_tokens, reserve=len(source)) + source)


def unescape_prose(text):
    """Turn HTML entities (&copy;) back into characters outside code fences."""
    parts = FENCE_LINE.split(text)
    in_code = False
    for i in range(0, len(parts), 2):
        if not in_code:
            parts[i] = html.unescape(parts[i])
        if i + 1 < len(parts):
            in_code = not in_code
    return "".join(parts)


def sized(text):
    """End with the answer's size, so a session sees what it spent."""
    return f"{text}\n\n(~{(len(text) + CHARS_PER_TOKEN - 1) // CHARS_PER_TOKEN} tokens)"


def main(argv=None):
    parser = argparse.ArgumentParser(prog="lookup.py", description="Library docs in at most 2,000 tokens.")
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("find", help="the top five Context7 library IDs")
    p.add_argument("library")
    p.add_argument("question", nargs="?")
    p = sub.add_parser("docs", help="Context7's answer to a question about one library")
    p.add_argument("library_id")
    p.add_argument("question")
    p.add_argument("--version")
    p.add_argument("--max-tokens", type=int, default=MAX_TOKENS)
    p = sub.add_parser("apple", help="Apple's Markdown page for a symbol")
    p.add_argument("path")
    p.add_argument("--max-tokens", type=int, default=MAX_TOKENS)
    args = parser.parse_args(argv)
    max_tokens = max(200, min(getattr(args, "max_tokens", MAX_TOKENS), MAX_TOKENS))
    try:
        if args.command == "find":
            out = cmd_find(args.library, args.question, key=api_key())
        elif args.command == "docs":
            out = cmd_docs(args.library_id, args.question, args.version, max_tokens, key=api_key())
        else:
            out = cmd_apple(args.path, max_tokens)
    except LookupError_ as e:
        print(f"docs-lookup: {e}", file=sys.stderr)
        return 1
    print(out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
