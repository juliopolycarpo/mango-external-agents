# Claude Code harness (`mango-agent-claude`)

Drives the `claude` CLI a user already installed, through the headless surface Anthropic
documents, over one child process per turn. It never logs in, never reads a credential and never
downloads a binary.

Facts below were re-checked on 2026-09-17 against `claude` **2.1.270** and the vendor's own pages.
Re-verify before relying on them; `mea capture --harness claude` regenerates the public contract
under `fixtures/claude/contract/`.

Compliance posture: see [compliance.md](compliance.md).

## Public-contract refresh — 2026-11-28

The current public-contract pin is **2.1.332**, published 2026-11-25 and the newest release; it is
past the three-day release-age policy. The weekly drift lane (#564) compared 2.1.330; the pin skips
ahead to 2.1.332 and its help text is byte-identical to the 2.1.330 one. `scripts/install-vendor-cli.sh`
verified the official Linux x64 archive against the recorded checksum before `mea capture`
regenerated the contract, and `scripts/package-fixtures.py` synchronized the crate-local copies.

Only `version.json` and `help.txt` change. The flag inventory in `cli-surface.json` is
byte-identical to 2.1.325, so no option was added, removed or renamed. Every description that moved
is wording, apart from five that add a fact: `--bare` and `--safe-mode` now say the hooks of an
organization's managed plugins stay on, `--restricted` says it starts no plugin language servers,
`--name` says it also names a new cloud session, and `--autocompact` now reads "at least 100k
tokens" where it read "100k–1M tokens". The other help hunks reword descriptions
(`--add-dir`, `--fallback-model`, `--tools` and similar). The harness passes `--print`, `--output-format`, `--input-format`, `--verbose`,
`--include-partial-messages`, `--model`, `--effort`, `--resume`, `--session-id`,
`--permission-mode`, `--mcp-config`, `--json-schema` and `--allowed-tools`, plus `--bare` when the
host asks for it; all are still declared and the harness reads only the option declarations under
`Options:` (`help::declared_options`), never the descriptions. The `--bare` note concerns
plugin hooks that the host's own configuration already governs, and the library neither
installs plugins nor reads their hooks, so no argument, error mapping, cancellation or permission
handling changes. This capture is not an authenticated turn. Source:
https://code.claude.com/docs/en/cli-reference.md.

## Previous refresh — 2026-11-17

The 2.1.325 pin was the newest release past
the three-day release-age policy on that date (2.1.326 was younger). `scripts/install-vendor-cli.sh`
verified its official release archive against the recorded checksum before `mea capture`
regenerated the contract. The version moves and one help row changes: the `rm` subcommand's
description now reads "If it's safe, remove a background session from the list and delete its
worktree. Its conversation is kept: `claude --resume` lists it." The flag inventory in
`cli-surface.json` is byte-identical to 2.1.322. The harness reads only the option declarations
under `Options:` (`help::declared_options`), never the `Commands:` rows, so no argument or parser
change follows. This capture is not an authenticated turn. Source:
https://code.claude.com/docs/en/cli-reference.md.

## Previous refresh — 2026-11-13

The 2.1.322 pin was the newest release past the three-day window on that date (2.1.323 and later
were younger). Apart from the version, its capture was byte-identical to the 2.1.318 one.

## Earlier refresh — 2026-11-07

The 2.1.318 contract added `--desktop` to the CLI flag inventory; existing harness arguments
remained present. Help descriptions and command listings also changed, so help was not
byte-identical to 2.1.270. Historical behavior observations retain their dates and versions.
The headless reference's current opt-in `--bare` wording is covered alongside the older wording;
contradictory default claims and unknown text fail the reference watch. Source:
https://code.claude.com/docs/en/headless.

## The executable and the version gate

|                   |                                                                                           |
| ----------------- | ----------------------------------------------------------------------------------------- |
| Executable        | `claude`, resolved by the host's launcher or pinned with `ClaudeHarness::with_executable` |
| Version read from | `claude --version`, e.g. `2.1.270 (Claude Code)`                                          |
| Minimum driven    | **2.1.211**                                                                               |
| Transport kinds   | `stdio` only; anything else is `Error::UnsupportedTransport` before a spawn               |

2.1.211 is where `--forward-subagent-text` arrived ("Added `--forward-subagent-text` flag and
`CLAUDE_CODE_FORWARD_SUBAGENT_TEXT` environment variable to include subagent text and thinking in
stream-json output" —
[changelog](https://code.claude.com/docs/en/changelog)). Every turn passes that flag, so a build
without it fails at startup.

**The flag surface is the gate; the version is the fallback.** `claude --help` is parsed for the
flags and vocabularies this harness depends on. A repackaged or backported build that has every
flag a turn passes stays usable, even below the pin. Discovery reports a parsed surface missing one
of those flags as `GateVerdict::MissingRequiredSurface`; opening returns `Error::Protocol` with a
static expected shape and no raw help text. A `--help` that yielded neither the permission modes
nor any required flag is unreadable, never "a binary with no options": a parsed old version then
reports `GateVerdict::VersionTooOld`, while a current or unreadable version reports
`GateVerdict::Unknown` and opening returns a distinct safe `Error::Protocol` refusal. A multi-line
wrapper banner can include its own version, so discovery reads the version from the line that
identifies Claude Code rather than accepting the first version in all stdout. A single bare version
remains accepted for the documented compact form. A version is a token of exactly three dotted
numbers, with an optional leading `v` and an optional pre-release or build suffix; it is compared
with the pin by the core `version` module, the same dotted-number comparison the Codex and ACP
harnesses use, which drops the suffix.
The public `version::is_supported` predicate applies that same Claude token grammar, including
three numeric components without leading zeros and valid SemVer suffix identifiers.

Probe output that may be incomplete is never read as a verdict. A read error before the CLI closed
stdout, a line over the host's line cap, more than 1 MiB of stdout (the largest captured help is
21,401 bytes, about 2% of that cap) or the 15 s timeout cut a probe short, and what each probe
concludes from the lines that did arrive differs:

- `--help` is strict: a cut-off listing is unestablished, so discovery reports
  `GateVerdict::Unknown` rather than `MissingRequiredSurface`. Missing lines cannot show that a flag
  is absent.
- `--version` uses the complete lines it read, because an incomplete read proves the binary ran. A
  banner line that names Claude Code and arrived whole still supplies the version, as if the read
  had finished. A cut-off read is read strictly: a lone line that lacks the "Claude Code" banner,
  including the bare compact form `2.1.270`, is not trusted, because the banner line behind a
  wrapper's own preamble may be the one that was lost. Otherwise, and when no line arrived, the CLI
  is installed with an unreadable version and the gate comes from `--help`, as for an unparseable
  banner. Discovery then reports no `version` at all rather than the lines that arrived, so a
  receipt never hands a wrapper's number back to opening as if it were Claude Code's. A child
  that starts but prints nothing also counts as installed with an unreadable version. Opening is
  never refused as "a CLI that reported no version" for a read that failed part way.
- `auth status` gives the lines that arrived to the same parser as a complete read, which trusts
  only a whole JSON object. A status document that arrived complete keeps its answer, so a
  signed-in account keeps `auto` even if later output failed. A document cut off inside the object
  is not parsed and the answer is unknown authentication, which leaves `auto` unavailable, as for
  any unknown account.

A probe whose underlying error is `Error::ProgramNotFound` or `Error::Launch` contributes no
output. For `--version` the two differ: `ProgramNotFound` reports `GateVerdict::NotInstalled`, and
a `Launch` (a CLI on `PATH` without the execute bit, no file descriptors left) is returned from
`discover` as the launcher's own error, so a present CLI is never reported as absent. `--help` and
`auth status` read both as "did not start" and degrade: an unreadable help surface leaves the gate
`Unknown`, an unreadable status leaves the account unknown. Other host errors reach the caller
with their typed cause and dispatch annotation. A cleanup failure retains its host-owned process
control even when its underlying cause is `Error::Launch` or `Error::ProgramNotFound`. The public
probe output returns `None` when no complete line arrived and `Some("")` when the complete output
is one empty line.

Anthropic's [CLI reference](https://code.claude.com/docs/en/cli-reference.md#cli-flags) cautions
that `claude --help` does not list every supported flag. This harness deliberately applies the
runtime gate only to the fixed argv it drives, each measured in the original 2.1.270 capture and
documented on the linked CLI and headless references. If a later build omits one of those required
flags from `--help`, opening refuses it even when the published reference still lists the flag.
The conservative limitation avoids treating a changed help grammar as proof that an untested child
will accept every argument. It can be relaxed only with a documented feature-detection surface or
a new pinned capture that demonstrates the exact argv; an arbitrary version-based fallback would
send an unverified flag after a user submitted a turn.

Two later builds change behaviour without changing what this harness may pass, so they are
recorded rather than gated on:

- **2.1.219** — nested subagent forwarding. Below it, `--forward-subagent-text` emits one level, so
  a depth-2 subagent's output is attributed to the wrong parent or dropped.
- **2.1.223** — `--resume <id>` stops being scoped to the project directory the session was created
  in. Documented only in the headless guide's own version note; the changelog entry for that
  release does not mention it, and
  [sessions.md](https://code.claude.com/docs/en/sessions.md) still describes the old behaviour
  unqualified. This harness passes the same working directory on resume either way, so the
  inconsistency cannot bite — but it is a live docs contradiction worth re-checking.

## Environment

Two variables survive the allowlist beyond the base list: `CLAUDE_CONFIG_DIR` and
`CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS` (see `pinned::VENDOR_ENVIRONMENT_KEYS`). The document for the
first is [Claude Code environment variables](https://code.claude.com/docs/en/env-vars), read
2026-10-13: "Override the configuration directory (default: `~/.claude`). All settings, session
history, and plugins are stored under this path." `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN` and
`CLAUDE_CODE_OAUTH_TOKEN` are deliberately absent.

The base allowlist reaches this CLI too: `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`,
`XDG_CACHE_HOME`, `APPDATA` and `LOCALAPPDATA`, beside `HOME`. Claude Code's documentation names
none of them. An observation on the installed `2.1.296` binary
(`strings -a <claude> | grep -o -E '.{100}XDG_CONFIG_HOME.{140}'`) shows it reading
`XDG_DATA_HOME`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME` and `XDG_STATE_HOME` in a per-application
directory resolver, `XDG_CONFIG_HOME` for git's global ignore file (`git/ignore`), and naming them in
lists of environment variables whose purpose was not determined. Which account a run uses is
decided by `CLAUDE_CONFIG_DIR` or `~/.claude`, per the document above; whether the resolver feeds
anything the harness depends on was not determined.

## Fixture capture

`mea capture --harness claude` (without `--transcripts`) runs only `claude --version` and `claude --help`. It writes the raw
help text, a parsed CLI surface, and a version record under `fixtures/claude/contract/`. The command
does not read `claude auth status`, open a session, or send a prompt, so the pinned drift job can
reproduce the directory without a login.

`fixtures/claude/historical/contract/auth-status.json`, the versioned files in
`fixtures/claude/help/`, and `fixtures/claude/transcripts/` are historical captures. They cover an
older CLI surface and authenticated turns that cannot be reproduced byte-for-byte. Keep them fixed;
do not regenerate them during a routine drift check. [Fixture rules](../fixtures/README.md) record
the distinction.

## Transcript capture

`mea capture --harness claude --transcripts --scenario structured-output --json-schema FILE`
records one real schema turn. It is the only capture that runs a Claude turn, so it needs the CLI
already signed in, and it spends a few tokens of that account. It never signs in, opens a browser or
reads a token: a signed-out CLI is refused with the vendor's own login command printed for the
operator to run.

The turn goes through `ClaudeHarness` with the schema read by the same file reader `mea turn
--json-schema` uses, so the argv is the harness's own. The harness has no raw-line API, so the
recorder hands the host a launcher that forwards every launch to the real one and copies the stdout
of the turn launch (the one with `--output-format stream-json`); `--version`, `--help` and
`auth status` pass through untouched. The session is opened read-only with approvals routed to the
user (`--permission-mode plan`), so the transcript does not depend on the operator's own default
mode. The prompt asks for no tool but `StructuredOutput`. If an approval or a question arrives
anyway the capture fails and leaves it unanswered.

The file is `fixtures/claude/transcripts/structured-output.jsonl` under `--out`: two `#` header lines
(`# claude/structured-output: ...` and `# capture {"claudeVersion": ..., "captureVersion": ...,
"capturedAtUnixSeconds": ...}`, where `claudeVersion` is the line `claude --version` printed), then
one redacted stream-json record per line. Unlike the bare lines of the older transcripts it starts
with `#` lines, so a reader has to skip them. It has no manifest.

`--model ID` runs the turn on that model, so a transcript can be reproduced at a chosen one. The id
goes through `OpenSession` as the configuration's model and becomes `--model ID` on the turn's argv,
after the harness's own shape check; a value that would read as a flag is refused before any process
starts. The file then carries a `# model: ID` line between the label and `# capture`, the line a
Codex transcript has. A Claude id that is not a plain vendor name (an ARN, a Vertex project path or
an inference-profile name) is written as `[REDACTED]`, like the same id in the body. Without the flag nothing changes: no `--model` on argv, no `# model:` line,
and the account's configured model applies. Any other `mea capture` is refused with
``(mea capture): expected --model with a transcript capture (--harness codex|claude --transcripts,
or `codex`) | received --model "<id>" with --harness <harness>``.

Qualification runs on the redacted lines, so a qualified file is the one on disk. It needs an
`assistant` record with a `tool_use` named `StructuredOutput` and a last `result` record whose
`structured_output` is a JSON object. A run without both writes `structured-output.unqualified.jsonl`
with `# unqualified capture` and fails; a failed run, or a child whose stop could not be confirmed,
writes `structured-output.partial.jsonl` with `# incomplete capture` and fails. Neither replaces a
qualified file, and a later qualified run removes them.

Redaction keeps wire structure and drops what a machine, a model or an account wrote: strings
outside a short structural list, credential, account and plan-usage members, the whole body of a
`rate_limit_event` beyond its ids, every `system/init` member the reducer does not read, and the
capture's own paths. Per-turn usage, cost and timing survive, because they describe the turn and
not the plan. The exact retained and redacted lists are in
[the fixtures README](../fixtures/README.md#what-a-claude-transcript-retains-and-redacts) and are
not repeated here.

## The surface driven

Every turn:

```
claude --print
       --input-format stream-json --output-format stream-json
       --verbose --include-partial-messages
       --forward-subagent-text
       [--permission-mode <mode>]
       [--permission-prompts none]
       (--session-id <uuid> | --resume <uuid>)
       [--model <id>] [--effort <level>] [--mcp-config <path>]
       [--json-schema <schema>]
```

- **`--print` with both stream-json formats** is the documented headless interface
  ([headless.md](https://code.claude.com/docs/en/headless.md)).
- **`--verbose --include-partial-messages`** are both needed for token-level deltas. Without them
  the stream arrives in whole messages and nothing renders until each block is complete.
- **The prompt is never in argv.** It is written as one `{"type":"user",…}` message on stdin, which
  is then closed. argv is world-readable in `ps` on every platform this runs on. The line is
  written from typed structs: its members are always `type, message`, then `role, content`
  inside, whether or not `serde_json/preserve_order` is on in the host's build.
- **Prompt input is bounded.** The write and stdin close share `Limits::request_timeout`. A dropped
  stream, host shutdown, `Session::cancel` or `Session::close` stops the child through the turn's
  one teardown owner instead of waiting for a blocked host sink. This follows Claude's documented
  stream-json stdin input and EOF-driven prompt boundary ([headless.md](https://code.claude.com/docs/en/headless.md)).
- **Omitted permissions preserve the user's CLI profile.** No permission mode or prompt override
  is passed until the host selects permissions. Claude's single mode flag requires both axes on
  the first selection; subsequent partial updates inherit the other axis. Accepted settings persist
  in `Session::snapshot().configuration.accepted` and are repeated on later batch invocations.
  Permission settings stay out of `observed`: a flag this harness put on a command line is a flag
  it encoded, not a setting the vendor reported it is running under. `system/init` does report a
  model for a live run, so that one value is published in
  `Session::snapshot().configuration.observed.model` ([headless.md](https://code.claude.com/docs/en/headless.md)).
- **`--permission-prompts none`** accompanies an explicit permission mode only on a build that
  declares it (2.1.259+). It is
  pinning, not a fix: the vendor's current default is `host`, and this harness is not an answering
  host, so a build whose default later *waits* would park every approval-needing turn until the
  idle timeout. `host` is never passed.
- **`--dangerously-skip-permissions`** and `--allow-dangerously-skip-permissions` are never passed.
  Full access uses `--permission-mode bypassPermissions`, the documented flag value.
- **`--bare`** is not passed. It skips hooks, MCP, CLAUDE.md and, decisively, never reads OAuth or
  the keychain — it authenticates only from `ANTHROPIC_API_KEY` or an `apiKeyHelper`. For the
  subscription sign-in this harness hosts, determinism and authentication are mutually exclusive,
  and this takes authentication. **Drift watch:** the vendor states "`--bare` is the recommended
  mode for scripted and SDK calls, and will become the default for `-p` in a future release"
  ([headless.md](https://code.claude.com/docs/en/headless.md)). When that lands, this harness must
  pin the non-bare behaviour explicitly.

## Session model

`claude --print` is a batch invocation: it reads a prompt, runs a turn and exits. Continuity is a
session id on disk, not a pipe staying open — so a session owns **no process**. It owns a session
id, and each turn spawns, streams and reaps its own child.

- **Opening starts no turn.** After discovery checks, the id is minted as a UUID
  ([`--session-id` requires a valid UUID](https://code.claude.com/docs/en/cli-reference)) so
  a host holds a resumable handle before any tokens are spent. The first turn passes
  `--session-id`; every later one passes `--resume`, using whatever handle the run's own
  `system/init` reported.
  UUID generation uses ring's operating-system randomness and returns a typed
  `Error::HostConfiguration` refusal on entropy failure. It also names the private MCP artifact
  directory for both new sessions and strict resumes, before directory creation or discovery
  probes. A new-session id failure after discovery uses the existing open-failure artifact
  cleanup; a strict resume reuses its native id.
- **`Session::ids()` and `Session::snapshot().ids` are the handle in force.** A run may report a
  `session_id` other than the one `--session-id` proposed, and from then on that is the only handle
  `--resume` accepts — so it is the one a host persists. The opening snapshot remains available to
  the host that retained it when the session was opened.
- **Strict resume is lazy and confirmed.** Opening does not launch a turn process, so the requested UUID
  remains an unverified candidate in `Session::ids()` while `SessionSnapshot::resumed` is false.
  The first turn passes it to `--resume`; only `system/init` echoing that exact UUID confirms the
  resumed snapshot. A missing, invalid or different id ends that turn with a failure instead
  of presenting another conversation as the requested history. It is `claude-stream-broken`
  carrying a protocol message; an errored `result` the CLI prints before any `system/init` adds the
  result's subtype as the failure's `vendor_code` (see
  [A strict resume the CLI refuses](#a-strict-resume-the-cli-refuses)). Conversation content or a result
  before that confirmation is refused without emitting it. A later turn is held to the same handle.
  When its `system/init` supplies an id, the [documented `--resume <uuid>` form](https://code.claude.com/docs/en/headless.md)
  requires it to be UUID-shaped and this harness requires it to match the persisted handle. A
  missing id remains tolerated because it makes no competing identity assertion. A malformed or
  different id fails that turn rather than replacing the handle a host persisted. Only the *first*
  turn's echo may replace the minted id, because that turn proposes one rather than naming an
  existing conversation.

  A failed strict verification, including a stream that ends before `system/init` without a host
  cancellation, leaves the session nonresumable even when native cleanup finishes through the
  host's graceful-interrupt path. Graceful cleanup establishes that the child exited; it cannot
  establish that the child had loaded the requested history. The next turn is refused before a new
  Claude process starts.

  **Fallback is explicitly unsupported.** The documented headless surface supplies no separate
  resume operation or conclusive cannot-resume result. Retrying any failed first turn under a new
  UUID could turn an authentication, transport or acceptance-unknown failure into a silent fresh
  chat. `ResumeMode::Fallback` therefore returns `Error::HostConfiguration` before probes, scratch
  files or a child process are created. It can be implemented only when the vendor supplies a
  recognized signal that safely authorizes a new conversation.

  The *shape* is checked, and that is a different question. A resume reference goes on the command
  line as `--resume <value>`, and an argv array stops shell injection but not **argument**
  injection: a stored handle beginning with `-` is read by the CLI's parser as a flag of its own,
  which is how a forgotten reference could put `--dangerously-skip-permissions` on a turn. The
  vendor documents the handle as a UUID (`--session-id` "must be a valid UUID") and echoes it back
  verbatim, so there is a published shape to check rather than a guess to accommodate. A reference
  that is not one is refused at `open_session` with `Error::HostConfiguration`, and an `init`
  record that echoes back a handle of some other shape is not followed — the minted id stays in
  force. The same argument-position rule applies to an explicit `--model` value.

  <https://code.claude.com/docs/en/cli-reference.md>
- **A second `start_turn` is refused while one is active.** Admission claims the session's sole
  active-turn slot before a child starts. A concurrent caller receives `Error::Busy` before any
  second Claude invocation is launched; it must explicitly cancel the active turn and wait for
  its terminal state before retrying.
- **`start_turn` and `close` share the core lifecycle gate.** It covers the synchronous child
  reservation and teardown claim, then releases before every await. Close therefore either takes the
  reservation or makes the starting call reap the child it launched, rather than leaving a process
  with no session authority.
- **Steering is not supported.** `--input-format stream-json` accepts a second message, but it runs
  as its own turn with its own `result` — a queued follow-up, not same-turn steering.
- **The turn's own kill pre-empts no background subagent.** A run waits for background subagents and
  workflows *before* it prints `result`, because their output is part of the final answer, capped by
  `CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS` (ten minutes by default since 2.1.182) — which is why that
  variable is on the environment allowlist and why it is an operator's to lower. The kill lands
  after the terminal event, so what it ends is a background *Bash* task the run left running, which
  the vendor would otherwise terminate about five seconds later itself.

  <https://code.claude.com/docs/en/headless.md>

## Cancellation, and what the vendor actually does

`Session::cancel` records a reason and asks the host launcher to interrupt the child first. The
host supplies the OS-specific interrupt and containment policy. If the child does not exit during
the host-configured grace period, the launcher escalates to process-tree termination and reaps it.
The turn pump writes `Cancelled { reason }` followed by `Completed`; an unread transcript cannot
block that control-plane cleanup. A cancel, close, host shutdown, dropped stream and native
completion all join the same per-turn teardown. Exit 143 is read as a clean stop rather than a
failure: putting an error in the transcript for something the user asked for is worse than saying
nothing.

Close waits for a pending launch and for native cleanup before reporting success, each under a
bound: see [Deadlines](#deadlines). If native cleanup fails, it returns the failure as
`Error::CleanupRequired` carrying the host's `ProcessControl`, keeps the
session `Closing`, and preserves the MCP artifact in the host's scratch directory because the child
may still read it. The host reclaims that artifact after independently establishing that no child
remains. If native cleanup succeeds but artifact removal fails or does not finish in time, the
session is `Closed` and close reports the removal error.

**The vendor's own turn is left unfinished.** This is a real asymmetry and it is the vendor's
documented behaviour, not this harness's choice:

> If you stop a `claude -p` run with SIGTERM, for example with `kill` or from a process
> supervisor, Claude Code exits with code 143. Claude Code leaves the turn that was in progress
> unfinished and records no result for it. To end the turn instead, send SIGINT … When you resume
> the session, Claude Code leaves the interrupted turn as it is, and your next prompt drives the
> conversation. To have Claude Code continue the interrupted turn on resume instead, set
> `CLAUDE_CODE_RESUME_INTERRUPTED_TURN=1`.
> — [headless.md](https://code.claude.com/docs/en/headless.md)

An earlier revision of that page said the opposite default ("Claude Code continues the turn that
SIGTERM left unfinished"), and this harness was written against it. The default has since changed,
and the opt-in variable can still be turned on in the vendor's own configuration, which this
library neither reads nor controls. The harness therefore keeps the conservative reading: it cannot
prove that a killed conversation will not resume work the user cancelled.

After forced termination the harness marks the session nonresumable and refuses another turn with
the recorded cancellation reason. It never silently mints a replacement native conversation for a
strict session, and it never resumes the killed prompt. SIGINT is what the vendor documents as
ending a turn cleanly. A launcher reports that graceful interruption separately from forced
termination, which preserves the existing native continuation.

**`Resumable` after an interrupt is an inference.** It rests on one vendor sentence, the one
quoted above: "To end the turn instead, send SIGINT"
([headless.md](https://code.claude.com/docs/en/headless.md)). The vendor documents neither a
`result` record for an interrupted turn nor what the stored conversation holds afterwards. The
harness reads the verdict off what it observed: the child was still running when the interrupt was
asked for, it left after the interrupt and within the grace, and no `result` followed. It
does not take the host's control at its word: a control may answer `Delivered` for a process that
was not there to receive the signal, so a child the harness finds already exited before the
interrupt is `UnfinishedTurn`, whatever the control answered. That check is a single look at the
control's `wait` before the interrupt; an exit in the instant between the look and the signal
cannot be told from an interrupt that ended the turn. The SIGINT path has not been verified on a
live turn, because that needs a signed-in account and this library never logs in.

### Resumability after a stop

`Session::cancel` returns `Ok(())` for a clean interrupt and for a kill alike, and the
`Cancelled` marker carries only the host's reason. How the conversation stands is on the snapshot
instead: `SessionSnapshot::resumability`, a non-exhaustive `Resumability`. A `SessionSubscription`
wakes for every change.

| Value            | Meaning for Claude                                                                                                                                                      | Strict resume      |
| ---------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------ |
| `Unknown`        | No turn has finished yet, a turn is running, a stop is pending, or a strict resume no turn has confirmed. No evidence either way.                                       | no                 |
| `Resumable`      | The transcript was accepted, `system/init` proved the conversation exists, and its latest turn finished with the vendor's `result` or a graceful interrupt.             | yes                |
| `UnfinishedTurn` | A transcript event was refused, or a turn ended with no `result` and no clean interrupt: the child was force-terminated, died, went silent, or a stop did not complete. | no; open a new one |
| `Unverified`     | A strict resume was not confirmed: another handle, or the CLI ended before `system/init`.                                                                               | no; open a new one |

**The rule for a host is exactly: strict-resume only on `Resumable`.** Every other value, `Unknown`
included, means "do not rely on this conversation without another reason".

`Resumable` describes a conversation at rest whose transcript was accepted. It is published when
the vendor finishes a turn (its `result` record, success or failure) or takes a graceful interrupt,
and it is withdrawn the moment
the next turn is admitted. A host that stores what it reads and then crashes mid-turn has therefore
stored `Unknown`, not `Resumable`, and nothing more is needed from its recovery record to be safe.
Likewise a freshly opened session that resumes a conversation whose last turn finished reads
`Unknown` until its first turn finishes: the harness has verified nothing yet.

An accepted native `result` keeps the conversation `Resumable` even if its child cannot be reaped.
The process is owed cleanup, reported by the stop's `CleanupRequired`. A tainted value keeps its
first cause. A kill, an unconfirmed resume or a refused transcript event also refuses later turns
with `Error::Cancelled`, so its verdict lasts for the session. A child that died or a silent stream
publishes `UnfinishedTurn` and leaves the session usable. A later turn the vendor finishes on that
session publishes `Resumable` again, since the conversation's latest turn is then finished.

How each ending reads. "Terminal" is the snapshot read on the turn's terminal event; "stop
returned" is after `cancel` (or `close`) returns; "closed" is after `close`. The terminal of a
cancelled turn is written at once, before the stop finishes (see [Deadlines](#deadlines)), so
while a stop is pending the value is `Unknown`, never a `Resumable` the stop may withdraw.

| Ending                                                                | Terminal                      | Stop returned    | Closed           |
| --------------------------------------------------------------------- | ----------------------------- | ---------------- | ---------------- |
| Session opened, or a strict resume before its first turn finishes     | n/a                           | n/a              | `Unknown`        |
| Turn finished with `result` (success or failure)                      | `Resumable`                   | n/a              | `Resumable`      |
| Finished turn whose child could not be reaped                         | `Resumable`                   | `Resumable`      | `Resumable`      |
| Later turn finished after an unfinished one                           | `Resumable`                   | n/a              | `Resumable`      |
| Child died mid-turn after `system/init` (exit 143, 1, 0)              | `UnfinishedTurn`              | n/a              | `UnfinishedTurn` |
| Idle timeout or unreadable stream after `system/init`                 | `UnfinishedTurn`              | n/a              | `UnfinishedTurn` |
| Transcript event refused, including after a graceful interrupt        | `UnfinishedTurn`              | `UnfinishedTurn` | `UnfinishedTurn` |
| Child died before any `system/init` (control with graceful interrupt) | `Unknown`                     | n/a              | `Unknown`        |
| `cancel` after the child had already exited (control said delivered)  | `Unknown` or `UnfinishedTurn` | `UnfinishedTurn` | `UnfinishedTurn` |
| `cancel` that interrupted gracefully                                  | `Unknown` or `Resumable`      | `Resumable`      | `Resumable`      |
| `cancel` that had to kill                                             | `Unknown` or `UnfinishedTurn` | `UnfinishedTurn` | `UnfinishedTurn` |
| `close`, host `CancelToken`, dropped stream, dropped session          | as `cancel`                   | as `cancel`      | as `cancel`      |
| Stop that failed (`CleanupRequired`) on an unfinished turn            | `Unknown` or `UnfinishedTurn` | `UnfinishedTurn` | `UnfinishedTurn` |
| Launch that failed over a child it could not end                      | n/a                           | `UnfinishedTurn` | `UnfinishedTurn` |
| Strict resume the vendor did not confirm                              | `Unverified`                  | n/a              | `Unverified`     |

While a turn runs the value is `Unknown` (a session that was `Resumable` after its previous turn
reads `Unknown` from the admission of the next one). A host stores the value beside the vendor handle
whenever it changes. `Resumability::allows_strict_resume` is the test.

```rust,ignore
session.cancel(CancelReason::Requested).await?;
let stored = session.snapshot().resumability;
database.save(session.ids().native_session_id, stored); // serde: "unfinished-turn", ...
```

**Codex and ACP sessions report `Unknown` always.** For a host, `Unknown` there is "this library
has no verdict", not "unsafe": Codex resumes a thread by id however a turn ended, and an ACP agent
decides per profile whether it can load a session. Attempt the resume with the agent's own
operation and handle its refusal; see [the Codex guide](harness-codex.md#sessions-turns-and-steering)
and [the ACP guide](harness-acp.md#sessions).

### A strict resume the CLI refuses

A strict resume is lazy, so a conversation the vendor no longer has surfaces only on the first
turn. What `claude` 2.1.296 does for `claude -p --resume <unknown uuid> --input-format stream-json
--output-format stream-json --verbose`, run with an empty `CLAUDE_CONFIG_DIR` so nothing is signed
in and no model is reached:

- it fails **before authentication**: the same invocation against a conversation that exists
  prints `system/init` and fails later at the API, so the missing-conversation check comes first;
- stderr is `No conversation found with session ID: <uuid>`, the exit code is 1, and stdout is one
  record: `{"type":"result","subtype":"error_during_execution","is_error":true,"num_turns":0,…,
  "errors":["No conversation found with session ID: <uuid>"]}` with zero usage and **no
  `system/init`**.

The vendor documents the message and the exit code
([errors.md](https://code.claude.com/docs/en/errors.md), "No conversation found with the session
ID"), and that `system/init` is the first event and an in-run failure is printed as the `result`
([headless.md](https://code.claude.com/docs/en/headless.md)). It documents **no field** that
says the conversation is missing: `error_during_execution` is the generic subtype, exit 1 is the
generic failure code, and the only specific part is prose. The same page documents other resume
failures (`Failed to resume the conversation`, an unreadable transcript) with the same shape. So the
harness never matches the wording and does not claim "not found".

What it reads is the shape, and the shape proves little. An errored `result` while a strict resume
is unconfirmed means the run ended with a failure before it announced the session. It does **not**
prove the conversation is gone: hooks and plugin events can precede `system/init`, and an in-run
failure such as missing authentication prints as a `result` the same way. The harness does not
rename the failure. The turn ends as before, `claude-stream-broken` with the same protocol message,
so a host matching that code for this case keeps matching. Two facts are added:

- `SessionSnapshot::resumability` becomes `Unverified`, and the next `start_turn` is refused as it
  always was;
- the failure's `vendor_code` is the result's subtype (`error_during_execution`) when it is one the
  harness names, and absent for a result that is not an error or for content before `system/init`.
  The vendor's own `errors` text is not carried.

What a host does:

1. After a failed first strict-resume turn, read `resumability` and the failure's `vendor_code`.
   `Unverified` with a `vendor_code` means the CLI ended the run before announcing the session. It
   is not a verdict on the stored conversation: do not delete it on this signal alone, and do not
   record it as unresumable without knowing why. Show the failure to a person.
2. Opening a new session and resending is a product decision, not one the library authorises.
3. **Replay safety is not proven.** The prompt was already written to the child's stdin before the
   CLI answered, and the terminal carries no `Dispatch`. The CLI's zero usage and `num_turns: 0`
   are the vendor's own report. The host's `RecoveryRecord` for the turn still decides replay.

No fixture records this one: the recorder in [Transcript capture](#transcript-capture) drives a
schema turn, and a strict resume of an unknown conversation fails before one starts. The tests
replay the observed line through the fake CLI.

Closing stdin is also what the vendor documents as cancelling a pending prompt, and this harness
closes it immediately after the prompt — so a run that would otherwise wait for an answer nobody
can give does not wait.

**A turn that fails does not wait on the process to agree.** When the stream ends without a
`result`, the exit status is worth having: 143 is the one code the vendor documents, and naming it
beats reporting an unexplained failure. But two of the three ways to reach that point — a link that
broke mid-run, and the idle timeout — leave a child that is alive and has no reason to exit, so the
wait is bounded by the host's own `Limits::kill_grace` and the turn ends either way. The child is
killed after, not before: killing first would make every broken link exit 143 and read as an
outside interruption.

**A child that exits ends its turn even if its stdout stays open.** A pipe closes when its last
writer does. A helper that inherited the descriptor, such as a background Bash task the run left
behind, holds the read open after the Claude process is gone. The pump watches
`ProcessControl::wait` beside the read. When the exit arrives it keeps reading for one
`Limits::kill_grace`, counted from the exit, because what the child wrote before it left is still
in the pipe and can be the `result`. Then the turn ends as it does at end of stream, with the exit
status in its error, and the stop that follows ends the helper. A line the read already has is always taken. When the grace runs out the pump yields to the
runtime once and asks the read one more time, because a pipe's read is ready only after the
runtime's I/O driver has reported the bytes. That is what a `kill_grace` of zero comes to: no wait,
and one more pass. It covers bytes the driver reports in that pass, which Tokio's driver does for
bytes already in the kernel but does not promise, so a host that must not lose the tail of a run
leaves the grace above zero. A host control that fails to report an exit leaves the read to the
idle timer.

**The process the control waits on has to be the one that writes.** Since the exit starts the
grace, a launcher whose leader exits while the real CLI keeps running would cut every turn one
`kill_grace` after that exit. No launch path of the core `TokioLauncher` has such a leader:

- On Unix it runs the program directly. The native install is the `claude` binary. The npm
  install is a script with a `node` shebang, which the kernel runs in the same process. A shell
  wrapper that calls `claude` as a foreground command, with or without `exec`, stays until it
  returns.
- On Windows it runs `claude.exe` when the native install put one on `PATH`. When there is none,
  as with the npm install's `claude.ps1`, it runs `powershell.exe -File` on that script, and
  PowerShell stays until the `node` it started exits. A host that pins a `.cmd` shim gets
  `cmd.exe`, which waits the same way.

Those are read from the launcher and from the shape of the shims, and no test starts a real CLI. A
host launcher, or a wrapper that starts the CLI in the background and returns, has to make
`ProcessControl::wait` answer for the process that owns stdout.

### Deadlines

The [headless documentation](https://code.claude.com/docs/en/headless.md) names SIGINT, SIGTERM and
exit code 143, and gives no deadline for any of them. Every stage is bounded by the host's
`Limits`:

| Stage                                     | Bound                                   | On expiry                                                                                                 |
| ----------------------------------------- | --------------------------------------- | --------------------------------------------------------------------------------------------------------- |
| Prompt write and stdin close              | `request_timeout`, for the two together | The turn fails as `claude-stream-broken`; the exit wait and a stop follow                                 |
| Silent stream                             | `idle_timeout`, floored at ten minutes  | The same                                                                                                  |
| Reading on after the child exited         | `kill_grace`, from the exit             | The read ends as if the stream had                                                                        |
| Exit wait before a failure's terminal     | `kill_grace`                            | The terminal is written with no exit status                                                               |
| Stop: the interrupt call                  | `kill_grace`                            | Taken as not delivered; the kill is next                                                                  |
| Stop: exit after a delivered interrupt    | `kill_grace`                            | The kill is next                                                                                          |
| Stop: the kill                            | `shutdown_timeout`                      | `Error::CleanupRequired`, cause `Error::Timeout` naming `process-tree termination`; no reap is waited for |
| Stop: the reap                            | `shutdown_timeout`                      | `Error::CleanupRequired`, cause `Error::Timeout` naming `process reaping`                                 |
| Close: a launch still inside the launcher | `shutdown_timeout`, from the close      | `Error::Timeout` naming `a pending Claude launch`; the session is `Closing`                               |
| Close: MCP artifact removal               | `shutdown_timeout`, after the stop      | `Error::Timeout` naming `MCP configuration removal`; the session is `Closed`                              |

The four stop stages are core's `stop_process_with_limits`, which every Claude stop goes through.
A launcher that reports no graceful interrupt skips both `kill_grace` stages. The interrupt and
the kill are the host's `ProcessControl`, so a stage can also end early with that control's own
error.

The stages add up. With `st` for `shutdown_timeout` and `kg` for `kill_grace`, the worst cases are
below. The first value column holds for any launcher on any platform. The other two are what the
core `TokioLauncher` comes to when it was built `with_limits` from the same `Limits`, and they are
smaller for two reasons. Its interrupt call returns at once. Its kill answers only when the whole
tree is gone, so the reap that follows has nothing left to wait for. On Unix that leaves `kg` for
the SIGINT, then a kill that sends SIGTERM, waits `kg`, sends SIGKILL and waits `kg` again. That
last wait is a ceiling: SIGKILL cannot be declined, so the tree is gone at once and a child that
ignores both signals takes about 2 `kg`, 4 s at the defaults. On
Windows it reports no graceful interrupt, and its kill gives the Job 2 `kg` to empty. Either kill
is cut at `st` if that is the smaller.

| Path                                         | Worst case                 | At the defaults | `TokioLauncher`, Unix | `TokioLauncher`, Windows | `Deadlines` method           |
| -------------------------------------------- | -------------------------- | --------------- | --------------------- | ------------------------ | ---------------------------- |
| Stop `S`                                     | `kg` + `kg` + `st` + `st`  | 14 s            | 6 s                   | 4 s                      | `process_stop`, `teardown`   |
| `cancel`, to the turn's terminal             | none                       | at once         | at once               | at once                  | `cancel_to_terminal`         |
| `cancel`, to its return                      | `S`                        | 14 s            | 6 s                   | 4 s                      | `cancel_to_return`           |
| `cancel` while the launch is pending         | none                       | at once         | at once               | at once                  |                              |
| `close`, no turn                             | `st`                       | 5 s             | 5 s                   | 5 s                      | `close_no_turn`              |
| `close` with a turn active                   | `S` + `st`                 | 19 s            | 11 s                  | 9 s                      | `close_with_turn`            |
| `close` while the launch is pending          | `st`, or `st` + `S` + `st` | 5 s, or 24 s    | 5 s, or 16 s          | 5 s, or 14 s             | `close_pending_launch`       |
| Any `close`, the largest of the three above  | `st` + `S` + `st`          | 24 s            | 16 s                  | 14 s                     | `close_worst_case`, `close`  |
| A later `close` over a late child's stop     | `S`                        | 14 s            | 6 s                   | 4 s                      | `close_after_pending_launch` |
| Child exit or end of stream, to the terminal | `kg`                       | 2 s             | 2 s                   | 2 s                      | `exit_to_terminal`           |
| Child exit or end of stream, to reaped       | `kg` + `S`                 | 16 s            | 8 s                   | 6 s                      | `exit_to_reaped`             |
| Silent stream, to the terminal               | idle floor + `kg`          | 602 s           | 602 s                 | 602 s                    | `silent_stream_to_terminal`  |
| Host shutdown token, to the terminal         | `S`                        | 14 s            | 6 s                   | 4 s                      | `host_shutdown_to_terminal`  |
| Session dropped mid-turn, to reaped          | `S`                        | 14 s            | 6 s                   | 4 s                      | `dropped_session_to_reaped`  |

The method names are on `mango_agent_claude::deadlines::Deadlines`, built with
`Deadlines::from_limits(&limits)`. They give the first value column, the one that holds for any
launcher, as `Duration`s from the same `Limits`; the `TokioLauncher` columns are that launcher's
own and are not in the API. Every method counts from a stated moment, and the table's rows carry it
in their names: the call to `cancel` or `close`, the child's exit or the end of its stream, the
last record read from a silent child, the host's token being cancelled, the last session handle
being dropped. A host that puts a timeout around `close` uses `Deadlines::close_worst_case()`,
counted from the call to `close`; it is the largest of the three close rows. The silent-stream
figure reads the idle floor through the same function the pump does,
`pinned::stream_idle_timeout`, and the close waits and the exit grace go through
`deadlines::launch_wait`, `removal_bound` and `exit_grace`, so the figure and the wait cannot drift
apart. The stop is the core's `stop_process_with_limits`, which this crate cannot edit, so
`process_stop` repeats its formula and a test runs the core against a control that spends every
stage to keep the two equal.

Tests on a paused clock against a fake launcher drive these rows to their worst case, with a
child that answers one millisecond inside each bound, and assert the elapsed time falls between the
method's value less those milliseconds and the value itself: the stop `S`, both against the core
directly and through `cancel`, which also returns its terminal at once; `close` with a turn active,
which is the stop followed by a removal that stalls for `st`, 19 s at the defaults; `close` with
no turn; `close` while the launch is pending, to the end of the stop it runs for a child that
arrives one millisecond before the wait ends; a later `close` over that child's stop, which fails
after spending every stage; the host shutdown token; a dropped session; the `kg`
after an exit; the end of a stream to reaped; and the silent stream, at the defaults and at an
`idle_timeout` above the floor. They run on CI's Linux, macOS and Windows lanes. Three things are
not driven to the figure in the table:

- The last `st` of `close` while the launch is pending. The start that owns the launch holds its
  own lease on the artifact until its stop returns, so a close that learns of the reap first finds
  the artifact still held and removes nothing. In the tests the close returns after the wait and
  the stop alone, `st` + `S`, and 24 s stays as the ceiling.
- A child that exited, to reaped. The fake child answers the stop's waits at once, so the stop
  spends fewer stages. The end of a stream under a live child spends all of them and drives the
  same row.
- `cancel` while the launch is pending, which returns at once and has no bound to measure.

The two `TokioLauncher` columns are pinned by
real-process tests on the real clock, at a `kill_grace` of 500 ms on Unix and 1 s or 4 s on
Windows, in `crates/mango-external-agents/src/launcher/tokio_launcher/tests/stop_bound.rs`. Where a
stage must have been waited out the test asserts a lower bound for it, which a loaded runner cannot
break. The upper bounds carry slack and only catch a gross regression: the launcher's own error,
returned when its last wait expires, enforces the ceiling. On Unix, a child and a helper in its
group that ignore SIGINT and SIGTERM take at least 2 `kg`, end by SIGKILL and leave no process
group; a child that ignores only SIGINT takes at least 1 `kg` and ends by SIGTERM; a child that
exits on SIGINT reports `Interrupted` inside one `kg`. On Linux those measured 1.02 s, 523 ms and
1.1 ms. On Windows, a stop spends no `kg` stage, and a Job holding a leader and a helper is gone,
both processes with it, within 2 `kg`; that test runs on CI's Windows lane only.

What each path does, and what a host sees when a bound runs out:

- **`cancel`.** The pump writes `Cancelled { reason }` and the terminal as soon as the stop is
  recorded, without waiting for the process. `cancel` itself returns when the stop does. While the
  launch is still pending there is no child, so `cancel` returns `Ok` at once, and so does a second
  `cancel`, or a `cancel` after a `close` that gave up on the launch: none of them waits for the
  launcher. The `start_turn` that owns the launch stops the child when the launcher returns it and
  answers `Error::Cancelled`.
- **`close` with a turn active.** The stop, then the artifact removal. A stop that fails returns
  `Error::CleanupRequired` and leaves the session `Closing` and busy, and the artifact on disk. A removal that fails or runs out of
  time leaves the session `Closed`. A blocking removal cannot be cancelled, so it carries on
  on the runtime's blocking pool and the artifact goes when the host's mount answers. The wait
  has moved, not gone: dropping a Tokio `Runtime` waits for every blocking task it started, so a
  removal that never answers now holds up the host's shutdown where it used to hold up `close`. A
  host that sees this error ends its runtime with `Runtime::shutdown_timeout` or
  `Runtime::shutdown_background`.
- **`close` while the launch is pending.** The close waits one `shutdown_timeout` for the launcher.
  If the child arrives in that time and the `start_turn` that owns the launch has begun its stop,
  the close waits for that stop and then for the artifact removal, `close_pending_launch`, 24 s at
  the defaults. The start usually still holds its lease on the artifact when the stop returns, so
  the close has nothing to remove and the figure is a ceiling. If the child does not arrive, or
  arrives and its start is not run, the close fails after one `shutdown_timeout` and the session
  stays `Closing`. A later `close` looks at what became of the launch. If the late child's stop
  failed it returns that `Error::CleanupRequired`, waiting for the stop if it is still running,
  `close_after_pending_launch`, at most one stop. If the stop succeeded, or the launch failed and
  no child ever existed, nothing is left to stop: the session becomes `Closed` and that close, and
  every later one, returns `Ok`. If the launch is still in the launcher it repeats the timeout. The
  stop runs on a task of its own, but it is begun by the `start_turn` future when that
  is polled after the launcher returned, or by its drop. A `start_turn` future that is kept alive
  and never polled again begins no stop and leaves the child running, so the close takes the
  `shutdown_timeout` branch and the child stays until the future is polled or dropped. The close
  never waits longer than `close_pending_launch` for that reason. The start that owns the launch
  removes the artifact after a reap and leaves it on disk after a stop that failed, whether the
  `start_turn` caller is still waiting or dropped its call.
- **Child exit or end of stream.** The terminal is an `Error` event with code `claude-no-result`,
  `claude-terminated` for exit 143, or `claude-stream-broken` when the link itself failed. The
  stop runs after it. Nobody is waiting on that stop, so
  if it fails the next `start_turn` gets `Error::Busy`, and a later `cancel` or `close` returns the
  stop's failure as `Error::CleanupRequired`.
- **Host shutdown token.** The pump stops the child first and writes `Cancelled { Shutdown }` once
  the stop returns. A stop that failed is left for the next `cancel` or `close`, as
  `Error::CleanupRequired`.
- **Session dropped mid-turn.** `Drop` cannot wait, so the stop runs detached on the runtime that
  opened the session and its result, `Error::CleanupRequired` if the stop failed, goes nowhere a
  host can ask: the session is gone. If that runtime has shut down, no stop is sent.
  The session still releases the host's `ProcessControl`, and the child's fate is that control's
  own `Drop`. The core `TokioLauncher`'s control sends SIGKILL to the process group there on Unix,
  also when the runtime's shutdown is what drops it or interrupts a stop inside its grace.
  On Windows the launcher's reaper task owns the Job, and the Job closes, ending its members, when
  that task goes with its runtime. A host control with no such `Drop` leaves the child running.

A stop that did not prove the child gone returns `Error::CleanupRequired`, as the Codex and ACP
harnesses do for a `close`, so a host reconciles a leftover child with one rule whatever the
harness. That is a stage that ran out of time (`Error::Timeout` naming `process-tree termination`
or `process reaping`), an error from the host's `ProcessControl`, and a control that panicked (an
`Error::Link` whose peer is `the host's process control`). The error carries the host's own
`ProcessControl`, the one its launcher returned for that child, through `Error::cleanup_control()`,
and the failure of the stage as its cause, through `Error::cause()`. If the host's control answers
with a `CleanupRequired` of its own, Codex wraps it the same way, and ACP flattens it to text: the error still carries
the launcher's control, the host's answer is its `source`, and `cause()` reads through it to the
innermost error. The control that answer named is reachable only by walking
`std::error::Error::source`. On 0.6 that answer reached the caller unchanged, and
`cleanup_control()` returned the control it named. The error holds for `cancel`, `close`, the
`start_turn` that owns a late child, and every later call that reads the outcome of a stop nobody
waited on. A `start_turn` reports it under the `Accepted` dispatch annotation, so branch on
`cleanup_control()` and `cause()`, which read through that layer, rather than on the variant.

No stop failure comes back as a bare `Error::Timeout`. Two close failures have no control to
carry, and neither is a failed stop. A `close` that gave up on a launch still inside the launcher
(`a pending Claude launch`) has no child yet. The `start_turn` that owns that launch gets the
`CleanupRequired` if its stop then fails, and so does a later `close`, as described above. An
artifact removal that fails or runs out of time (`MCP configuration removal`) comes after a stop
that succeeded, on a session that is already `Closed`.

The first outcome of a teardown is kept, as it is in the Codex and ACP harnesses. Every later
`cancel` and `close` gets a copy of it, with the same control, and nothing retries: the library asks
a child to stop once, and a host that holds the control is the one that can ask again or reap the
tree itself. The turn's slot stays taken, so `start_turn` answers `Error::Busy` (`Error::Closed`
once a `close` has run), and the session stays `Closing` after a `close`. Ending the child through
the control does not reopen the session, because the library gets no signal that the host reaped
it, as in the other two harnesses: a host in that state reconciles the child through the control
the error carried and opens a new session.

Two differences from Codex and ACP follow from how a Claude session is built, which runs one child
per turn where they run one per session. After a failed shutdown, Codex releases the turn before
it stops the child, so a second `cancel` returns `Ok` there; here the turn's slot is still taken,
so a second `cancel` returns the kept failure. And a Codex session that began a shutdown refuses
`start_turn` with `Error::Closed`, where a Claude session answers `Error::Busy` until a `close`
has run. The cause stays typed, as it does in Codex, where ACP carries it as text. An ACP `cancel`
only queues `session/cancel`, so it has no stop to fail.

A stop runs on the runtime that opened the session. A `cancel` or `close` made from another
runtime, after that one shut down, cannot get the stop run: with a child installed it returns
`Error::CleanupRequired` with the host's control and an `Error::Link` naming the runtime as its
cause, and the child is still there for the host to reconcile. A `close` over a session with no
active turn has no child to stop: it returns that `Error::Link` alone and the session is `Closed`. One
over a launch that is still pending returns the same error and the session stays `Closing`, since
a child may yet arrive. A worker lost after the stop
already proved the child gone, inside the artifact removal for one, owes no cleanup: the waiter
gets the bare `Error::Link`, with no control, and a `close` leaves the session `Closed`.

A host that moved from 0.6 matched `Error::Timeout` on these calls. Read `cleanup_control()` first
and finish the stop through the control it returns, and read `cause()` for the stage that failed:
`Error::Timeout` is what `cause()` returns for a stage that ran out.

A launch future the library never saw complete, because the runtime it ran on went away, is the
launcher's own to clean up, as for a host that drops `ProcessLauncher::launch`: the session reads
it as a launch that produced no child, and a later `close` can reach `Closed`.

A launch that fails over a child its launcher could not end (a `CleanupRequired` out of the spawn)
is kept the same way: the `start_turn` returns it, the reservation stays taken, and every later
`cancel` and `close` repeats it, with the MCP artifact left on disk.

Not bounded by anything here:

- **The launcher's own `spawn`.** `start_turn` waits for it as long as the host's launcher takes.
  Only a close's wait for that launch has a bound.
- **A turn that keeps talking.** The idle timer measures silence. A run that prints a record at
  least every ten minutes can run as long as the vendor lets it.
- **The artifact removal on a path other than close.** A `start_turn` that a close raced can hold
  the last reference to the MCP artifact, and waits for its removal on the blocking pool before it
  returns.

`cancel_settle_timeout` and `approval_timeout` are not read by this harness. It has no protocol
stop to settle and no approval to wait for. `request_timeout` bounds only the prompt write.

## Permissions

Claude is the vendor where the product's two axes are **not** independent: one
`--permission-mode` flag mixes "what may run" with "who answers". Unrepresentable pairs come back
unsupported with a reason rather than being rounded to the nearest mode.

| Level       | Routing     | Mode                | Notes                                                |
| ----------- | ----------- | ------------------- | ---------------------------------------------------- |
| read-only   | user        | `plan`              | vendor id reported as `plan`                         |
| default     | user        | `manual`            | vendor id reported as `default`, the config spelling |
| full-access | user        | `bypassPermissions` |                                                      |
| default     | auto-review | `auto`              | only when the account qualifies — see below          |
| read-only   | auto-review | —                   | `plan` changes nothing, so nothing reviews           |
| full-access | auto-review | —                   | nothing left to review                               |

`dontAsk` is never selected. It points the opposite way from `auto` — pre-approved tools only, for
locked-down CI — and substituting it would silently narrow what a user asked to widen.

The static declaration includes `auto` as a possible mode. The probed matrix narrows it per
account: it needs a qualifying plan tier, and an
administrator can remove it with `disableAutoMode` in the platform's managed-settings document,
which makes the CLI reject `--permission-mode auto` *at startup* — indistinguishable from any other
startup failure. So discovery reads that document (policy, not a secret; only the literal
`"disable"` counts) and asks `auth status` which kind of account is in play. An account the probe
could not establish fails closed: an unsupported cell with a reason is recoverable by the person
reading it, a turn that dies at startup is not.

A mode this build's own `--permission-mode` does not list narrows that cell to
`RequiresNewerVersion` rather than refusing the harness.

## Approvals: none, and why

`Capabilities::interactive_approvals` is **false**. No `ApprovalRequested` is ever emitted, and
`Session::respond` returns `Error::NotSupported { capability: Capability::InteractiveApprovals }`.
`Session::answer` and `Session::configure` refuse the same way, under `Capability::Questions` and
`Capability::SessionConfiguration`: Claude Code's headless surface asks no typed questions, and its
model and permission-mode flags are argv on a fresh child rather than settings an open session can
be re-pointed at. `Discovery::configuration_catalog` is empty for the same reason — the CLI
publishes no settings surface to enumerate, which is a different statement from a catalog whose rows
are all unsupported.
A tool the permission mode refuses arrives as `system/permission_denied` followed by a
`tool_result` marked in error, and is rendered as one failed activity carrying the vendor's own
reason — the run continues and exits zero, so a refused tool is not a failed turn.

This is a measured verdict, and the measurement is worth recording because it is not obvious:

- `--sdk-url` is hard-gated. Against 2.1.270: `--sdk-url rejected: host "localhost" is not an
  approved Anthropic endpoint. This flag is reserved for Remote Control worker processes connecting
  to Anthropic's backend.` It is in no `--help` and on no docs page.
- `--permission-prompt-tool` is documented as taking **an MCP tool**
  ([cli-reference.md](https://code.claude.com/docs/en/cli-reference.md)). Serving one would make
  this library part of the authorisation path for an agent it does not own, needing request ids,
  replay protection, expiry and a threat model of its own.
- There **is** a third route, and this harness deliberately does not take it. Anthropic's own
  `@anthropic-ai/claude-agent-sdk` passes the literal sentinel `--permission-prompt-tool stdio`
  whenever a caller supplies a `canUseTool` callback, which switches `can_use_tool` onto
  `control_request` / `control_response` frames on the same NDJSON channel. That value appears in
  no `--help` output and on no documentation page — only in the SDK's shipped source — and it has a
  multi-version history of the CLI silently not emitting the request
  ([claude-code#34046](https://github.com/anthropics/claude-code/issues/34046), reported across
  2.1.6–2.1.123 and closed as stale rather than as fixed). This repository drives documented
  surfaces only, so the route is recorded here rather than taken. It becomes the obvious upgrade
  the day the vendor documents it.

## What discovery reports

Three probes, all documented, read-only and non-secret: `claude --version`, `claude --help` and
`claude auth status` ("Show authentication status as JSON. Use `--text` for human-readable output.
Exits with code 0 if logged in, 1 if not").

An accepted `DiscoveryReceipt` reuses its version and authentication answers when opening a
session, but re-runs `--help`. The receipt records normalized discovery facts, not the exact help
grammar needed to decide current safe argv such as permission modes, effort levels and MCP support;
inventing that grammar from a capability summary would risk passing an undeclared flag.
A receipt that says the CLI was not installed is not reused: it records an earlier probe, the CLI
may have been installed since, and only a launcher can say a program is missing. The open runs
`--version` as it does with no receipt. If the CLI is there now, the open proceeds. If it is still
missing, the open returns the launcher's own `Error::ProgramNotFound`, with the program name and
annotations the launcher gave (a custom executable path stays that path, never `claude`). Any other
launch failure reaches the host as the launcher's own error, with the OS error the launcher named,
rather than as a summary of it.

What the receipt is worth, measured rather than claimed:

| Sequence                                       | Vendor boots            |
| ---------------------------------------------- | ----------------------- |
| `discover`                                     | 3                       |
| `open_session` with an accepted receipt        | 1                       |
| `open_session` with no receipt                 | 3                       |
| `open_session` with a stale or changed receipt | 0, plus a typed refusal |

So a host that discovers and then opens without vouching for the result pays **six** boots before
its first token, and one that passes a receipt pays four. `open_session` deliberately does not
cache: the harness cannot know the executable, the environment or the account did not move between
the two calls, and guessing is exactly what the receipt replaces. The numbers are asserted as exact
counts in `tests/it/harness_over_a_fake_cli.rs`, so probe creep fails a test rather than quietly
slowing a first token.

`auth status` returns more personal data than any other vendor's status call — `email`, `orgId`,
`orgName`, `projectsDirectory`, `subscriptionType`. **None of it leaves the parser.** Two facts do:
whether somebody is signed in, and whether the account is a subscription, an API key or a cloud
provider's credentials — the second because `auto` depends on it. `subscriptionType` is dropped
because `AuthMode` says *how* an account authenticates, and a plan tier is a different question
with no home in the core's vocabulary.

An unreadable answer is `Unknown`, never signed-out: Claude may keep credentials in the system
keychain, so only an explicit `loggedIn: false` is a signed-out verdict. A turn against one fails
with `Error::AuthRequired { login_hint: "claude auth login" }` — text for a person to run, which
this library never runs.

## Capabilities

| Capability                       | This harness | Why                                                                                                                                      |
| -------------------------------- | ------------ | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `structured_streaming`           | yes          |                                                                                                                                          |
| `reasoning_stream`               | yes          | `thinking` blocks and their deltas                                                                                                       |
| `resume`                         | yes          | `--resume`                                                                                                                               |
| `cancellation`                   | yes          | with the caveat above                                                                                                                    |
| `usage_reporting`                | yes          | the `result` record's own counts                                                                                                         |
| `model_catalog`                  | per build    | the aliases `--model`'s description advertises                                                                                           |
| `mcp_passthrough`                | per build    | `--mcp-config`                                                                                                                           |
| `interactive_approvals`          | no           | see above                                                                                                                                |
| `steering`                       | no           | a second message is its own turn                                                                                                         |
| `session_listing`                | no           | the vendor's transcripts live under a path documented as subject to change; parsing it would be reading another company's private format |
| `images`                         | no           | a turn carrying attachments is refused rather than silently stripped                                                                     |
| `native_review`, `account_usage` | no           | no surface observed                                                                                                                      |

**Models.** There is no `models list` command and no handshake, so the aliases in `--model`'s own
description are the whole catalog. Nothing is marked default, deliberately: the help declares no
default, and naming one would put `--model` on every argv and override whatever default the account
is on. A build that advertises no aliases reports no catalog at all, which is not the same as an
empty one. An explicit model is an opaque vendor value: it is checked only for the documented argv
value shape, never rejected merely because it is absent from a partial alias catalog. An invalid
value is refused before a child starts rather than omitted or allowed to alter the CLI defaults.

**Measured with `--model`.** One throwaway run on 2026-11-14 against `claude` **2.1.325**, signed in,
in a temporary directory that was deleted afterwards; only record shapes were read and nothing from
it is committed. It drove the turn argv above with `--session-id <uuid> --model haiku` and a prompt
that needs no tool:

- The argv was accepted: exit 0, empty stderr, a `system/init` first and a `result` with
  `subtype: "success"` and `is_error: false`. `--model` after `--session-id` is fine, so the
  harness's argv position works.
- `haiku` is accepted although `--model`'s help on that build lists only `fable`, `opus` and
  `sonnet`. The alias list is a sample, which is why an explicit model is never checked against the
  catalog.
- `system/init` reports `model: "claude-haiku-5-5"`: the full id the alias resolved to, not the
  alias. The `assistant` record's `message.model` and the key of the `result`'s `modelUsage` carry
  the same id. `init.session_id` echoed the `--session-id` value.

So `Session::snapshot().configuration.accepted.model` stays `haiku` and `observed.model` becomes
`claude-haiku-5-5`; a host that compares the two for equality will see a mismatch on every alias.
For `mea capture --transcripts --model haiku` the `# model:` header line is the alias as passed and
the body carries the resolved id. The fake does not resolve aliases: it replays the `model` its
scripted `system/init` holds, whatever `--model` it was given. The fake-CLI test
`keeps_a_model_alias_accepted_and_the_resolved_id_observed` pins the shape above. The measurement
covers one alias on one build, and the resolved id follows the vendor's alias mapping.

**Effort.** `--effort` is passed only for the exact level this build itself printed, and only when
the host chose one. An explicit level that is unavailable after a downgrade is refused before a
child starts, so the turn never silently falls back to another effort or replaces accepted defaults.

## MCP passthrough

`OpenSession::mcp_servers` is written to a `mcpServers` JSON document and passed as
`--mcp-config <path>` ([mcp.md](https://code.claude.com/docs/en/mcp.md)). A file, never the
inline-string form the flag also accepts: inline would put `env` and `headers` on a command line
anybody can read. The host supplies an absolute scratch root that is visible at the same path to
the launched child. On Unix, every directory on the root's path must be owned by the
effective user or root, and a directory writable by group or other must be sticky, so no account
can replace the unique session leaf — or any name above it — before Claude reads it. The check
covers the ancestors because Claude opens `--mcp-config` by pathname: the child resolves every
name again, so a handle this process holds cannot protect that walk. Both the path as the host
wrote it and its canonical form are checked, because a symlink makes them two different chains: a
shared directory holding a symlink into a private tree is on the walk the child performs even
though canonicalisation resolves it away. A symlink component is judged by its owner, not by its own
`lrwxrwxrwx` mode; the directory that holds it is checked as its own ancestor, so a symlink a
third party owns is refused however sticky that directory is. The host remains responsible for ACLs and child mount mapping.
The harness creates one unique leaf below it with owner-only Unix permissions, or the host root's
inherited Windows ACL, and removes that leaf when the session is closed or dropped. It never
creates, changes or falls back outside the host root. A missing or unusable root refuses opening
before a Claude probe starts — including a root whose finished leaf path could not occupy a
`--mcp-config` value, such as one holding a control character that every Unix filesystem accepts
and the CLI's own parser does not. That check runs before the leaf is created, so a session never
opens over a path whose every turn would fail.

HTTP MCP servers must have an absolute ASCII `http` or `https` URL without user information or a
fragment, and valid HTTP header names and values. The core `http_endpoint` module supplies the
same validation used by ACP and Codex. The harness refuses malformed entries before it
creates a scratch leaf or starts a Claude probe; diagnostics identify the server by index without
printing its URL or headers. Claude documents [HTTP servers](https://code.claude.com/docs/en/mcp#option-1-add-a-remote-http-server)
and the [`--mcp-config` flag](https://code.claude.com/docs/en/cli-reference).

The file's bytes are the same in every build: servers go out in the order the host listed them
and each entry's members in the order `command, args, env` or `type, url, headers`, whether or not
`serde_json/preserve_order` is on somewhere in the host's dependency graph. The CLI reads the file
as JSON, so this is about stable fixtures and captures, not a dialect difference.

A build that does not declare `--mcp-config` returns
`Error::NotSupported { capability: Capability::McpPassthrough }`; a transport kind this harness
does not map is refused as host configuration. Accepting either would run every turn without the
tools somebody configured and report success.

## Structured output: `--json-schema`

`ClaudeHarness::with_json_schema(schema)` is an opt-in. A harness built without it passes no
`--json-schema`, and the default argv is unchanged. With it, every turn of every session that
harness opens carries `--json-schema <compact schema>`. Vendor documents followed, both read on
2026-11-13: [headless.md](https://code.claude.com/docs/en/headless.md) (the flag, and the error
the CLI prints for an invalid schema) and
[agent-sdk/structured-outputs.md](https://code.claude.com/docs/en/agent-sdk/structured-outputs.md)
(the `structured_output` field, the `StructuredOutput` tool call and the failure subtype).

What the harness checks, all before anything is spawned:

- The text parses as JSON and its top level is an object. A bare `-1` is valid JSON and starts
  with `-`, which the CLI's parser would read as another flag.
- The argument is the host's text with the whitespace between tokens removed, so pretty-printing
  never puts a newline on argv. It is not re-serialised: members, escapes, number spellings and a
  repeated key reach the CLI as the host wrote them, and the member order does not depend on
  whether some crate in the host's build turns on `serde_json/preserve_order`. The vendor
  documents no meaning for key order, so this makes the argv reproducible rather than correcting a
  wire difference.
  The length is bounded as a Windows command line writes it, not in bytes: Rust's `Command`
  turns every `"` into `\"` and doubles the backslashes before it, so a quote-dense schema
  grows. When the launcher runs a `.bat` or `.cmd` shim (an npm `claude.cmd`), Rust also writes
  each `%` as `%%cd:~,%`, 8 units for 1. The count takes the larger figure for both, so it is an
  upper bound whichever program the host launches. The cap counts the text as the host wrote it,
  not decoded: an escaped `\u00e9` takes 6 units where the character takes 1. A host whose JSON
  encoder escapes non-ASCII by default (Python's `json.dumps`) should turn that off
  (`ensure_ascii=False`), since a schema heavy in escapes that fit the cap before the harness
  stopped re-serialising it can now be refused.
- The bound is a conservative worst case for a batch-shim launch. A `.cmd` launch runs through
  `cmd.exe /e:ON /v:OFF /d /c "…"`, and `cmd.exe` rejects a line past 8,191 characters, well
  under the 32,767 units CreateProcess takes. The whole turn line is therefore counted against
  8,191: the 28-unit prefix and closing quote, 1,024 units reserved for the launcher path the
  library does not see, and every argument quoted and escaped as above. The schema cap
  (`MAX_JSON_SCHEMA_ARGUMENT_UNITS`, 6,861 units) is what remains once the flags every turn
  passes and the longest conditional ones are subtracted, derived from the flag lists rather
  than chosen, so `with_json_schema` already refuses a schema that can never fit. The model,
  effort and MCP path vary per turn, so `TurnArgv::build` counts the whole line again whenever
  a schema is present and refuses with `Error::HostConfiguration` naming the units and the cap,
  never the schema or a path. A turn without a schema is never refused on length.
- A host that launches the native binary has more room than this, but gets the same refusal,
  because the library cannot tell which launcher the host runs. Avoid large schemas on Windows.
- The build's `--help` declares `--json-schema` (fail closed, like `--mcp-config`). Opening a
  session on a build that does not is refused instead of running without the schema.

Each refusal is `Error::HostConfiguration` naming the shape expected and the size of what was
received, never its content. The harness does not check that the object is a valid JSON Schema:
the CLI does, and exits at startup with `Error: --json-schema is not a valid JSON Schema`.

The schema is inline, because the flag takes a value, not a path. It is visible in a process
listing, unlike the prompt. Keep secrets out of it.

### Trying it from a terminal: `mea turn --json-schema FILE`

`mea turn --json-schema FILE` takes the path of a file that holds the schema, so the schema is not
typed into `mea`'s own command line. Vendor document followed:
[headless: get structured output](https://code.claude.com/docs/en/headless#get-structured-output).

```sh
cargo run -p mea -- turn --harness claude --json-schema answer.schema.json "Reply with the word ok."
```

`mea` reads the file as typed (relative to the directory it runs in, not to `--cwd`) and hands its
text to `ClaudeHarness::with_json_schema`, which owns every check described above; its refusal
prints unchanged. The schema goes on the vendor `claude` command line, whatever file it came from,
so a process listing shows it. Keep secrets out of the file.

`mea` refuses before it probes or spawns anything, naming the value it received and the shape it
expected:

- A file it cannot read, or that is not UTF-8: `(mea turn): expected --json-schema as a readable
  UTF-8 file holding a JSON Schema object | received "<path>" (<cause>)`.
- A file over 1 MiB: `(mea turn): expected --json-schema as a file of at most 1048576 bytes |
  received "<path>" with more than that`.
- An empty file, or one holding only whitespace: `(mea turn): expected --json-schema as a nonempty
  file holding a JSON Schema object | received "<path>" with no text`.
- Any harness but Claude, including a turn with `--harness codex` or `acp:<profile>`:
  `(mea turn): expected --json-schema with --harness claude | received --json-schema "<path>" with
  --harness <harness>`. A turn without `--harness` runs Claude.
- `discover` and `doctor`, which never open a session: `(mea <command>): expected no --json-schema;
  … | received --json-schema "<path>"`.
- `mea capture` with anything but `--harness claude --transcripts --scenario structured-output`:
  `(mea capture): expected --json-schema only with --harness claude --transcripts --scenario … |
  received --json-schema "<path>" with --harness <harness>`. That scenario without the flag is
  refused too.

Plain output prints the answer on its own labelled line, before `completed`. A blank line may
precede it: the label starts a fresh line even when assistant text, which ends without a newline,
came just before.

```text
structured output: {"word":"ok"}
```

The value is untrusted vendor output. The line is compact JSON, and every character a terminal may
act on (C0 and C1 controls, DEL, line and paragraph separators, bidirectional formatting) is
written as a `\uXXXX` escape. It is cut at 4,096 characters, and a cut line says how many of how
many it shows. `--json` prints the event whole through the same path as every other event, with
the answer under `kind.value`. A turn that ends without a valid answer fails the command: the
harness ends it as an `Error` coded `claude-structured-output-missing` (see "No answer" below),
`mea turn` prints that event with the vendor message and exits non-zero. The tests replay inline
frames over a scripted `claude`; no live Claude run backs this section.

### The answer

With a schema, the turn's `result` record carries the validated value. The reducer maps it onto
`EventKind::StructuredOutput`, built with `EventKind::structured_output`, and the host reads it
from the event stream:

```text
TurnStarted … Usage, StructuredOutput { value }, Completed
```

**Measured at Claude Code 2.1.325**, while the pinned contract was still 2.1.322. The pin has
since moved to 2.1.325, but it is a public capture and not a turn. The run used the harness's own
argv plus `--json-schema`, with and without `--permission-mode default --permission-prompts none`, a schema
of `{word: string}` and the prompt "Reply with the word ok." The records came in this order:
`system` (init, status, commands_changed), `stream_event`s, an `assistant` message with a
`tool_use` named `StructuredOutput` whose input was the value, a `user` message with its
`tool_result` ("Structured output provided successfully"), `rate_limit_event`, then the `result`
(`subtype: success`). The `result` carried the value as `structured_output`, an object, and again as
`result`, a string. It also carried `credential_expires_at`, a string. No permission or control
request was raised for the `StructuredOutput` call, so there is nothing for a host to broker. The pin was not
re-run, and the tests replay inline frames reduced from that run, not a fixture. `mea capture
--harness claude --transcripts` can now record this turn; see [Transcript capture](#transcript-capture).

Vendor documents followed: [headless: get structured output](https://code.claude.com/docs/en/headless#get-structured-output), which names
`structured_output` and says a run without valid output has no such field, and [Agent SDK: structured outputs](https://code.claude.com/docs/en/agent-sdk/structured-outputs), which documents
the `StructuredOutput` tool call, a `tool_result` with `is_error: true` on a mismatch followed by a
retry, and the `error_max_structured_output_retries` result subtype. A later run at 2.1.325 with an
unsatisfiable schema observed the `is_error: true` mismatch and a `success` `result` with no
`structured_output` (see "No answer" below). The retried success and the
`error_max_structured_output_retries` subtype come from those documents and were not observed.

What the reducer does with it:

- **The value.** A `result` that is not `is_error` and carries a `structured_output` that is a JSON
  object emits `StructuredOutput` after `Usage` and before `Completed`. The value is passed through
  as the vendor wrote it, bounded to `STRUCTURED_OUTPUT_MAX_BYTES`. One over the bound ends the turn
  as a single `claude-structured-output-too-large` error in place of `Completed`, naming the bound
  and the size received and never the value. The value stays out of the error message.
- **Delivered once.** The `result` string repeats the value and is never emitted as assistant text.
- **No answer.** On a harness built with `with_json_schema`, a `result` that is not `is_error` and
  carries no `structured_output` that is a JSON object ends the turn as an `Error` coded
  `claude-structured-output-missing` in place of `Completed`. The Agent SDK's "Error handling"
  section treats a success subtype without `structured_output` as a failure. Measured at 2.1.325
  with the harness argv and an unsatisfiable schema (`n` with `minimum: 10`, `maximum: 5`): two
  `StructuredOutput` calls came back `is_error: true`, the model answered in prose, and the
  `result` was `subtype: success`, `is_error: false`, `terminal_reason: completed`, with the prose
  in `result` and no `structured_output`. The message names the subtype received (a documented
  one, else a fixed label), what `structured_output` was (`absent`, `null`, `a boolean`, `a number`,
  `a string` or `an array`) and the shape expected, a JSON object. It never carries the `result`
  prose or any value. A harness without a schema is unchanged: the same record completes.
- **The tool call is hidden.** `StructuredOutput` is the mechanism that carries the answer, not a
  step the agent chose, so the exact tool name opens no activity. Its `tool_use`, its `tool_result`,
  a retried call and an `is_error: true` result are all skipped. Another tool, including
  `mcp__x__StructuredOutput`, is an ordinary activity.
- **Retries exhausted.** A `result` with subtype `error_max_structured_output_retries` ends the
  turn as an `Error` with code `claude-error_max_structured_output_retries`, with `is_error` true
  or false and with or without a schema on the harness. Its message is the vendor's own `errors`
  text, or `Claude Code ended the turn with "error_max_structured_output_retries".` when there is
  none. Whether the vendor sets `is_error` for that subtype was not observed, so the reducer does
  not depend on it.
- **A full queue fails the turn.** At the end of a run, the usage is dropped behind a close the
  queue had no room for. The answer is not: it is sent anyway and, with no space, the turn fails as
  `stream-overflow` rather than completing without it.
- **`credential_expires_at` is dropped.** The field is never read, so it reaches no event, error or
  log. See [`vendor-fields.md`](vendor-fields.md).

The value is untrusted input. It is data the vendor's model wrote, checked by the CLI against the
host's schema and by nothing else. Parse it as data, validate it again where a wrong shape would
matter, and never put it in the host's own model context as an instruction; see
[compliance.md](compliance.md).

What else was measured: the pinned contract's `--help` (`fixtures/claude/contract/help.txt`) lists
`--json-schema <schema>` ("JSON Schema for structured output validation (only works with
--print)"), and the argv is pinned by a fake-CLI test.

## The event stream

An event the core refuses during normalisation fails the turn with `claude-event-refused`.
The pump ignores later vendor payload, stops the owned child and settles admission; it does not
turn a dropped activity into a successful transcript. Before publishing the failure it marks the
conversation `UnfinishedTurn` and refuses later turns. That verdict survives a graceful interrupt:
saved native history does not qualify a transcript the host could not accept. Ordinary user
cancellation retains its existing resumability rules. Receiver abandonment and bounded stream
overflow keep their own terminal behavior.

A run may hold at most 1,024 tool calls open at once (`MAX_OPEN_ACTIVITIES`, the same figure as the
default `Limits::turn_channel_capacity`); a real turn runs a handful. The vendor decides how many
calls it issues before their results arrive, so the cap is not left to it. The call past the cap is
not forwarded, and the pump ends the turn as it does a broken stream: the reducer's abort closes
every call the host was told about as cancelled, the turn's terminal is an `Error` coded
`claude-activity-overflow` naming the limit and the count reached, the conversation is marked
`UnfinishedTurn`, and the child is stopped. Claude closes as cancelled where Codex and ACP close as
failed, because its failure path is the abort that always cancels the run's open calls. The cap is a constant, not a `Limits` field.

The reducer holds three properties, exercised by replay and reducer tests:

- **Text is delivered once.** `--include-partial-messages` carries the same output twice — as
  deltas and again as a completed block — so deltas are the source and a completed block
  contributes only the remainder nothing streamed for it. Buffers are matched by delivery channel,
  because Claude restates in text the plan it just reasoned through, and letting the wrong buffer
  claim the other's delivery silently truncates the reply. What a block delivered is kept only up
  to what one stdio line can carry once decoded (three times `Limits::line.max_line_bytes`, since
  repairing invalid UTF-8 can triple a line, and never more than `max_buffered_bytes`): a completed block cannot begin with more than that, so past it the text is
  dropped and the completed block is emitted whole, never refused.
- **Subagents stay the vendor's.** `--forward-subagent-text` tags a subagent's messages with
  `parent_tool_use_id`; those nest under the `Task` activity as accumulating detail, never
  promoted into the transcript, which would tell a user the host made a hand-off it did not make.
  Only the prefix that fits the nested-text carry is appended, so even the first oversized
  forwarded block cannot leave input-sized spare capacity behind bounded text. The
  [paired allocation receipt](measurements/claude-nested-text/README.md) measures this reducer-owned
  allocation separately from caller-owned parsed input.
  A finished public reducer releases its nested transcript buffers after constructing closure
  events, including cancellation and abort; retaining that reducer retains no child text.

- **Unknown records are ignored, not fatal.** `system/status`, `system/thinking_tokens`,
  `system/api_retry` and `rate_limit_event` all appear on one live run, and the vocabulary keeps
  growing. Only a `result` ends the turn.
- **The end of a run closes what it opened.** A `thinking` block is opened by `content_block_start`
  and closed by `content_block_stop`
  ([headless streaming](https://code.claude.com/docs/en/headless)), and every recorded run sends
  the stop. A cancel, a process that dies, or a `result` that lands mid-thought never does, so the
  run's end emits the missing `ReasoningEnded` (and cancels open activities) ahead of the terminal;
  a stop that arrives afterwards produces nothing. Those closes go through `EventSink::emit_close`:
  when the turn's queue has no room for one it is dropped, and a close never replaces the turn's
  terminal: any terminal ends what is still open. The refusal is sticky, so the usage a `result`
  reports is dropped with it. A usage that is sent but does not fit (the closes fit, the usage
  does not) is ordinary payload overflow, and the turn ends as `stream-overflow`, exactly as it
  would for a delta.

**Structured content** is carried, not flattened, where a fixture evidences the shape. Every
activity the reducer starts sets `item_id` from the `tool_use` block's own `id` — Claude's dialect
draws no difference between a call and the transcript item it produced, so the two coincide. A
`Write` call's `file_path`/`content` become a single-file `ActivityContent::Diff`, with `kind` left
absent because `Write` also overwrites a file that already exists and nothing in the stream says
which of the two happened; that mapping and the item id are both pinned by
`fixtures/claude/transcripts/denied-write-turn.jsonl`. An `Edit` call becomes a single-file `Diff` too, and
there `kind` **is** stated — `Modified` — because a stated before is what distinguishes a
modification from a creation without guessing. Its two strings are deliberately **not** carried:
`old_text`/`new_text` are documented as the file's contents on either side of the change, which is
what an ACP diff block sends, and `old_string`/`new_string` are a *region* of a file. Misfiling one
as the other would make the same host code report that a two-thousand line file had been replaced
by one line for Claude while being right about ACP. The neutral contract has no field for a region,
so the region is omitted rather than misfiled. The key names come from a live headless run rather
than from a fixture, which is weaker evidence and is why a reducer test pins them: a rename upstream
fails there rather than as a row that quietly stops appearing. A closing `tool_result`'s own body becomes
`ActivityContent::Output` on the `ActivityResult`, independent of a held `system/permission_denied`
reason, which still wins the one-line `detail`.

`MultiEdit`, `NotebookEdit`, `TodoWrite` and `ExitPlanMode` are **not** mapped: no captured
transcript in this repo exercises them. The historical 2.1.226 transcripts
([read turn](../fixtures/claude/transcripts/read-turn.jsonl) and
[denied write](../fixtures/claude/transcripts/denied-write-turn.jsonl)) enumerate `NotebookEdit`
in `system/init.tools` but omit `TodoWrite` and `ExitPlanMode`. Those observations do not
qualify the 2.1.270 pin. `TodoWrite` is the expensive one — it is where a plan's steps live,
so until it is captured a Claude plan reaches a host as an activity title rather than as
`ActivityContent::Plan`, which is the one place this harness is behind the other two. A `mea
capture` of a turn that drives these tools is what unblocks it; guessing their input keys from a
published tool description would produce a mapping no test in this repository could hold to
account.

**Slash commands** are published by provenance. A build that states `terminal_slash_commands` is
authoritative; one that does not publishes only the names whose origin the same record states — a
skill, a plugin's `plugin:command`, an MCP server's `mcp__*`. Announcing nothing is not announcing
an empty catalog: the last announcement wins wherever it lands, so an empty one would erase a real
catalog an earlier run published.

### Debug output

The raw `stream-json` records are carriers under the `Debug` policy in `docs/compliance.md`: a
`tool_result` body arrives in them, and a `Read` of a `.env` is that body. `StreamRecord` keeps the
whole line's JSON and `InitRecord`, `PermissionDenied`, `ContentBlock`, `StreamEvent`, `Delta` and
`ResultRecord` borrow from it, so each has a hand-written `Debug` that reports the record's `type`
and `subtype` (when they are a discriminator this harness knows by name, otherwise their size), how many members it has and
how many bytes they take, never a value. A debug-logged tool result reads
`ContentBlock { kind: Some("tool_result"), is_error: false, members: 3, size: <96 bytes redacted> }`.

`TurnReducer` follows the same rule. It holds the streamed text of each open block, the text a
subagent forwarded, each permission denial's message and the call ids that key them, so it reports
how many of each it holds and how many bytes, never the text or an id.

## Testing against a fake `claude`: the `testing` feature

The `testing` feature (off by default; it adds nothing to a normal build) exposes
`mango_agent_claude::testing::FakeClaudeCli`, the launcher this crate's own tests and `mea`'s
`--json-schema` tests run against. It spawns nothing. It answers the three probes from its argv:
`--version`, `--help` (the 2.1.260 text unless `with_help` says otherwise, and
`HELP_WITH_JSON_SCHEMA` for a build that declares `--json-schema`) and `auth status` (signed in
unless `with_auth(SIGNED_OUT)`). Every other launch is a turn and plays the next `Run` queued with
`with_turn`: a captured transcript through `Run::replaying`, a child that exits or stalls, or the
`--json-schema` frames through `Run::answering_schema` and `Run::leaving_schema_unanswered`. Those
frames are inline, not captured fixtures; `mea capture --transcripts` records the real thing.

It records every launch (`launches`, `turn_argvs`) and every line written to a child's stdin
(`written`). A turn nobody scripted is a launch error, so a test never passes over a launch it
did not queue. The error is an `Error::Launch`, never `ProgramNotFound`, so an unscripted launch is
not read as "not installed". It carries no argv, like every `Error::Launch`, and points at
`refused_launch_shapes`, which reads each refusal as the program, the argument count and the flag
names, with every value left out. Only the flags the turn argv builder emits are named; a value
shaped like a flag, the word after a flag that takes a value (`--model --print` names `--model`
and counts `--print`), or a flag the library never passes, is counted. `refused_launches` holds the
full argv. `Run::completing` scripts a turn whose output does not matter. Any `auth`
subcommand other than `status` is always refused: the library never logs in, so the fake never
pretends to.

`without_program()` makes every launch report `Error::ProgramNotFound`, and `unstartable(message)`
makes every launch an `Error::Launch` carrying `message`. The `_for` forms, `without_program_for`
and `unstartable_for`, take an argument (`--version`, `--help`, `status`) and fail only the launches
whose argv holds it, which is how a test breaks one probe and lets the others run.

A host turns it on in its own `[dev-dependencies]` with `features = ["testing"]` on
`mango-agent-claude`, so the fake never reaches a release build.

The fake is a named fake, not a vendor contract: a vendor fact belongs in `fixtures/claude/`,
captured by `mea capture`, and the fake replays it.

## Deliberate differences from the mangostudio TypeScript adapter

- The turn stream is a **bounded** channel; a host that stops reading applies backpressure to the
  vendor and, if it drops the stream, ends the child.
- Account **fingerprinting is gone**. The TypeScript adapter derived a keyed HMAC of the account
  email so a host could notice the account had changed. Nothing in the core carries it, and
  reconstructing it would mean reading the email this harness deliberately drops.
- **`--permission-prompts none`** is passed where the build declares it; the TypeScript adapter
  added this late and the reasoning is carried over intact.
- The **idle timeout** is host-configured and lives here rather than in a supervisor above, but the
  harness floors it at `pinned::STREAM_IDLE_TIMEOUT` (ten minutes). A Claude tool call legitimately
  runs for minutes with the vendor emitting nothing, so a shorter cap does not describe a stalled
  child — it cuts a working turn. A host that wants a longer leash sets `Limits::idle_timeout`
  above the floor and gets it.

Discovery exposes the account and build restrictions in `Discovery.permission_matrix`; the static
`Harness::permission_matrix` is its upper bound. Hosts can use the probed matrix to disable
unavailable choices before opening a session.
