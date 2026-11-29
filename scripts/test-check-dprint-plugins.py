#!/usr/bin/env python3
"""Run scripts/check-dprint-plugins.py against throwaway configs and the real one."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent.parent
CHECK = ROOT / "scripts/check-dprint-plugins.py"
DIGEST = "714aea7555dd9831861be466da8b26b2d92316d3cde550ef3e1f63b31f4ea302"
MARKDOWN = "https://plugins.dprint.dev/markdown-0.29.0.wasm"


class DprintConfig:
    """A temporary dprint config holding the given text."""

    def __init__(self, text):
        self.temporary = tempfile.TemporaryDirectory(prefix="mea-dprint-plugins-test.")
        self.path = Path(self.temporary.name) / "dprint.json"
        self.path.write_text(text, encoding="utf-8")

    @classmethod
    def with_plugins(cls, plugins):
        return cls(json.dumps({"plugins": plugins}))

    def run(self, *arguments):
        return subprocess.run(
            [sys.executable, "-I", str(CHECK), *arguments, str(self.path)],
            capture_output=True,
            text=True,
            check=False,
        )


class DprintPlugins(unittest.TestCase):
    def test_plugins_with_a_digest_pass_and_are_counted(self):
        config = DprintConfig.with_plugins(
            [f"{MARKDOWN}@{DIGEST}", f"https://plugins.dprint.dev/g-plane/pretty_yaml-v0.6.0.wasm@{DIGEST}"]
        )
        result = config.run()
        self.assertEqual((result.returncode, result.stderr), (0, ""))
        self.assertEqual(result.stdout, "dprint plugins: 2 plugins, each with its sha256\n")

    def test_a_plugin_without_a_usable_digest_is_refused_with_its_value(self):
        refused = (
            MARKDOWN,
            f"{MARKDOWN}@",
            f"{MARKDOWN}@{DIGEST[:63]}",
            f"{MARKDOWN}@{DIGEST.upper()}",
            f"http://plugins.dprint.dev/markdown-0.29.0.wasm@{DIGEST}",
            f"https://plugins.dprint.dev/markdown-0.29.0.json@{DIGEST}",
            7,
        )
        for plugin in refused:
            with self.subTest(plugin=plugin):
                config = DprintConfig.with_plugins([f"{MARKDOWN}@{DIGEST}", plugin])
                result = config.run()
                self.assertEqual(result.returncode, 1)
                self.assertEqual(
                    result.stderr,
                    f"{config.path}: expected a plugin as https://<host>/<file>.wasm@<64 lowercase hex sha256> | "
                    f"received: {json.dumps(plugin)}\n",
                )

    def test_a_config_without_plugins_is_refused(self):
        for text, received in (('{"plugins": []}', "[]"), ('{"lineWidth": 100}', "null"), ("[]", "null")):
            with self.subTest(text=text):
                config = DprintConfig(text)
                result = config.run()
                self.assertEqual(result.returncode, 1)
                self.assertEqual(
                    result.stderr,
                    f"{config.path}: expected a non-empty plugins list | received: {received}\n",
                )

    def test_an_unreadable_config_is_refused_by_name(self):
        config = DprintConfig("{not json")
        result = config.run()
        self.assertEqual(result.returncode, 1)
        self.assertIn(f"{config.path}: expected a readable JSON dprint config | received: ", result.stderr)

    def test_an_unknown_flag_is_a_usage_error(self):
        result = DprintConfig.with_plugins([f"{MARKDOWN}@{DIGEST}"]).run("--fix")
        self.assertEqual(result.returncode, 2)
        self.assertIn("usage: check-dprint-plugins.py [CONFIG] | received: --fix", result.stderr)

    def test_the_repository_config_passes(self):
        result = subprocess.run(
            [sys.executable, "-I", str(CHECK), str(ROOT / "dprint.json")],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual((result.returncode, result.stderr), (0, ""))


if __name__ == "__main__":
    unittest.main()
