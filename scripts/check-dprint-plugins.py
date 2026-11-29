#!/usr/bin/env python3
"""Require every dprint plugin to name the SHA-256 of the file it downloads.

`dprint check` fetches each plugin in `dprint.json` from its URL on a machine that has not cached
it, which is every CI run. A URL with a version in it still serves whatever the host sends. With
`url@sha256` dprint refuses a file that differs, so a formatting verdict cannot change, and no
other code can run as a plugin, on a commit that touched nothing.

To move a plugin: change the version in the URL and replace the digest with
`curl -fsSL <url> | sha256sum`.

Usage: check-dprint-plugins.py [CONFIG]   # default: dprint.json
"""
import json
import pathlib
import re
import sys

PINNED = re.compile(r"^https://[^@\s]+\.wasm@[0-9a-f]{64}$")


def check(config):
    """Returns (problems, count): the refusals, and how many plugins the config names."""
    path = pathlib.Path(config)
    try:
        document = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        return [f"{config}: expected a readable JSON dprint config | received: {error}"], 0
    plugins = document.get("plugins") if isinstance(document, dict) else None
    if not isinstance(plugins, list) or not plugins:
        return [f"{config}: expected a non-empty plugins list | received: {json.dumps(plugins)}"], 0
    problems = [
        f"{config}: expected a plugin as https://<host>/<file>.wasm@<64 lowercase hex sha256> | "
        f"received: {json.dumps(plugin)}"
        for plugin in plugins
        if not (isinstance(plugin, str) and PINNED.match(plugin))
    ]
    return problems, len(plugins)


def main(arguments):
    if len(arguments) > 1 or any(argument.startswith("-") for argument in arguments):
        print(f"usage: check-dprint-plugins.py [CONFIG] | received: {' '.join(arguments)}", file=sys.stderr)
        return 2
    problems, count = check(arguments[0] if arguments else "dprint.json")
    if problems:
        print("\n".join(problems), file=sys.stderr)
        return 1
    print(f"dprint plugins: {count} plugins, each with its sha256")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
