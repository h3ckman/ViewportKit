#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Offline tests for lookup.py, on responses saved from real calls in fixtures/ (h3ckman/forge#230).

Run: python3 tools/claude/skills/docs-lookup/test_lookup.py (tools/claude/test.sh runs it)."""
import contextlib
import http.client
import io
import os
import subprocess
import sys
import unittest
import urllib.error
import urllib.parse
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import lookup  # noqa: E402

FAKE_KEY = "ctx7sk-test-not-a-real-key"


def fixture(name):
    with open(os.path.join(HERE, "fixtures", name), encoding="utf-8") as f:
        return f.read()


class Recorder:
    """A stand-in for lookup.fetch: records the URL and key, returns a saved body."""

    def __init__(self, body):
        self.body, self.calls = body, []

    def __call__(self, url, key=None):
        self.calls.append((url, key))
        return self.body

    def params(self):
        return dict(urllib.parse.parse_qsl(urllib.parse.urlsplit(self.calls[-1][0]).query))


class FindTests(unittest.TestCase):
    def test_lists_ids_with_trust_and_update(self):
        get = Recorder(fixture("search-swiftui.json"))
        out = lookup.cmd_find("swiftui", "swipe actions", get=get)
        self.assertIn("/websites/developer_apple_swiftui  SwiftUI  trust 10  updated 2026-12-14", out)
        self.assertEqual(len(out.splitlines()), 2)
        self.assertEqual(get.params(), {"libraryName": "swiftui", "query": "swipe actions"})
        self.assertTrue(get.calls[0][0].startswith("https://context7.com/api/v2/libs/search?"))

    def test_at_most_five(self):
        many = '{"results": [' + ",".join(
            f'{{"id": "/o/p{i}", "title": "P{i}", "trustScore": 5, "lastUpdateDate": "2026-01-0{i}T00:00:00Z"}}'
            for i in range(1, 9)) + "]}"
        out = lookup.cmd_find("p", None, get=Recorder(many))
        self.assertEqual(len(out.splitlines()), 5)

    def test_no_match_and_bad_json(self):
        self.assertIn("No library matches", lookup.cmd_find("zzz", None, get=Recorder('{"results": []}')))
        with self.assertRaises(lookup.LookupError_):
            lookup.cmd_find("zzz", None, get=Recorder("<html>"))


class DocsTests(unittest.TestCase):
    def test_answer_names_the_api_under_budget(self):
        get = Recorder(fixture("context-swipe-actions.txt"))
        out = lookup.cmd_docs("/websites/developer_apple_swiftui", "coordinate swipe actions in a ScrollView", get=get)
        self.assertIn("swipeActionsContainer()", out)
        self.assertLessEqual(len(out), 2000 * 4)
        self.assertEqual(get.params()["type"], "txt")
        self.assertEqual(get.params()["libraryId"], "/websites/developer_apple_swiftui")

    def test_id_without_slash_and_version(self):
        get = Recorder(fixture("context-swipe-actions.txt"))
        lookup.cmd_docs("websites/developer_apple_swiftui", "q", version="v1.2", get=get)
        self.assertEqual(get.params()["libraryId"], "/websites/developer_apple_swiftui")
        self.assertEqual(get.params()["version"], "v1.2")

    def test_repeated_code_dropped(self):
        out = lookup.cmd_docs("/x/y", "q", get=Recorder(fixture("context-swipe-actions.txt")))
        self.assertEqual(out.count("delete(item)"), 1)
        self.assertIn("(same as above)", out)

    def test_repeated_chunks_dropped(self):
        sep = "\n\n--------------------------------\n\n"
        body = sep.join(["### A\n\nalpha text", "### B\n\nbeta text", "### A\n\nalpha   text", "### C\n\ngamma"])
        out = lookup.cmd_docs("/x/y", "q", get=Recorder(body))
        self.assertEqual(out.count("### A"), 1)
        self.assertIn("### C", out)

    def test_cut_at_budget_says_so(self):
        sep = "\n\n--------------------------------\n\n"
        body = sep.join(f"### Part {i}\n\n" + f"line {i} of words that fill the budget\n" * 40 for i in range(20))
        out = lookup.cmd_docs("/x/y", "q", max_tokens=500, get=Recorder(body))
        self.assertLessEqual(len(out), 500 * 4)
        self.assertIn("[cut at ~500 tokens", out)

    def test_cut_closes_an_open_fence(self):
        body = "### Code\n\n```swift\n" + "let x = 1 // some code here\n" * 200 + "```\n"
        out = lookup.cmd_docs("/x/y", "q", max_tokens=300, get=Recorder(body))
        before_note = out.split("[cut at")[0]
        self.assertEqual(before_note.count("```") % 2, 0)

    def test_empty_answer(self):
        self.assertIn("nothing on that question", lookup.cmd_docs("/x/y", "q", get=Recorder("  ")))


class AppleTests(unittest.TestCase):
    def test_url(self):
        want = "https://developer.apple.com/documentation/swiftui/view/swipeactionscontainer().md"
        for path in ("swiftui/view/swipeactionscontainer()", "SwiftUI/View/swipeActionsContainer()",
                     "/documentation/swiftui/view/swipeactionscontainer()",
                     "https://developer.apple.com/documentation/swiftui/view/swipeactionscontainer().md"):
            self.assertEqual(lookup.apple_url(path), want, path)
        self.assertTrue(lookup.apple_url("swiftui/view/swipeactions(edge:allowsfullswipe:content:)")
                        .endswith("swipeactions(edge:allowsfullswipe:content:).md"))

    def test_long_page_stays_under_the_cap(self):
        page = "# Long\n\n" + "A sentence of Apple's prose that goes on.\n" * 1000
        for tokens in (2000, 500):
            out = lookup.cmd_apple("swiftui/view/some(long:path:with:labels:)", max_tokens=tokens, get=Recorder(page))
            self.assertLessEqual(len(out), tokens * 4)
            self.assertIn("[cut at", out)
            self.assertIn("Source: https://developer.apple.com/documentation/", out)

    def test_bad_paths_refused(self):
        for path in ("", "../etc", "swiftui view", "a?b=c", "x@evil.com/y", "swiftui/#x"):
            with self.assertRaises(lookup.LookupError_, msg=path):
                lookup.apple_url(path)

    def test_page_with_availability(self):
        get = Recorder(fixture("apple-swipeactionscontainer.txt"))
        out = lookup.cmd_apple("swiftui/view/swipeactionscontainer()", get=get)
        self.assertTrue(out.startswith("# swipeActionsContainer()"))
        self.assertIn("Available: iOS 27+, iPadOS 27+", out)
        self.assertNotIn("preciseIdentifier", out)
        self.assertIn("Source: https://developer.apple.com/documentation/swiftui/view/swipeactionscontainer()", out)
        self.assertIsNone(get.calls[0][1], "Apple never gets the Context7 key")
        self.assertIn("Copyright \u00a9", out)
        self.assertNotIn("&copy;", out)
        self.assertRegex(out, r"\(~\d+ tokens\)$")

    def test_entities_in_code_stay(self):
        page = "# T\n\nA &amp; B\n\n```\nlet s = \"&amp;\"\n```\n"
        out = lookup.cmd_apple("swiftui/t", get=Recorder(page))
        self.assertIn("A & B", out)
        self.assertIn('"&amp;"', out)


class FakeResponse(io.BytesIO):
    def __enter__(self):
        return self

    def __exit__(self, *a):
        return False


class FetchTests(unittest.TestCase):
    def request_for(self, key):
        seen = {}

        def urlopen(request, timeout=None):
            seen["headers"] = dict(request.header_items())
            seen["request"] = request
            return FakeResponse(b"ok")

        with mock.patch("urllib.request.urlopen", urlopen):
            self.assertEqual(lookup.fetch("https://context7.com/api/v2/x", key), "ok")
        self.request = seen["request"]
        return seen["headers"]

    def test_key_not_sent_on_redirect(self):
        self.request_for(FAKE_KEY)
        self.assertNotIn("Authorization", self.request.headers, "an ordinary header follows redirects")
        for target in ("https://elsewhere.example/x", "https://context7.com/api/v2/y"):
            redirected = urllib.request.HTTPRedirectHandler().redirect_request(
                self.request, io.BytesIO(b""), 302, "Found", {}, target)
            self.assertNotIn("Authorization", dict(redirected.header_items()), target)
            self.assertEqual(dict(redirected.header_items()).get("X-context7-benchmark"), "skip")

    def test_benchmark_skip_always_and_key_only_when_there_is_one(self):
        headers = self.request_for(None)
        self.assertEqual(headers.get("X-context7-benchmark"), "skip")
        self.assertNotIn("Authorization", headers)
        headers = self.request_for(FAKE_KEY)
        self.assertEqual(headers.get("X-context7-benchmark"), "skip")
        self.assertEqual(headers.get("Authorization"), "Bearer " + FAKE_KEY)

    def check_error(self, exc, words):
        def urlopen(request, timeout=None):
            raise exc

        with mock.patch("urllib.request.urlopen", urlopen):
            with self.assertRaises(lookup.LookupError_) as ctx:
                lookup.fetch("https://context7.com/api/v2/x", FAKE_KEY)
        message = str(ctx.exception)
        self.assertIn(words, message)
        self.assertNotIn(FAKE_KEY, message)
        self.assertNotIn("\n", message)

    def http_error(self, code):
        return urllib.error.HTTPError("https://context7.com/api/v2/x", code, "x", {}, io.BytesIO(b"{}"))

    def test_errors_are_one_line_without_the_key(self):
        self.check_error(self.http_error(401), "401")
        self.check_error(self.http_error(429), "rate limit")
        self.check_error(self.http_error(404), "not found")
        self.check_error(self.http_error(500), "HTTP 500")
        self.check_error(urllib.error.URLError("no route"), "network error")
        self.check_error(TimeoutError("timed out"), "network error")

    def test_cut_off_response_is_one_line(self):
        class CutOff(FakeResponse):
            def read(self, *a):
                raise http.client.IncompleteRead(b"partial", 500)

        with mock.patch("urllib.request.urlopen", lambda request, timeout=None: CutOff(b"")):
            with self.assertRaises(lookup.LookupError_) as ctx:
                lookup.fetch("https://context7.com/api/v2/x", FAKE_KEY)
        self.assertIn("network error", str(ctx.exception))
        self.assertNotIn("\n", str(ctx.exception))
        self.assertNotIn(FAKE_KEY, str(ctx.exception))


class KeyTests(unittest.TestCase):
    def test_key_from_keychain(self):
        done = subprocess.CompletedProcess([], 0, stdout=FAKE_KEY + "\n", stderr="")
        with mock.patch("subprocess.run", return_value=done) as run:
            self.assertEqual(lookup.api_key(), FAKE_KEY)
        self.assertEqual(run.call_args[0][0], ["security", "find-generic-password", "-s", "context7-api-key", "-w"])

    def test_no_key_is_fine(self):
        missing = subprocess.CompletedProcess([], 44, stdout="", stderr="could not be found")
        with mock.patch("subprocess.run", return_value=missing):
            self.assertIsNone(lookup.api_key())
        with mock.patch("subprocess.run", side_effect=FileNotFoundError("security")):
            self.assertIsNone(lookup.api_key())


class MainTests(unittest.TestCase):
    def run_main(self, argv, body=None, error=None):
        def fake_fetch(url, key=None):
            self.urls.append(url)
            if error:
                raise error
            return body

        self.urls = []
        out, err = io.StringIO(), io.StringIO()
        with mock.patch.object(lookup, "fetch", fake_fetch), mock.patch.object(lookup, "api_key", lambda: FAKE_KEY), \
                contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            rc = lookup.main(argv)
        return rc, out.getvalue(), err.getvalue()

    def test_max_tokens_has_a_ceiling(self):
        body = "### Big\n\n" + "word " * 20000
        rc, out, _ = self.run_main(["docs", "/x/y", "q", "--max-tokens", "9000"], body=body)
        self.assertEqual(rc, 0)
        self.assertLessEqual(len(out), 2000 * 4 + 1)
        self.assertIn("[cut at ~2000 tokens", out)

    def test_failure_exits_non_zero_with_one_line(self):
        rc, out, err = self.run_main(["find", "swiftui"], error=lookup.LookupError_("rate limit reached (429)"))
        self.assertEqual(rc, 1)
        self.assertEqual(out, "")
        self.assertEqual(err.count("\n"), 1)
        self.assertNotIn(FAKE_KEY, err)

    def test_three_commands(self):
        self.assertEqual(self.run_main(["find", "swiftui"], body=fixture("search-swiftui.json"))[0], 0)
        rc, out, _ = self.run_main(["docs", "/websites/developer_apple_swiftui", "swipe"],
                                   body=fixture("context-swipe-actions.txt"))
        self.assertIn("swipeActionsContainer", out)
        rc, out, _ = self.run_main(["apple", "swiftui/view/swipeactionscontainer()"],
                                   body=fixture("apple-swipeactionscontainer.txt"))
        self.assertEqual(rc, 0)
        self.assertTrue(self.urls[-1].startswith("https://developer.apple.com/documentation/"))


class FixtureTests(unittest.TestCase):
    def test_fixtures_hold_no_key(self):
        for name in os.listdir(os.path.join(HERE, "fixtures")):
            text = fixture(name)
            self.assertNotIn("ctx7sk", text, name)
            self.assertNotIn("Bearer", text, name)


if __name__ == "__main__":
    unittest.main(verbosity=1)
