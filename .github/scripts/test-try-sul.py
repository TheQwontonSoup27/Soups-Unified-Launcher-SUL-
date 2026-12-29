"""Checks tools/try-sul.py with a made-up SUL.

    python .github/scripts/test-try-sul.py
"""

import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOL = Path(__file__).resolve().parents[2] / "tools" / "try-sul.py"

# What the made-up SUL does first: it finds the file that the page's own messages belong in.
PAGE = """
import os, re, sys, time
page = re.search('--log-file="(.+?)"', os.environ["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"])[1]
"""


class TrySul(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        # With a space, as in "Github Repositories".
        self.project = Path(folder.name).resolve() / "my project"
        (self.project / "tools").mkdir(parents=True)
        shutil.copy(TOOL, self.project / "tools")

    def run_tool(self, *command, typed=""):
        tool = self.project / "tools" / TOOL.name
        done = subprocess.run([sys.executable, "-X", "utf8", tool, *command], input=typed, capture_output=True, encoding="utf-8", timeout=60)
        self.assertEqual(done.stderr, "")
        return done.stdout

    def sul(self, does, typed=""):
        """What the tool shows when SUL does this, and what its log says then."""
        shown = self.run_tool(sys.executable, "-X", "utf8", "-c", PAGE + does, typed=typed)
        [log] = [path for path in (self.project / "logs").iterdir() if "page" not in path.name]
        self.assertIn(str(log), shown)
        self.assertEqual(log.suffix, ".log", "git leaves out nothing else")
        return shown, log.read_text("utf-8")

    def test_what_went_wrong_is_shown_and_kept(self):
        shown, log = self.sul("""
print("2026-01-02T03:04:05.000006Z  INFO sul: SUL starts", flush=True)
print("2026-01-02T03:04:06.000006Z  WARN sul: a folder is gone: Spiele für zwei", flush=True)
print("thread 'main' panicked at src/lib.rs:1:1:", file=sys.stderr, flush=True)
sys.exit(101)
""")
        for wrong in ["a folder is gone: Spiele für zwei", "panicked at src/lib.rs", "stopped by itself", "101"]:
            self.assertIn(wrong, shown)
            self.assertIn(wrong, log)
        self.assertIn("SUL starts", log)
        self.assertNotIn("SUL starts", shown)

    def test_it_says_when_nothing_went_wrong(self):
        shown, log = self.sul("""print("2026-01-02T03:04:05.000006Z  INFO sul: SUL starts")""")
        self.assertIn("no problems", shown)
        self.assertNotIn("stopped by itself", shown)

    def test_what_the_owner_types_goes_into_the_log(self):
        shown, log = self.sul("""
print("before", flush=True)
time.sleep(1)
print("after", flush=True)
""", typed="the button is grey\n\nand the picture is gone, naïve\n\n")
        lines = log.splitlines()
        said = [n for n, line in enumerate(lines) if "NOTE the button is grey" in line or "NOTE and the picture is gone, naïve" in line]
        self.assertEqual(len(said), 2, "an empty line does not end it while SUL is open")
        self.assertLess(max(said), lines.index("after"))
        self.assertRegex(lines[said[0]], r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{6}Z  NOTE ")
        self.assertIn("no problems", shown)

    def test_errors_of_the_page_are_shown_too(self):
        shown, _ = self.sul("""
open(page, "w", encoding="utf-8").write('''[1:2:0102/030405.006:WARNING:some_file.cc:7] not about SUL
[1:2:0102/030405.006:INFO:CONSOLE:12] "Uncaught Error: the list is broken", source: index.js (12)
''')
""")
        self.assertIn("the list is broken", shown)
        self.assertNotIn("not about SUL", shown)

    def test_a_sul_that_is_open_already_is_pointed_out(self):
        shown, _ = self.sul("""print("2026-01-02T03:04:05.000006Z  INFO sul: SUL is already open; its window was asked to come to the front")""")
        self.assertIn("Close SUL", shown)
        self.assertNotIn("no problems", shown)

    def test_it_says_what_to_do_when_sul_is_not_built(self):
        for program in [(), ("gone.exe",)]:
            self.assertIn("run-sul.ps1", self.run_tool(*program))
        self.assertFalse((self.project / "logs").exists())


if __name__ == "__main__":
    unittest.main()
