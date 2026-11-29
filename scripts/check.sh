#!/usr/bin/env bash
# The local counterpart of CI's Linux lanes on the pinned toolchain: format, lint (including the
# depth-2 feature powerset), test, docs and policy. The powerset needs cargo-hack and the shell
# lint needs shellcheck, and the workflow lint needs actionlint besides; without one the script warns
# once, skips that gate and returns the status of the others.
#
# Only CI covers: the macOS and Windows builds, the minimum Rust version (run it here with
# scripts/check-features.sh msrv --locked), the weekly run that rebuilds the registry consumers
# whatever changed, the scheduled fresh-dependency and vendor-drift lanes,
# the pull request title check (scripts/check-pr-title.sh) and the release workflow's publication
# gate.
# Usage: scripts/check.sh [--skip-format]
set -euo pipefail
cd "$(dirname "$0")/.."

skip_format=false
for arg in "$@"; do
  case "$arg" in
    --skip-format) skip_format=true ;;
    *) echo "unknown flag: $arg (expected --skip-format)" >&2; exit 2 ;;
  esac
done

run() { echo "▶ $*"; "$@"; }

if [ "$skip_format" = false ]; then
  run cargo fmt --all -- --check
  run dprint check
fi
run scripts/test-release.sh
run scripts/test-check-release-ci.sh
run scripts/test-prerelease-toolchain.sh
run scripts/test-prerelease-package.sh
run scripts/test-vendor-drift.sh
run scripts/test-package-admission.sh
run python3 scripts/test-package-fixtures.py
run scripts/package-fixtures.py --check
run scripts/check-dev-dependencies.sh
run python3 scripts/test-resolved-acp-schema.py
run python3 scripts/test-resolved-acp-schema-config.py
run python3 scripts/check-resolved-acp-schema.py
run scripts/check-bench-runner.sh
run scripts/test-bench-runner.sh
run scripts/test-consumer-pin.sh
run scripts/test-fresh-receipt.sh
run scripts/test-check-powerset.sh
run scripts/test-run-without-self-dev-dependency.sh
run python3 scripts/test-check-tool-pins.py
run scripts/check-tool-pins.py
run python3 scripts/test-check-dprint-plugins.py
run scripts/check-dprint-plugins.py
run scripts/test-check-script-tests.sh
run scripts/test-check-shellcheck.sh
run scripts/test-prune-rust-caches.sh
run scripts/test-prune-rust-toolchains.sh
run scripts/test-check-actionlint.sh
run scripts/test-install-actionlint.sh
run scripts/check-script-tests.sh
run scripts/test-check-gate-needs.sh
# CI's Policy job installs shellcheck and runs the same gate; here it is optional like cargo-hack.
if command -v shellcheck >/dev/null 2>&1; then
  run scripts/check-shellcheck.sh
else
  echo "warning: shellcheck not found on PATH; skipped the shell lint that CI runs (see docs/testing.md)" >&2
fi
# The workflow lint calls shellcheck on each `run:` block, so it needs both tools.
if command -v actionlint >/dev/null 2>&1 && command -v shellcheck >/dev/null 2>&1; then
  run scripts/check-actionlint.sh
else
  echo "warning: actionlint or shellcheck not found on PATH; skipped the workflow lint that CI runs (scripts/install-actionlint.sh <bin-dir>, see docs/testing.md)" >&2
fi
run scripts/test-check-tls.sh
run scripts/test-check-standalone.sh
# The registry consumers build the published release, so they are rebuilt only when this branch or
# the working tree changed their inputs, as in CI. Without an origin/main to compare with, and in a
# bare `scripts/check-standalone.sh`, they always are.
standalone_base=$(git merge-base origin/main HEAD 2>/dev/null || true)
run scripts/check-standalone.sh ${standalone_base:+--changed-since "$standalone_base"}
run cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
# Selects test targets, so it runs in the copy without the crates' self dev-dependency.
run scripts/run-without-self-dev-dependency.sh cargo clippy --workspace --all-targets --no-default-features --locked -- -D warnings
# The same driver and lane as the `powerset` job in ci.yml; scripts/test-check-powerset.sh pins the two together.
if cargo hack --version >/dev/null 2>&1; then
  run scripts/check-features.sh powerset --locked
else
  echo "warning: cargo-hack not found on PATH; skipped the depth-2 feature powerset that CI runs (cargo install cargo-hack --locked)" >&2
fi
run cargo nextest run --workspace --all-features --locked
# The run above links `mango-agent-acp`, which turns on `serde_json/preserve_order` for the whole
# workspace. One package alone is built without it, where the byte-pinning tests see a sorted `Map`.
run cargo nextest run -p mango-agent-claude --locked
run cargo nextest run -p mango-agent-codex --locked
run cargo test --doc --workspace --all-features --locked
RUSTDOCFLAGS="-D warnings" run cargo doc --no-deps --workspace --all-features --locked
run cargo deny check -D unmatched-skip -D unnecessary-skip
run scripts/test-check-deny.sh
run scripts/check-versions.sh
run scripts/check-tls.sh
echo "✓ check passed"
