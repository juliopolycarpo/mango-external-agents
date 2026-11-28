# OpenAI Codex harness (`mango-agent-codex`)

Drives the `codex` CLI a user already installed, through `codex app-server` — the interface OpenAI
documents for rich clients and uses for its own VS Code extension.

The current public-contract pin is `codex-cli 0.172.0` (`vendor/PIN` records `rust-v0.172.0`);
the supported minimum stays `0.166.0`. Older behavioral observations below retain their
dated source versions and do not qualify current startup behavior.

## Pin refresh — 2026-11-28

The reproduction pin moves from 0.169.0 to 0.172.0, published 2026-11-24 and the newest stable
release, past the three-day release-age window. The weekly drift lane (#562) compared 0.171.0;
the pin skips ahead to the newest stable release. The Linux x64 archive passed the installer's
SHA-256 check before it ran, and the checksum registry now lists all six 0.172.0 assets.
`mea capture --harness codex` regenerated `fixtures/codex/contract/` and
`scripts/vendor-codex.sh 0.172.0` regenerated `vendor/schema.json`, with an empty `CODEX_HOME`. The
followed document is the
[0.172.0 app-server guide](https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/app-server/README.md).

The public contract changes only in `version.json`: `codex --help`, `codex app-server --help` and
the initialize schemas are byte-identical to 0.169.0, and neither help lists an ACP mode. The
vendored inventory gains eight entries, all additive:

| Inventory member                                                                                                               | What it is                                          | Harness impact                                                                                                          |
| ------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| `CodexErrorInfo` values `apiKeySpendLimitExceeded`, `bioPolicy`, `organizationSpendLimitExceeded`, `projectSpendLimitExceeded` | New failure classes on an `error` or a failed turn  | `codexErrorInfo` is kept as raw JSON and surfaces as the vendor code string; no enum to extend, and no mapping by value |
| `McpServerElicitationRequestParams.environmentId`                                                                              | Which environment the asking MCP server runs in     | Not declared; the params type reads `threadId`, `turnId` and `elicitationId`, so the decline path ignores it            |
| `ThreadItem.environmentId`, `mcpToolCall.environmentId`                                                                        | The environment an item ran in                      | Not read; `ThreadItem` decoding ignores unknown members                                                                 |
| `ThreadListParams.includedThreadIds`                                                                                           | Optional allow-list of thread ids for `thread/list` | Not sent; the picker's `ThreadListParams::picker` omits it, which keeps the old behaviour                               |

A full `generate-json-schema` comparison of 0.169.0 against 0.172.0 outside the inventory shows the
same kind of change and no removed method or definition. New: the `modelProvider/default/set`
client request, a `thread/search/partial` server notification (the reducer's `Notification::Other`
arm ignores it), realtime thread items, `environmentId` on several MCP request params, and
`approvals_reviewer`, `providerId` and `reason` members on config, login and account records.
`AgentMessageDisplay`, the moderation display hint, was reshaped: `action`, `blockType`,
`checkTrustedContacts` and `cyberTrustedAccess` are gone in favour of `mode`, `reason`,
`annotation`, `replacement`, `trustedContacts` and a `version`, and `Project.position` was removed.
The harness reads none of these (the 2026-11-17 note already records that moderation is not read), so
no server request, approval or notification method it answers was removed or reshaped. The
handshake still sends `explicitGatewayOauth` and the readiness read still sends empty params. The
unauthenticated capture covers no vendor turn, and the readiness read was not run against the real
binary because it may read local credential state.

## Previous pin refresh — 2026-11-17

The reproduction pin moves from 0.167.1 to 0.169.0, published 2026-11-13 and the newest stable
release past the three-day release-age window (0.170.0 and 0.171.0 exist only as alphas). The Linux
x64 archive passed the installer's SHA-256 check before it ran, and the checksum registry now lists
all six 0.169.0 assets. `mea capture --harness codex` regenerated `fixtures/codex/contract/` and
`scripts/vendor-codex.sh 0.169.0` regenerated `vendor/schema.json`, with an empty `CODEX_HOME`. The
followed document is the
[0.169.0 app-server guide](https://github.com/openai/codex/blob/rust-v0.169.0/codex-rs/app-server/README.md).

The public contract changes only in `version.json`: the help surfaces and the initialize
schemas are byte-identical to 0.167.1. The vendored inventory gains eight entries, all additive:

| Inventory member                                           | What it is                                                            | Harness impact                                                                                                   |
| ---------------------------------------------------------- | --------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| `CodexErrorInfo` value `inferenceHookDenied`               | A workspace inference hook denied the request                         | `codexErrorInfo` is kept as raw JSON and surfaces as the vendor code string; no enum to extend                   |
| `GatewayOAuthReadResponse.supportsDeviceAuth`              | A device authorization endpoint is configured (default `false`)       | Not read; the harness reads `required` and `status` only                                                         |
| `GetAccountResponse.userId`                                | Nullable ChatGPT user id                                              | Not read, and never forwarded                                                                                    |
| `ItemCompletedNotification.contentTokenCount`              | A token count on a completed item                                     | Not read                                                                                                         |
| `ModelListParams.modelProvider`                            | Optional provider selector for `model/list`                           | Not sent; omitted keeps the app-server default                                                                   |
| `ThreadListParams.currentAccountOnly`                      | Optional scope to the current account's local history (default false) | Not sent; omitted keeps the old behaviour                                                                        |
| `moderation` on `agentMessage` and the generic item record | Optional `moderated` flag and a display hint                          | Not read, so a moderated answer reaches the host without the flag; `ThreadItem` decoding ignores unknown members |

A full `generate-json-schema` comparison of 0.167.1 against 0.169.0 outside the inventory shows
the same kind of change: new client methods (`account/securitySetup/read`, `modelProvider/list`,
`modelProvider/config/write`), a `prompt` in the gateway login response and an `input_audio` item
that now accepts `file_id` beside `audio_url`. No server request, approval or notification method
the harness answers was removed or reshaped. The handshake still sends `explicitGatewayOauth`
and the readiness read still sends empty params, which the guide says select the current provider.
The unauthenticated capture covers no vendor turn, and the readiness read was not run against the
real binary because it may read local credential state.

## Earlier pin refresh — 2026-11-13

The reproduction pin moves from 0.166.0 to 0.167.1, published 2026-11-10 and past the three-day
release-age window. 0.167.2, 0.168.0 and 0.169.0 were still inside it. The Linux x64 archive passed
the installer's SHA-256 check before it ran, and the checksum registry now lists all six 0.167.1
assets. `mea capture --harness codex` regenerated `fixtures/codex/contract/` and
`scripts/vendor-codex.sh 0.167.1` regenerated `vendor/schema.json`. The followed document is the
[0.167.1 app-server guide](https://github.com/openai/codex/blob/rust-v0.167.1/codex-rs/app-server/README.md),
which lists `requiredHumanApproval`.

The initialize response is unchanged. The only new inventory member is
`InitializeCapabilities.requiredHumanApproval`. It is experimental, needs `experimentalApi` and
asks the client to present `humanCommand` approvals to a person. The handshake sends neither, and
`protocol::schema::tests::the_handshake_never_opts_into_the_experimental_human_approval_capability`
checks that the pin declares the member and that the handshake serializes neither name. Approvals
stay brokered to the host and are never auto-answered. The capture is unauthenticated and covers
no vendor turn.

## Public-contract refresh — 2026-11-07

Official release archives for Claude 2.1.318, Codex 0.166.0 and OpenCode 1.19.5 passed
the three-day release-age policy. Linux x64 archives passed the installer's SHA-256 gate
before execution; hosted native lanes qualify their own platforms. `mea capture` regenerated
all public contracts, and `scripts/vendor-codex.sh` regenerated the inventory from the CLI.
The Codex initialize response is unchanged; initialize capabilities add explicit gateway OAuth.
The inventory retains nineteen item families, adds GCP account support and optional subagent
model/reasoning fields, and changes image-generation fields handled by the generic fallback.
Decoder and named-fake tests cover those consumed changes. Public capture is not an
authenticated vendor turn or a publication; the real subagent capture is a separate, later
recording (see [Fixtures](#fixtures)).

### Explicit gateway readiness

The [0.166.0 app-server guide][gateway-readme] requires
`initialize.capabilities.explicitGatewayOauth: true`, followed by `initialized` and a
successful `account/gatewayOAuth/read` on **every connection**, before authenticated requests
such as `model/list` or inference. Initialize success alone is insufficient: an older server
can ignore an unknown capability and retain automatic browser authorization. Unsupported,
malformed, failed or timed-out readiness reads block further requests; there is no fallback.
This documented control raises the minimum from the historical 0.154.0 baseline to 0.166.0.

The SDK and transcript recorder perform this read-only handshake. A provider without gateway
OAuth (`required: false`) can proceed; a required gateway must report `status: succeeded`.
Other states return `AuthRequired` with a manual CLI hint. Discovery reports that condition as
logged out and supplies no model catalog. Unknown/error responses establish no readiness.
Provider names, gateway diagnostics and credentials are not retained. Neither component calls
`account/gatewayOAuth/login` or starts a browser. Success reports local credential readiness,
not network validation. An official 0.166.0 read-only probe returned `required: false` and
`status: null`; no model or turn was requested by that probe. Named fake tests exercise each
entrypoint, unsupported/malformed replies, unknown states, timeouts, ordering and child cleanup.

In the unreleased 0.8 minor, `InitializeCapabilities` gains optional
`explicit_gateway_oauth`; callers constructing it can use `..Default::default()`.
The harness always sets it to `Some(true)`. Historical recordings stay fixed and their replay
adapter explicitly supplies synthetic current-protocol readiness, which is not capture evidence.

[gateway-readme]: https://github.com/openai/codex/blob/rust-v0.166.0/codex-rs/app-server/README.md#gateway-oauth-sign-in

## The executable and the version gate

|                   |                                                                                                                                      |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| Executable        | `codex`, resolved by the host (`OpenSession::with_executable`) or by name                                                            |
| Arguments         | `app-server`, and nothing else                                                                                                       |
| Version read from | `codex --version` before any app-server starts (discovery, session open, picker); the handshake's own `userAgent` as the second line |
| Minimum version   | `0.166.0` (`MINIMUM_CODEX_VERSION`); current schema pin: `rust-v0.172.0`                                                             |

The supported floor is 0.166.0 because startup requires explicit gateway readiness; the current
reproduction pin is 0.172.0. A `codex` below 0.166.0 on `PATH` reports
`GateVerdict::VersionTooOld` with both numbers and claims no capabilities; it never crashes, and no
app-server is spawned for it. That holds for a session open and the short-lived picker connection
too: they apply the same floor before they spawn `codex app-server`, because an older app-server
creates sqlite state, an installation id and system skills under `CODEX_HOME` merely by starting.
They refuse with `Error::VersionGate { found, minimum }` and launch nothing but the version command.

Both the CLI reader and the [initialization user-agent reader](https://github.com/openai/codex/blob/41e22fee981a63b3698df7ed36bad393cda24715/codex-rs/app-server/README.md#initialization)
accept one leading `v` before the numeric version and retain it in `found`. For example,
`codex-cli v0.147.0` is refused before app-server launch. If the CLI probe is unknown but the
handshake reports `codex/v0.147.0`, opening and listing refuse before any thread request and reap
the child. Plain numeric tokens keep the same floor checks.

An executable that started but printed no readable version is `GateVerdict::Unknown`.
Discovery reports `NotInstalled` only for the launcher's typed `Error::ProgramNotFound`. Every other
failure stays a typed error, with its dispatch annotation and any cleanup control: an `Error::Launch`
(a CLI without the execute bit, a host resource limit), a host policy refusal, a cancellation.
Opening and listing stop after every failed version-probe launch, without attempting an
app-server. A `--version` line nobody can parse is
`GateVerdict::Unknown`, not a refusal: a CLI that changed
the shape of its version output has not stopped working, and the host may still choose to try.

Where the version comes from, in order:

1. The `DiscoveryReceipt` on `OpenSession::discovery`, when it vouches for the executable that will
   be launched. A receipt is the host's word about one exact executable, so it counts only when it
   names a resolved path, the launch uses that same resolved path (the request's, or the harness's
   own), and it carries a version. The core has already checked its freshness, identity and the
   host-measured fingerprints, so nothing is run twice. A receipt that fails any of those tests,
   including one taken from a `PATH` lookup (which names no file, and `PATH` can resolve to another
   one inside the receipt's 300 s window), vouches for nothing and the probe below runs.
2. Otherwise one `codex --version`, run for the executable the session will spawn. That is one extra
   short process per open and per picker call (two launches instead of one, no more). A refused
   probe returns the launcher's typed error, preserving dispatch and any cleanup control, without
   starting an app-server. Only a started probe with no comparable version proceeds as `Unknown`.

A probe that never answers is bounded: at most the host's `request_timeout` for the read, then the
process stop (`kill_grace` + `kill_grace` + `shutdown_timeout` + `shutdown_timeout`, which is
`Deadlines::process_stop`) that reaps it. At the defaults that is 120 s + 14 s = 134 s, and then the
open goes on as `Unknown`. The host's cancel token is read after the probe and before the
app-server is spawned, so a shutdown that arrived meanwhile ends the open as `Error::Cancelled`
with nothing started; the probe itself is not interrupted by it and still runs to its bound.
`Deadlines` models no open stage (it has no row or method for opening a session), so this bound
is stated here and in the table below rather than computed by it.

The `--version` probe is the surface discovery already ran, and it starts nothing else: the process
prints one line and exits, and a build of `codex-cli 0.150.0` was checked to leave an empty
`CODEX_HOME` empty. The vendor's [CLI reference][cli-reference] (read 2026-10-13) does not list the
flag, so the behaviour was checked against the binary rather than quoted from the page.

The session and short-lived picker connection also apply that same floor to a parseable handshake
`userAgent` before they send a thread request, then clean up the child on a refusal. This is the
second line, for what `--version` could not say.

## The documented surface this harness drives

Every method below follows the [official app-server documentation][app-server] and the
[`codex-rs/app-server/README.md`][readme] at document revision
`41e22fee981a63b3698df7ed36bad393cda24715` (`rust-v0.153.0`), re-read on 2026-10-22.
The current public-contract CLI and schema pin are `rust-v0.172.0`. JSON-RPC
2.0 over newline-delimited JSON, **without** the `"jsonrpc"` member — the README's own words:
"bidirectional communication using JSON-RPC 2.0 messages (with the `"jsonrpc":"2.0"` header omitted
on the wire)".

| Call                            | Used for                                                 |
| ------------------------------- | -------------------------------------------------------- |
| `initialize`, `initialized`     | The handshake, carrying `clientInfo`                     |
| `account/gatewayOAuth/read`     | Explicit gateway readiness before authenticated requests |
| `account/read`                  | Whether somebody is signed in, and how                   |
| `account/rateLimits/read`       | `Session::refresh_account_usage`                         |
| `model/list`                    | `Discovery::models`                                      |
| `permissionProfile/list`        | `Discovery::permission_matrix`                           |
| `thread/start`, `thread/resume` | `Harness::open_session`                                  |
| `thread/read`                   | Metadata-only resume workspace check                     |
| `thread/list`                   | Session and harness-level listing                        |
| `turn/start`                    | `Session::start_turn`                                    |
| `turn/steer`                    | `Session::steer`                                         |
| `turn/interrupt`                | `Session::cancel`                                        |
| `review/start`                  | `Session::start_review`                                  |

`Harness::list_sessions` opens a short-lived app-server connection, initializes it, asks for a
page and closes it without starting a thread. Canceling the picker request also kills that
connection's child through the injected process control. A live `Session::list_sessions` reuses its own
connection. Both paths require an absolute, lexically normalized UTF-8 host working directory as
the `cwd` filter and refuse a query for another directory. Codex refuses that host configuration
before it launches `codex --version` or an app-server, without canonicalizing the path or reading
the filesystem. The vendor's cursor, native id, title, preview and Unix
second timestamps pass through when supplied. Every listing states its filters rather than
inheriting the server's defaults, which are creation order and interactive sources only
([`thread/list`][app-server]): `sortKey: "recency_at"`, `sortDirection: "desc"`,
`sourceKinds: ["cli", "exec", "appServer"]` and `archived: false`. `vscode` is left out because an
editor-owned thread has a live owner the host cannot see, and the subagent kinds are Codex's own
machinery. A row's timestamp is its `recencyAt`, falling back to `updatedAt` for a build that
leaves it null. Rows with missing or foreign workspace paths are
discarded even if the server returns them under the `cwd` filter. Before `thread/resume`, the
harness calls `thread/read` with `includeTurns: false` and requires its native id and original
working directory to match the request and the host's authorised directory. It checks the resume
response again before exposing the handle. A `thread/read` absence alone never authorises a fresh
fallback: the pinned `thread/resume` missing-rollout result must still confirm that outcome.
Account usage remains session-scoped; the separate
`Harness::account_usage` service returns `Error::NotSupported`.

`clientInfo.name` is always the host's own name, from `HostContext::client_info`. The README says
this identifies the client to OpenAI's compliance logging platform, so writing anything else would
be a misattribution rather than a nicety.

Notifications acted on: `turn/started`, `turn/completed`, `item/started`, `item/completed`,
`item/agentMessage/delta`, `item/reasoning/textDelta`, `item/reasoning/summaryTextDelta`,
`item/commandExecution/outputDelta`, `item/mcpToolCall/progress`, `item/fileChange/patchUpdated`,
`thread/tokenUsage/updated`, `account/rateLimits/updated`, `serverRequest/resolved`, `error`.
`thread/started` is also decoded, then ignored by the reducer; it emits no host event.
Other unmodeled notification names collapse to `Notification::Other` and are ignored.

**A failed turn keeps the vendor's classification.** The app-server documents failures as an
`error` notification with `{ error: { message, codexErrorInfo?, additionalDetails? } }` followed by
`turn/completed` with status `failed` ([app-server][app-server]). The `codexErrorInfo` label — a
string such as `usageLimitExceeded`, or the one key of an object such as `httpConnectionFailed` —
becomes `VendorError::vendor_code` on the turn's failure, taken from the completion's own error or,
when that names none, from the last report the server did not mean to retry. The harness code stays
`codex-turn-failed`.

**`turn/completed` is the only terminal.** The `error` notification reads like an ending and is
not one — it carries `willRetry`, and the turn's own completion still follows. Ending a turn there
would end the host's turn twice.

**Every terminal closes what it leaves open.** The app-server documents `item/started` and
`item/completed` as the lifecycle of a thread item and `turn/interrupt` as ending the turn with
status `interrupted` ([app-server][app-server]); it does not promise a completion for an item that
was still running when the turn was interrupted, failed or torn down. A host that only saw the
opening would keep an activity spinning and a reasoning block open, so the session tracks what it
has published and, in the same step that claims the terminal, emits one `ActivityCompleted` per
open call, in start order, and one `ReasoningEnded` per open phase, and then the terminal. The
status is `cancelled` for an interrupt, a host shutdown, and a turn the vendor reported complete
with items unreported, and `failed` for a failed turn, a malformed terminal, a lost connection
and a poisoned session. The claim is taken once, so a late second terminal closes nothing. A turn
with nothing open emits nothing extra.

The closes go through `EventSink::emit_close`. They are payload, so a turn whose payload budget
is spent has no room for them; the sink refuses such a close without committing anything, the
first refusal stops the closes, and the terminal the turn was ending with is committed as usual. A
full queue therefore costs the host the closes it had no room for and never the cancellation,
completion or failure. A stream that already committed a terminal, an overflow for instance,
refuses every close, so nothing follows it. Nothing waits for room.

**An event the core refuses fails the turn.** Every vendor id is untrusted: an activity id that is
blank, longer than the bound, or containing characters the core refuses (control and bidirectional
formatting characters) is refused rather than shortened or repaired, because a changed id would
name a different object. Dropping that event in silence would leave a host rendering a turn that is
missing an activity, so the turn closes what it holds open as failed and ends with the code
`codex-refused-event`, and the native turn is interrupted like any other abandoned one. What the turn was still asking is settled before the failure, as before an ordinary terminal, and a steer is rejected as already completed from the moment the failure is on the stream. Ids the
app-server sends today are UUIDs, so this is a guard against a malformed or changed vendor stream,
not something seen in the captured transcripts.

**Conversation events and approvals retain thread and native-turn ownership.** Delayed events
cannot finish a replacement turn. Until the `turn/start` answer names the native turn, only a frame on this session's own thread can
claim the pending id: a subagent's traffic on the shared connection is ignored there, so it cannot
be announced as the turn, cannot drop the session's own early output, and cannot become the target
of a cancel. Reviews explicitly account for the early `turn/started` id
differing from the review response. Child-thread events remain excluded until the shared API
can represent parent-child activity and approval ownership. A terminal or an explicitly refused
`turn/start` clears every owner-bound marker before it releases admission, so a cancellation reaper
or a delayed request id cannot affect a replacement turn.

## Sessions, turns and steering

One long-lived `codex app-server` per session. `thread/start` opens a conversation;
`thread/resume` continues one, with `excludeTurns: true` — the vendor keeps the transcript it
wrote, and this library never replays one into anybody's context. `ResumeMode::Fallback` starts a
new thread only when the pinned app-server returns `-32600` with the exact
`no rollout found for thread id <requested id>` result. It records that reason in
`SessionSnapshot::fallback_reason` and exposes the new native id. The same error code can also
mean configuration failure, so other refusals, timeouts and broken connections remain errors.
This distinction follows the pinned [thread resume error mapping][resume-error] and is covered by
fake app-server tests for both outcomes.

`SessionSnapshot::resumability` is always `Resumability::Unknown` here. The app-server resumes a
thread by id however a turn ended, and a cancelled turn ends with the vendor's own `interrupted`
status, so there is no stop outcome to turn into a verdict. A host that stored a Codex
thread id attempts `thread/resume` and reads the result; `Unknown` is not a warning.

`turn/start` on a live turn is taken by the app-server as a **steer** — its own documentation says
`turnTrigger` is "ignored when this request steers an already-active turn". A host that meant a new
turn would hold a stream that never gets a `turn/completed` of its own, so admission is one locked
transition and a genuinely live attempt receives the retryable typed `Error::Busy` refusal before
anything reaches the vendor.

`turn/steer` carries `expectedTurnId` as a precondition. A steer naming a turn that is not the one
running is refused here rather than landing on whatever turn happens to be live; the app-server's
own refusal (`-32600 "no active turn to steer"`) maps to `SteerRejection::TurnAlreadyCompleted`,
and its structured `activeTurnNotSteerable` refusal (`-32600 "cannot steer a review turn"` or
`"cannot steer a compact turn"`) maps to `SteerRejection::TurnNotSteerable`. The JSON-RPC client
does not retain the error's `data`, so that refusal is recognised by code and message.

The app-server answers a steer with "the accepted `turnId`" ([app-server][app-server]). When that
differs from the id the steer expected, Codex continues the turn under it, and the session adopts
it: later frames are matched against it, the interrupt names it, and the next steer's
`expectedTurnId` carries it. A host keeps steering with the native id it was given at
`TurnStarted`; the session accepts that id for the whole turn, and the last few superseded ones,
for the same attempt. The steer's answer and the continuation's first frames can arrive back to
back on separate workers, so notifications arriving while a steer is in flight are held in order
and replayed once its answer is handled; none is routed against the id the steer replaced. The
replay runs in its own task, so a host that drops its steer future mid-way does not strand the
queue. Held frames are bounded by count and by `Limits::turn_buffer_bytes`, and exceeding either
fails the session; a held frame for this conversation still restarts the idle deadline.
Steers are serialized per session, so a second steer issued while the first is in flight reads the
id the first one left behind. The JSON-RPC client keeps reading while an approval is pending, so a
steer sent then is answered without waiting for the approval.

`review/start` is sent without `delivery`, which the server reads as inline: a detached review runs
on a thread this session is not subscribed to, and its events would arrive under an id the reducer
drops. `ReviewStream::review_thread_id` reports whatever the server named.

Hosts use the shared `ReviewTarget` enum for uncommitted changes, a base branch, a commit with an
optional title, or custom instructions. Each target uses the same bounded stream, cancellation,
and completion handling as an ordinary turn. Hosts do not construct Codex requests themselves.

Attachments: image attachments travel as `UserInput::image` with a `data:` URL, verified against a
real `turn/start`. PNG, JPEG, GIF and WebP are accepted, up to four attachments and 2 MiB each.
Unsupported kinds, media types and oversized inputs are rejected before encoding or writing a
request; `UserInput` has no general-purpose file arm.

The standard Base64 encoder writes into the final data-URL buffer; its prefix, alphabet and padding
are unchanged. The [allocation receipt](measurements/codex-data-url/requalification-2026-11-07.md)
records exact output equality and a bounded per-call allocation reduction. The documented wire
surface remains [turn/start](https://github.com/openai/codex/blob/rust-v0.166.0/codex-rs/app-server/README.md#turnstart).

Cancelling before `turn/start` answers records the request and keeps the vendor's turn slot
occupied. The returned handle is interrupted as soon as it arrives; another start is refused
until the vendor completes or the start fails. A transport failure after submission returns a
`TurnStream` marked `Dispatch::AcceptanceUnknown`, rather than claiming the turn never started;
the host retains that handle to reconcile or cancel it. Late start responses only update their own
start attempt, even if a host reuses a `TurnId`. This follows the vendor's requirement to name the
active turn in `turn/interrupt` and `turn/steer`.

The slot is released when Codex commits its native terminal, before the host drains buffered
events. A dropped library `TurnStream` is owner abandonment: the harness refuses pending approvals,
sends `turn/interrupt`, waits for the turn to settle, and closes and reaps the app-server if it
will not. A browser disconnect that should leave work running must therefore retain the stream in
a host supervisor.

Teardown has one owner per session. The host-shutdown and connection-loss watcher, `close`, an
abandoned turn that will not settle, and a dropped session all request the same detached worker,
which closes the JSON-RPC client once and stops the child once. A connection that ends, like a
poisoned session, fails and releases the turn whose terminal it claimed before it wakes that
worker: closing the client stops the task that reports the connection's end, so waking the worker
first could leave the turn claimed with no terminal for the host. The wake itself is not lost when
that task is stopped or unwinds, as it does if the host's process control panics under it. For the
same reason the worker, whoever requested it, gives a terminal that is being committed up to
`shutdown_timeout` to land before it closes the client. A committer that is gone cannot land it,
so when that wait expires the worker fails the turn itself, with the vendor code
`terminal-abandoned` and not retryable: the turn's real outcome is unknown. A connection's end
that finds a poisoned session already ending the turn leaves both the turn and the wake to it. A
teardown acts for the reason a host's `close` gave when that close stopped work before the
teardown began, even if a stop worker asked for it first; a close that arrives later joins the
teardown already running for its requester's reason. The failure the worker commits in a
committer's place carries no closes for what the turn left open: those went with the claim, and a
terminal ends them for the host all the same.

That wait covers the worker's own close. The JSON-RPC client also stops the notification handler
on its own when the app-server passes an inbound budget, which is `turn_channel_capacity`
notifications or `turn_buffer_bytes` read and not yet handled. It does not drain what it has read,
and it cancels the call in progress at the await that call had reached (`docs/lifecycle.md`). A
`turn/completed` cut between claiming the turn's terminal and releasing the turn left the turn
claimed. The host then got `terminal-abandoned` one `shutdown_timeout` later, for a turn Codex had
completed.

The handler now asks the client for a cancellation hold (`Client::hold_cancellation`) around that
stretch, from the claim to the release. Two paths claim a turn's terminal from inside a notification
and both take it: a turn's own ending, and the failure of a session poisoned there. An event the
core refuses fails the turn there too, but it claims nothing and leaves the slot to the stop that
follows, so it needs no hold. While the
hold is out, an end that would cancel the handler waits for the stretch for up to
`shutdown_timeout`, and the host gets the turn's real terminal.

The stretch takes this session's locks and publishes without blocking. It never waits on the
app-server or the host. A poisoned session's interrupt does wait, so the handler sends it before
it asks for the hold. The handler also lets the interaction-settlement lock go at the claim, so a
teardown that has questions to settle does not queue behind a commit.

The handler asks for the hold before the claim. If the client has already decided to cancel, it
grants nothing and the call ends there, with nothing claimed: the turn is still admitted and
unclaimed. The client aborts the handler's task right after it decides, so this is the instant
between the two, and nobody waits for the refused stretch. The turn then ends once:

- After an inbound overflow, a turn's own ending fails with the connection's failure at once, and
  a poisoned session's turn is cancelled by the teardown at once.
- After the app-server's exit, a failed link or the client's outbound budget, the client first
  gives the queue one `shutdown_timeout` to drain, and decides the end only when that runs out.
  The same two endings follow then, with nothing more to wait for.
- After the client's own close, which nothing in the harness issues ahead of the teardown, a cut
  completion leaves nothing to commit its terminal and the host's `close` cancels the turn at
  once. A cut poison wakes the teardown itself, which cancels the turn at once.

A poison stops new work before it asks for its hold, which is why the report of the connection's
end steps aside for it and the poison's own failure is never written in that case: the turn ends
as the teardown cancels it. A host's `close` finds the turn ended before it closes the client, so
a hold refused behind it finds nothing to claim.

**A poison raised while answering an app-server request** gets its stretch whole without a hold.
A question is answered on a task of its own, one per request, which the client owns and drops at
the await it is parked at once its shutdown flag rises: at once on an inbound overflow; on the
app-server's exit, a failed link or the client's outbound budget, after the notifications already
read have reached the handler, which takes at most one `shutdown_timeout`; and on a host's
`close`, not before the teardown has ended the turn. The client holds a cancellation off only for
a call on its handler task, so `hold_cancellation` holds nothing there. The poison therefore runs
on a task of the harness's own (`Shared::poison_apart`) and the request waits for it. The task is
not tracked by the client, so no end of the connection stops it, and a request dropped meanwhile
leaves it to finish alone; the client answers the dropped request itself, with its closed error,
if the link still takes the write. That drop also wakes the teardown at once, so a poison still on
its way to the interrupt's answer does not delay it. Only the session's first stop of new work
spawns a poison and owns that wake, as everywhere else in this section: a request that finds new
work already stopped leaves the turn and the wake to whoever stopped it.

Only two sites raise a poison there: an approval, or a question round, whose
`ApprovalRequested` or `QuestionAsked` finds no room on the stream. By then the stream has
committed its own `stream-overflow` failure, so that is the terminal the host reads, cut or not,
and the poison's failure is refused behind it. What the stretch decides is the turn's release:
before, a poison cut between its claim and its release left the turn claimed, and the teardown
released it and reaped the child one `shutdown_timeout` later than it had to. Now the poison
finishes, and the teardown costs only its own stages. A poison that is itself not let go for a
whole `shutdown_timeout` is the case of the replay below: the teardown releases the turn and
reaps the child, and the poison that lands afterwards finds nothing to claim.

The poison does not use a hold because the alternative is larger than this stretch needs. A
client made with `WireOptions::with_request_handoff` runs every request on the notification task,
in wire order and awaited, where a hold works, but a handler that waits for the host's answer
would then park the request's `Responder` and answer it from another task, every answer would
take its turn in a bounded outbound queue, and a question would count against the inbound
notification budget. The harness keeps the per-request task for the host's wait.

Two committers run outside a notification call and take no hold. An end of the connection
treats them differently:

- **The steer replay**, which routes the notifications a steer held and can end or poison the
  turn, runs on a task of the harness's own. The client does not track it, `hold_cancellation`
  holds nothing there, and no end of the connection stops it. A replay that is slow is waited for
  by the teardown for `shutdown_timeout`, then the turn fails as `terminal-abandoned`; a replay
  that lands later finds its terminal refused.
- **The report of a connection's end** runs on the client's reader. Nothing in the harness stops
  the reader: only `Client::close` or dropping the client does, and the one close of a live
  session's client is the teardown's, which first ends the turn or gives a claimed one
  `shutdown_timeout`. That close waits for the report, within twice its own `shutdown_timeout`
  from its start (and 100 ms more behind a handler that blocks its thread, which the teardown's
  three-grace backstop covers), and a report that lands after the teardown abandoned the turn
  adds no terminal.

The client's wait and the worker's wait run one after the other, and each ends when the commit
lands. A commit that lands therefore costs only its own duration. A commit still unfinished after
a whole `shutdown_timeout` pays both, and the host gets `terminal-abandoned`. After an inbound
overflow the client waits one `shutdown_timeout` and stops the handler, then the worker waits one
more and fails the turn. On a `close` the worker waits one and fails the turn, then the client's
close waits one more for the stretch and stops the handler. After an inbound overflow, a
committer that holds nothing is waited for by the worker alone: its commit that never finishes
gives `terminal-abandoned` one `shutdown_timeout` after the overflow, where a held one gives it
after two.

Dropping the session starts the same teardown, and the commit gets the same wait. The worker
closes the session's client; nothing drops it under the handler.

A session dropped on a thread
without a Tokio runtime hands that worker to the runtime it was opened on. Every `close` waits for
the worker's result, so none reports success before the child is reaped. If the worker cannot reap
the child, or panics inside the host's process control, each caller receives the same
`Error::CleanupRequired` control for host reconciliation. A control that panics is told apart from
the app-server failing: the error's cause is an `Error::Link` whose peer is `the host's process
control`, as in the Claude harness, and `codex app-server` stays the peer of the link failures
only. `Closed` is published only after the reap succeeds.

Stopping a turn has four deadlines, and none of them borrows another's meaning. The
[app-server protocol][readme]
answers `turn/interrupt` with an empty result and later ends the turn with `turn/completed` status
`interrupted`; neither step has a vendor deadline, so each is bounded by the host's `Limits`:

| Stage                        | Bound                                                            | On expiry                                                                        |
| ---------------------------- | ---------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| Pending start                | `request_timeout`, from the start request or from the stop       | Start treated as unanswered; the settle stage begins                             |
| Interrupt ack                | The `turn/interrupt` request's own `request_timeout`             | Process shutdown, as for a refused interrupt                                     |
| Interrupt error during steer | `request_timeout`, from the interrupt's failure                  | The error is judged as it stands: process shutdown if the turn is still admitted |
| Turn settle after ack        | `cancel_settle_timeout` (60 s default), from the acknowledgement | Process shutdown                                                                 |
| Shutdown escalation          | `kill_grace`, then `shutdown_timeout` per teardown stage         | `Error::CleanupRequired` carrying the host's process control                     |
| Open, version probe          | `request_timeout` for the read, then the process stop            | The open goes on as `Unknown`; a failed stop is `Error::CleanupRequired`         |

The pending-start bound has two clocks. The start request's own deadline returns
`Dispatch::AcceptanceUnknown` to its caller. The stop worker also bounds its own wait by
`request_timeout`, counted from when the stop began. That second clock matters when a host keeps
the `start_turn` future alive but no longer polls it: the request's own deadline can then never
fire.

A start future dropped before any byte of its `turn/start` reached the link releases the slot at
once, with no settle wait and no kill: Codex never saw the request, so no native turn can exist.

The stages add up. With `rt` for `request_timeout`, `st` for `shutdown_timeout`, `kg` for
`kill_grace` and `cs` for `cancel_settle_timeout`, the worst cases are below. A host computes them
from its `Limits` with `mango_agent_codex::deadlines::Deadlines::from_limits`; the last column is
the method for the row, and each method's documentation says where its clock starts.

| Path                                   | Clock starts at     | Worst case                      | At the defaults | `Deadlines` method          |
| -------------------------------------- | ------------------- | ------------------------------- | --------------- | --------------------------- |
| Process stop `S`                       | the stop            | `kg` + `kg` + `st` + `st`       | 14 s            | `process_stop`              |
| Open, version probe, worst case        | the call to open    | `rt` + `S`                      | 134 s           | none: not modelled          |
| Teardown `T`                           | the teardown        | `kg` + `st` + 3 `st` + `S`      | 36 s            | `teardown`                  |
| `close`, whichever teardown it joins   | the call to `close` | `T`                             | 36 s            | `close`, `close_worst_case` |
| Inbound overflow, to the child's reap  | the overflow        | `st` + `T`                      | 41 s            | `overflow_to_closed`        |
| Agent exit or failed link, to the reap | the event           | 2 `st` + `T`                    | 46 s            | `connection_lost_to_closed` |
| Cancel, interrupt accepted             | the call            | `rt` + `rt` + `cs` + `T`        | about 5.6 min   | `cancel_interrupt_accepted` |
| Cancel, interrupt failed               | the call            | `rt` + `rt` + `rt` + `st` + `T` | about 6.7 min   | `cancel_interrupt_failed`   |

`close_worst_case` is the figure to put a host's own timeout around, plus the host's margin. It
reads 36 s because a `close` has no wait of its own: it starts the teardown or joins the one
already running, and a teardown that has started has only its own stages left. That holds for a
teardown an inbound overflow, a lost connection or an abandoned turn started. The overflow and
connection-loss rows are longer because their clocks start earlier; a peer exit or failed link
adds a second `st`, because the client drains its queue for one and then waits for a held stretch
for another. The client waits up to one `st` for a held commit before
it reports the connection's end, and the watcher starts the teardown after that report, so the
child is reaped at most `st` + `T` after the overflow. A `close` called inside that `st` starts the
teardown itself, and one called after the report joins a teardown that began at the report.
Either way it returns within `T` of its own call. A host that times from the overflow uses the
overflow row; one that times from its call to `close` uses the close row. The cancel rows exclude
the extra interrupt and settle round that a start named late pays (below).

The teardown's terms are, in order: the discarded protocol interrupt (only for a turn whose
terminal nobody has claimed), the wait for a terminal
another task claimed (only when there is one), the client's close, and the process stop (a
graceful interrupt and its wait, then the kill and its wait).

The close is the term that grew, from one `st` to three. The client bounds its own close at twice
`shutdown_timeout`. In the first it waits for a notification call that holds its cancellation off
and, at the same time, for the answers it still owes the app-server. In the second it writes the
queue and closes the link. On a connection that had already ended it also waits for the report of
that end, inside the same two.

The harness used to cut the close off after one `st`, less than the client's own bound. A close
still waiting for a held commit, or for a slow report of the connection's end, then came back as
a timeout from a teardown that had delivered the terminal and reaped the child. The harness now
gives up on the close one `st` after the client's bound. That third `st` is a backstop, so the
reap does not depend on the client keeping its bound, and a close is not expected to use it. A
client within its bound makes `T` 31 s at the defaults.

One commit can use two of those terms, the wait for a claimed terminal and the first `st` of the
close, and only if it outlasts both. These are the times measured from the host's `close` at the
defaults. A commit that never finishes gives the host `terminal-abandoned` at 5 s and the close
returns `Ok` at 10 s. A report of the connection's end that never returns gives
`terminal-abandoned` at 5 s and `Ok` at 15 s.

An inbound overflow adds a wait ahead of `T`. The client waits up to one `st` for a held commit
before it reports the end, and the teardown starts after that report. A commit that never
finishes there gives `terminal-abandoned` 10 s after the overflow, and the child is reaped at
that moment.

Tests on a paused clock assert these sums against the code, in `deadlines.rs` and in the
`worst_case` tests of `session.rs`. A fake child that spends every stage of the stop takes the
14 s of `S` (less two milliseconds so that each stage returns instead of timing out). A `close` on
a turn whose every stage stalls (the interrupt unanswered, a commit parked after the teardown
began, a call holding the client's cancellation, a link whose close never returns, and that child)
takes 31 s, which is `T` less the backstop. A `close` called inside an overflow's hold wait
and an overflow's own teardown both finished under their bounds, at 24 s from the call and 29 s
from the overflow in the run recorded here; the tests assert the bounds, not those two numbers.

An app-server that exits while the handler is parked in a commit it holds the client's cancellation
for, with notifications queued behind it, is driven through the connection-loss row. The client
reports the connection's end exactly 2 `st` after the exit (10 s): the queue never drains behind
the parked handler, and the held stretch is then waited for one more. The child is reaped 34 s
after the exit against a link whose close never returns and a child that stalls every stage of the
stop. That is the 46 s of the row less 12 s that this path cannot spend: once the connection has
ended the turn is already ended, so the teardown sends no interrupt (`kg`), and the stretch has
been given up, so the client's close has no hold left to wait for (`st`) and the harness's backstop
(`st`) is the one only an overrunning client could spend.

The rows not driven to their figure are therefore the backstop `st`, which only a client that
overruns its own bound could spend, the overflow row's 41 s (a turn whose commit is claimed is not
interrupted, and behind an overflow the held commit's wait comes first and leaves the turn claimed,
so the teardown that follows spends no interrupt stage with the existing fakes), and the
connection-loss row's 46 s, driven to 34 s as above. The cancel rows are asserted as sums only; the
stages they are made of are exercised in `tests/it/cancel_deadlines.rs`.

A cancel's first `rt` is the pending
start and its second the interrupt. In the failed case the third `rt` is the steer hold, paid only
while a `turn/steer` is in flight, and the `st` is the wait for a closing connection to fail the
turn, paid only when the connection is ending; a refused interrupt on a healthy connection with no
steer goes straight to `T`. A start whose answer was lost but that a notification later names pays one
more interrupt and settle round; if that late interrupt fails, its steer and connection waits come
on top, outside `cancel_settle_timeout`. For that whole time the session stays busy. A `cancel` call waits
only when the turn is already named: then it covers the interrupt, the settle deadline and any
shutdown. A cancel that arrives before the start answer returns once the stop is recorded. `close`
does not wait for this: it goes straight to the teardown, bounded by `T`.

Each owner has one stop worker, and it sends at most one `turn/interrupt`: repeated cancels, a
dropped stream, an idle expiry and a racing `close` all share it. Until the turn ends the slot stays
occupied and `start_turn` answers `Busy`, because Codex reads a `turn/start` on a live turn as a
steer. An expired deadline is not treated as proof the turn stopped. The harness stops waiting and
reaps the process, and the session is `Closed` only once that reap succeeds. A cancel that
arrives before `turn/start` answers returns once the stop is recorded, and the worker sends the
interrupt when the answer names the turn. The turn's terminal arrives on the start caller's
stream. If escalation cannot reap the child, `close` returns the resulting `CleanupRequired` and
its control, so nothing is lost by not waiting. A cancel on a named turn waits for the worker and
returns its error whole, including a `CleanupRequired`.

The stop worker reads the `turn/interrupt` answer in order. The JSON-RPC client settles a response
as soon as it reads it and runs notifications on a separate task (`docs/lifecycle.md`), so an
answer can reach its caller before a notification the app-server wrote ahead of it. When a turn
ends on its own while the interrupt is in flight, an error answer written after that turn's
`turn/completed` used to find the turn still admitted: the cancel returned the error and the stop
escalated to process shutdown, for a turn that had completed. The worker now sends the interrupt
with `RequestOptions::after_earlier_notifications`, so the answer is judged only once the handler
has returned from everything read before it. A turn that completed first makes the cancel succeed,
and a refusal for a turn that is still running is reported as before. This is client-side timing
only: the method, its parameters and the bytes on the wire are unchanged.

It is the only ordered request in this harness, and three things follow from it:

- The interrupt's `request_timeout` keeps running while its answer waits behind the handler. The
  handler never waits for the host: publication is nonblocking, and an overflow poisons the
  session. A host that stopped reading its stream therefore cannot delay the answer. An answer
  that does wait out the deadline is the "Interrupt ack" expiry above: the cancel returns the
  timeout after the process shutdown.
- When the app-server exits or the link fails, the unanswered interrupt fails after the frames
  already read have been handled, within `shutdown_timeout`. A `turn/completed` read before the
  exit therefore still makes the cancel succeed. With no completion read, or when the dead
  process's pipe refused the interrupt outright, the stop waits up to one more `shutdown_timeout`
  for the connection's end to fail the turn before it judges the interrupt. The stream then ends
  with the connection failure, and the cancel reports the teardown's result, not the interrupt's
  error: it returns once the child is reaped, or with that teardown's `CleanupRequired`. Before,
  the host saw either that or a `Cancelled` terminal with the interrupt's error, depending on
  task order. A session poisoned while a cancel waits is treated the same way: the stop joins
  the teardown the poison leads to, so the cancel returns once the child is reaped.
- Two interrupts stay unordered, because their answer is discarded and the caller is already
  ending the turn itself: a poisoned session's, which can be sent from inside the notification
  handler, where the client refuses an ordered request before writing it, and the teardown
  worker's, which must not wait on a handler it is about to stop.

A steer needs one more wait. While a `turn/steer` is in flight, and until the frames it held have
been replayed, notifications are held (see above) and routed later on the replay's own task, so
the handler returns from a held `turn/completed` without having routed it. A stop whose interrupt
fails, whether refused, unacknowledged or cut off, therefore waits for the hold to empty before it
judges the error. The wait has its own bound, `request_timeout`, because the hold has none this
side can rely on: a host can keep a steer future alive without polling it. A failed interrupt can
thus wait behind a slow steer answer, for that long and no longer. The wait also ends as soon as
the turn is gone, since a connection's end or a poisoned session ends the turn without going
through the hold. An accepted interrupt does not wait.

Malformed terminal frames fail their addressed turn; an unrouteable terminal closes the session.
Connection loss and host shutdown terminate active streams, release approvals and reap the process.
Native activity restarts the host's `Limits::idle_timeout`, including the streamed progress of a
running item: between a command's `item/started` and `item/completed` the app-server writes only
`item/commandExecution/outputDelta` for it, so a build that prints for longer than the deadline is
still a working turn. That activity must be this turn's own: the connection
also carries a subagent's thread, a detached review's, later frames for a turn already over, and
account-level `rateLimits` updates that name no conversation at all, and none of those extend the
deadline. An outstanding approval pauses that clock because its `approval_timeout` is the deadline
that governs Codex's blocked wait. Idle expiry
uses the same `turn/interrupt` and bounded process-reaping path as a dropped stream.
The transcript has host-configured event, byte, and pending-request limits. Overflow commits a
reserved `stream-overflow` terminal and drives shutdown instead of growing memory, silently losing
an approval, or blocking cancellation on an unread consumer.

Native reviews reject steering with `TurnNotSteerable`. Cancellation and close retain the host's
reason when they win the terminal race; when Codex completed first, its completed outcome remains
the one terminal fact.

`model/list` and `permissionProfile/list` are cursor-paginated with a server-chosen page size
([app-server][app-server]). The probe follows `nextCursor` for up to eight pages each, and the
model catalog also stops at the core's 256-model cap, counting only models the picker shows
(hidden ones are dropped as they are read). A page that fails mid-walk keeps the models already
read. A profile listing that still has a cursor after eight pages is incomplete, and is treated
like one that failed: the declared matrix stays.

## The permission matrix

All six explicit (level, routing) pairs are supported. Omitted permission fields leave the user's
Codex profile in control: the harness sends no sandbox, approval policy or reviewer override for
an axis the host has never selected. An empty `ConfigurationPatch` does not impose read-only mode.
A selected level is two vendor settings that move together,
because setting one without the other produces a configuration nobody chose:

| `PermissionLevel` | `sandbox`            | `approvalPolicy` |
| ----------------- | -------------------- | ---------------- |
| `ReadOnly`        | `read-only`          | `never`          |
| `Default`         | `workspace-write`    | `on-request`     |
| `FullAccess`      | `danger-full-access` | `never`          |

Discovery narrows the matrix to what the machine allows. The app-server documents
`permissionProfile/list` "with the project cwd to discover available profiles and whether managed
requirements allow each one" ([app-server][app-server]); the probe asks it for the host's working
directory and reads the built-in profile each level selects — `:read-only`, `:workspace` and
`:danger-full-access`. A level whose profile is reported `allowed: false`, or is not listed at all,
is unsupported under both routings with `UnsupportedReason::Other(PROFILE_DISALLOWED)`, the
constant `mango_agent_codex::permissions::PROFILE_DISALLOWED`, so a host can say a policy refused
it. A build that does not answer the call keeps the declared matrix: not being able to ask is not a
refusal. A cell narrowed only at open time still fails at `thread/start`, as the core's discovery
contract describes.

`ReadOnly` pairs with `never` rather than `on-request` deliberately: nothing at that level may
change the machine, so an escalation prompt's only honest answer is no.

| `ApprovalRouting` | `approvalsReviewer` |
| ----------------- | ------------------- |
| `User`            | `user`              |
| `AutoReview`      | `auto_review`       |

`auto_review` was accepted by a real app-server on a consumer subscription, so refusing the cell
here would be this harness narrowing what the vendor offers rather than reporting it.

The [0.166.0 thread response schema](https://github.com/openai/codex/blob/rust-v0.166.0/codex-rs/app-server-protocol/schema/json/v2/ThreadStartResponse.json)
and [reviewer definition](https://github.com/openai/codex/blob/rust-v0.166.0/codex-rs/protocol/src/config_types.rs)
identify `guardian_subagent` as a legacy alias for `auto_review`. The harness observes either as
`AutoReview`. An unknown reviewer leaves observed routing unknown and its value is discarded.
Outgoing requests continue to use only `user` and `auto_review`; the host still handles every
approval the vendor sends.

In the unreleased 0.8 minor, `ThreadStartResponse::approvals_reviewer` changes from
`Option<ApprovalsReviewer>` to `Option<ObservedApprovalsReviewer>`. Match `Supported(reviewer)`
for a known reviewer and `Other` for an unknown value; `None` still means no reviewer was provided.

Per-turn permission changes send `approvalPolicy` and the structured `sandboxPolicy` together.
Read-only disables network access; workspace-write authorises only the host's workspace and
excludes temporary directories. Full access is sent only from a host-selected configuration.
These fields use the pinned CLI's schema, which does not yet declare the newer `ReadOnlyAccess`
fields shown in the current online documentation.

Codex persists successful turn overrides. `Session::snapshot().configuration` reports the settings
a later turn inherits, split three ways: `requested` is what the host asked for, `accepted` is what
this harness encoded onto `thread/start` and `turn/start`, and `observed` contains only fields the
app-server returned while opening the thread. A successful turn override clears an observed value
only for the axis it actually superseded, because `turn/start` does not report the setting it used.
An older delayed success cannot clear an observation a newer generation already owns. A patch axis
left at `keep` retains the last host selection, or the user's Codex defaults if there has been no
selection. The [app-server][app-server] thread response can report a granular approval policy.
The harness accepts it without retaining its fields, and does not infer a host `PermissionLevel`
from the policy alone. Outgoing choices remain the three values in the table above.
Native reviews inherit the same current settings. Hosts use the shared `Session` trait and need
no Codex-specific permission state machine.

An explicit opening effort uses `config.model_reasoning_effort` on `thread/start` or
`thread/resume`, alongside any host MCP entries. The [pinned protocol][thread-protocol] declares
the request-scoped `config` field and the [official config reference][config-reference] names this
key. Opening and per-turn model/effort IDs must be nonempty, bounded and free of control
characters. Opaque model IDs remain valid without membership in a static catalog. The harness
reports an effort as accepted only after the app-server accepts the thread; any effort the
response reports stays separately observed.
An isolated 0.154.0 app-server probe returned `reasoningEffort: high` for a
`config.model_reasoning_effort: high` thread start and wrote no `config.toml`.

An explicit opening model is the `model` member of `thread/start` (and of `thread/resume`), which
the [pinned protocol][thread-protocol] declares in `ThreadStartParams`. Without one the member is absent and the app-server uses
the user's configured model. When that default is one the account rejects, the turn ends in
`modelNotFound`, and the host picks another model for the session rather than editing the user's
`config.toml`. `mea turn` exposes this as `--model ID`:

```sh
cargo run -p mea -- turn --harness codex --model gpt-5.2-codex "summarise this repository"
```

The flag is Codex only. With any other harness, including the Claude default of a turn without
`--harness`, `mea turn` refuses with `(mea turn): expected --model with --harness codex | received
--model "<id>" with --harness <harness>`, and `discover` and `doctor` refuse it as well because
they never open a session. An empty id, one with surrounding spaces or control characters, or one
past the vendor-id bound is refused with the value it received. `mea turn` does not check the id
against `model/list`: a model the account cannot use surfaces as the vendor's own refusal, printed
as it came.

## Approvals

Two of the server's questions are approvals a person can answer:
`item/commandExecution/requestApproval` and `item/fileChange/requestApproval`. Options come from
the declared `CommandExecutionApprovalDecision` / `FileChangeApprovalDecision` enums:

| Vendor decision                 | Effect  | Scope     | Risk        | Writes a rule | Note                                                     |
| ------------------------------- | ------- | --------- | ----------- | ------------- | -------------------------------------------------------- |
| `accept`                        | Allow   | `Once`    | unspecified | no            |                                                          |
| `acceptForSession`              | Allow   | `Session` | unspecified | no            | Codex forgets it when the thread ends                    |
| `decline`                       | Reject  | `Once`    | unspecified | no            | The turn goes on                                         |
| `cancel`                        | `Other` | —         | destructive | no            | Stops the turn, which a reject must not mean             |
| `acceptWithExecpolicyAmendment` | `Other` | —         | destructive | **yes**       | Only when the request proposed one and it displays whole |
| `applyNetworkPolicyAmendment`   | `Other` | —         | destructive | **yes**       | Only when the request proposed one and it displays whole |

Four facts rather than one word. The two amendments are the reason: each one writes a policy Codex
applies to later requests on its own, and the old vocabulary had no way to say that — `Other` said
"only a person can weigh this" and nothing about what agreeing would leave behind. Their scope is
left **unstated**, because Codex does not say how far an amendment reaches, and an unstated reach is
never read as the narrow one.

### Standing rules an amendment writes

An amendment option writes a rule Codex applies on its own from then on, so the option's label
carries the rule itself and never a generic description of it. The consumed projection in
`vendor/schema.json` records the field types from `codex app-server generate-json-schema`,
originally checked at 0.154.0:
`CommandExecutionRequestApprovalParams.proposedExecpolicyAmendment` is `string[]` (a command
prefix), `proposedNetworkPolicyAmendments` is `NetworkPolicyAmendment[]` where
`NetworkPolicyAmendment` is `{host: string, action: "allow" | "deny"}`, and
`networkApprovalContext` is `{host: string, protocol: "http" | "https" | "socks5Tcp" |
"socks5Udp"}`. The reply shapes are the `acceptWithExecpolicyAmendment` and
`applyNetworkPolicyAmendment` arms of `CommandExecutionApprovalDecision`.

| Proposal                             | Label                                                             |
| ------------------------------------ | ----------------------------------------------------------------- |
| `["git","status"]`                   | `Allow, and always allow commands starting with ["git","status"]` |
| `{host: "a.example", action: allow}` | `Apply standing network rule: allow "a.example"`                  |
| `{host: "a.example", action: deny}`  | `Apply standing network rule: deny "a.example"`                   |

- **The prefix is compact JSON**, because a space-joined prefix reads the same for `["rm -rf","x"]`
  and `["rm","-rf","x"]`.
- **An option is offered only when its label survives the core's option-label bound**
  (`TextLimit::ApprovalOptionLabel`, 128 code points, with control and bidirectional characters
  stripped) unchanged, checked with `normalize::bound_text` on the final string. Cutting a label
  would show a person less than the rule they are writing, which is the concealment the label
  exists to prevent, so the option is dropped instead. The four plain options remain, and the
  dropped rule is spelled out in the detail (up to 256 code points; a longer one is described as
  too long to show) as a standing rule "proposed but not offered".
- **A proposal outside the declared shape is not offered**: an execpolicy amendment that is not a
  nonempty array of strings, or a network amendment without a nonempty `host` and an `action` of
  exactly `allow` or `deny`, or that carries any other member. A rule that cannot be labelled exactly cannot be consented to.
- **The action is what the wire proposes.** A `deny` proposal is labelled `deny`, never "Allow".
  What Codex does with the current request when a `deny` amendment is applied is **unverified**:
  the pinned description says only "User chose a persistent network policy rule (allow/deny) for
  this host", so the label says nothing about the request in front of the person. The reply
  carries exactly the `{action, host}` that was labelled.
- **`networkApprovalContext` leads the detail**, ahead of the agent's own `reason`, as
  `Network access requested: <protocol> to <host>`. A context of a shape the pin does not declare
  (an extra member, or a protocol outside the enum) is shown whole as it arrived.
- **The refusal is unchanged**: `decline`. Options stay `Other`, destructive and
  `policy_changing`, so a broker's `allow()` never selects one, and nothing is auto-selected.

**Only the first network proposal is a candidate.** The choice was made deliberately:

- Every network amendment answers with the same option id, `applyNetworkPolicyAmendment`, because
  `ApprovalDecisionValue::option_id` is a public `&'static str`. Offering several would need
  indexed ids, and the broker path resolves the chosen option by reading that id back off the
  decision, so a broker choosing the second would be audited as an unresolved option, losing its
  `policy_changing` and destructive flags.
- The core refuses a request of more than `APPROVAL_MAX_OPTIONS` (16) options, and the pin
  declares no bound on the number of proposals, so offering all of them lets a long proposal list
  stop a prompt from reaching the host at all.
- Nothing is lost silently: every later proposal is listed in the detail (four at most, then a
  count). A person who wants one of those rules can decline and write it in their own Codex
  configuration.

Offering every proposal remains possible once options can carry ids other than the vendor
decision's own.

**How often a prefix survives.** The label wording leaves 81 code points for the compact JSON of a
prefix, and 91 for a network host. A host name is short enough that a network option is dropped
only for a host longer than that. A prefix keeps its option when the JSON of the whole argv fits:
`["git","status"]` (16), `["cargo","test","--workspace"]` (32) and
`["curl","-s","https://api.example.com/v1/status"]` (48) all do. It loses it for a long argv, such
as a shell wrapper around a whole script or a `curl` with an inline payload, whose JSON exceeds 81.
There is no captured corpus of real proposals to count against: the archival capture in
`fixtures/codex/approval.jsonl` records one three-word prefix with its text redacted, and the
sample of commands available locally is too small to state a rate. What is asserted is the
boundary itself, by
`approvals::tests::realistic_prefixes_mostly_keep_their_option`. A prefix that loses its option is
not silently gone: the detail carries the rule and the four plain options still work.

The running server also writes an `availableDecisions` member that **its own generated schema does
not declare**. It is deliberately not read: building the option set a person chooses from out of an
undeclared field would make every prompt depend on a member that can change without a schema
change. A test asserts the member is still undeclared, so the day it is documented is the day this
harness can start reading it on purpose.

Nothing is auto-answered. Without a `PermissionBroker` every question reaches the host as an
`ApprovalRequested` event; with one, the event is still emitted and the broker's answer is
attributed to `DecisionSource::AutoReview`.

An announcement and its pending entry's `announced` status commit under the same pending-map guard.
No later mutex acquisition separates them, so cancelling the request task after publication cannot
leave the host with a prompt that terminal cleanup treats as unannounced.

A question has the host's `Limits::approval_timeout` deadline, because the app-server sets none
of its own and blocks until the client replies. Its `expires_at` is translated once into the core
`ApprovalDeadline`, so event backpressure cannot restart the timer and broker deliberation and a
host response share the same deadline; a late host choice is refused even if the expiry waiter has
not run yet. Publication is bounded and nonblocking, so an approval audit cannot delay the
app-server reply or restart its deadline. On expiry, on a cancel and on a close, every waiting
question is answered `decline` — never `cancel`, which would stop a turn a deadline has no business
stopping. `serverRequest/resolved` releases a question the server stopped waiting on, so the task
composing a reply does not outlive the question. The same notification after this client replied
confirms that answer and consumes its bounded acknowledgement; it cannot become an early marker
that spends capacity for a later approval. An accepted host or broker choice, expiry, or native
withdrawal remains owned until its `ApprovalResolved` event is published. Terminal cleanup publishes
that retained decision before completion, cancellation or failure; a competing answer or later
withdrawal cannot replace the accepted source. The handler selects its audit and native reply under
the same settlement lock: stopping before that selection records and returns a cancelled refusal;
a choice cleanup already published keeps its matching native reply. A broker result claimed after
stopping is refused, and a failed host-response send does not accept a choice. Questions retain
their own outcomes separately through publication and grant no authority. For announced question
rounds, if the request, withdrawal or cleanup publisher is cancelled, a surviving waiter or terminal
cleanup publishes the retained outcome once. The waiter's native answer remains independent of
which path published that outcome. This is client-side timing only: it adds no app-server method or
wire field beyond the existing [documented surface][readme].

### Debug output

Every interaction carrier prints metadata only, following the `Debug` policy in
`docs/compliance.md`: `PendingApproval`, `ServerRequest`, the approval, permissions, question and
elicitation params, and every answer type (`ServerAnswer`, `ApprovalDecisionValue`,
`ApprovalResponse`, `PermissionsRequestApprovalResponse` and the question-round answers). A
debug-logged command approval reads, abridged,
`CommandExecution(CommandExecutionApprovalParams { command: Some(<14 bytes redacted>), .. })`:
which members are present and how large they are, never the command, reason, working directory,
amendment prefix, host, permission profile or answer text. Vendor-minted ids are reported by
length, as core does for an `InteractionId`; the option ids this harness offers (`accept`,
`grant:turn`) and the method names it recognises print as themselves.

The records decoded from the app-server's notifications follow the same rule, because command
output, diffs and answer text arrive in them: `ThreadItem`, `FileUpdateChange`, `TurnError`, the
item, message-delta, reasoning-delta, command-output, MCP-progress and patch-update notifications,
and `TurnReducer`, which buffers streamed text and each open activity's output until the item
completes. They print the item family, status, counts and byte sizes. `Notification` itself holds
only those records and ids, so it keeps its derive. Token usage, rate limits, statuses and the
handshake hold numbers and labels and keep theirs, and so do `CodexHarness`, `CodexDiscovery` and
`VendorConfiguration`, which reach their paths and account only through core types whose `Debug`
is already metadata-only. The boundary is stated in `docs/compliance.md`.

### Permissions

`item/permissions/requestApproval` is a third approval family: a permission profile the agent asks
to be granted, not a command or a file change. It drives through the same
`PermissionRequest`/`PermissionBroker` path as the two families above, with three options mirroring
the scopes the vendor's own `PermissionGrantScope` declares:

| Option id       | Effect | Scope     | Answers with                                    |
| --------------- | ------ | --------- | ----------------------------------------------- |
| `grant:turn`    | Allow  | `Turn`    | `{"permissions": <echoed>, "scope": "turn"}`    |
| `grant:session` | Allow  | `Session` | `{"permissions": <echoed>, "scope": "session"}` |
| `deny`          | Reject | `Once`    | `{"permissions": {}}`                           |

`permissions` always travels back exactly as the request carried it: this harness never
synthesises, widens or narrows a permission profile, and the only alternative to granting exactly
what was asked is granting nothing. It is also what the request's detail leads with, compactly
serialised and unchanged, ahead of the agent's own `reason` and `cwd`: a host or a broker offered
`grant:turn` is offered exactly this profile. Following the [app-server permissions contract][readme],
the harness offers only `deny` if the profile and its `Grants` prefix cannot survive detail
normalization unchanged. This covers the 4,096-code-point limit and stripped display-control
characters. A long reason or working directory may still be truncated after the complete profile.
`strictAutoReview` is never set — it asks the vendor to change
how it reviews later requests on its own, a standing instruction this library has no basis to give.

### Questions

`item/tool/requestUserInput` is not an approval: answering it tells the agent something and
authorises nothing, so it drives through `QuestionRequest`/`Session::answer` and a
`PermissionBroker` is never consulted about one. The pinned build's own schema marks this surface
**EXPERIMENTAL**.

| Wire field                      | Core shape                                                  |
| ------------------------------- | ----------------------------------------------------------- |
| `id`                            | `QuestionId`                                                |
| `question`                      | prompt                                                      |
| `header`                        | detail                                                      |
| `isBlocking` (round-level)      | `required`, on every question in the round                  |
| `options` non-empty             | `QuestionForm::Choice`, each option's own `label` as its id |
| `options` absent, null or empty | `QuestionForm::FreeText`                                    |

`isOther` is not offered: the neutral question contract has no arm for "one of these, or write your
own", so a round that sets it is presented as its declared choices only. A round where any question
sets `isSecret` is refused whole and natively — the wire answer is `{"answers": {}}`, the event is
`QuestionResolved` with `UnsupportedQuestion::SecretCollection` — and no part of it, blocking or
not, ever reaches the host: a password typed into a box labelled "answer" is a password in a
host's transcript. `autoResolutionMs` is declared but documented as deprecated and not read; the
deadline is the same `Limits::approval_timeout` every approval shares. An unanswered round
resolves exactly once, at that deadline, at a cancelled turn or session, or at a validated answer
from `Session::answer` — whichever is first.

A `serverRequest/resolved` withdrawal closes an announced question with `QuestionOutcome::Cancelled`
without sending another answer to the server. An answer already accepted by `Session::answer`
retains its outcome during shutdown and terminal cleanup. The pending round remains owned until
its resolution is published, so `Completed` cannot leave an accepted answer's prompt open.

#### When a question can actually arrive

The library declares `questions: true` and drives the whole round trip, but that says what it can
answer, not how often the vendor asks. What is known, read on 2026-09-30 against the pinned schema
(`0.154.0`) and a live `codex-cli 0.159.2`:

- `item/tool/requestUserInput` is in the **stable** schema of both builds, the one generated
  without `--experimental`, described as "EXPERIMENTAL". The label is a description, not a gate:
  the vendor's [app-server documentation][app-server] says some methods and fields "are
  intentionally gated behind `experimentalApi` capability" and lists `tool/requestUserInput`
  "(experimental)", yet this request stays in the stable schema. This harness sends no
  `capabilities` in `initialize`, so it never opts in to `experimentalApi`.
- The vendor's own feature list (`codex features list`, `0.159.2`, an empty `CODEX_HOME`) reports
  `default_mode_request_user_input` as "under development" and `false`. By its name it is the
  switch for questions in Default mode; this note claims nothing beyond its stage and state.
- `TurnStartParams.collaborationMode` is absent from the pinned inventory and, at `0.159.2`,
  appears only in the schema generated with `--experimental`, so the library has no supported way
  to select a collaboration mode such as Plan. This note cites no vendor sentence tying Plan mode
  to questions, so it does not claim that it would make one arrive.
- The one candidate setting found is that feature flag, and it is the user's to set. With
  `-c features.default_mode_request_user_input=true`, `codex features list` reports it `true`, and
  `codex features enable` writes it to the user's `config.toml`. That shows the flag can be turned
  on, not that turning it on makes the vendor raise `requestUserInput`; no vendor source or capture
  confirms that yet, which is what the capture task below is for. The library cannot set it. It
  starts `codex app-server` with no `-c` argument, edits no persistent Codex configuration, and its
  per-thread `config` override on `thread/start` and `thread/resume` carries only the host's MCP
  servers and the reasoning effort.

So with default settings the vendor probably never asks a question on a library turn. That has
**not** been observed end to end: no authenticated turn was run for this note, and the conformance
suite exercises the question path with a pushed synthetic request, not a captured one.

`questions` stays `true` on purpose. Reporting `false` would make conformance require `answer` to
refuse as unsupported, and a user who enabled the feature would then receive rounds the host cannot
answer.

**Capture task, open:** once a question is reachable (the feature flag enabled in the user's own
Codex configuration on a build that has it, or a supported way to select a collaboration mode),
record one round with `mea capture` and replay it as a fixture, so the question path is proven against
the vendor's own frames rather than a synthetic one. Re-check the facts above at each pin
refresh; if the vendor removes the label or turns the flag on by default, this note is out of date.

### MCP elicitations

`mcpServer/elicitation/request` asks the client to fill in an arbitrary JSON-schema form on an MCP
server's behalf. It is answered ahead of the turn-correlation gates every other server request
passes through: at this pin the `url` branch carries no `turnId` at all, and a server may write the
member as `null`, so correlating first would answer the one family whose whole point is not
receiving a JSON-RPC error with exactly that error. An elicitation that names no turn, names
another turn, or arrives outside one is still declined on the wire; only one that belongs to the
active turn is recorded as a `QuestionResolved` on it. This library renders no form — see `UnsupportedQuestion::ArbitraryForm` and the
scope note in `docs/contracts.md` — so it answers `{"action": "decline"}` immediately and natively,
never `cancel`: the vendor's own documentation is that `decline` lets the turn continue while
`cancel` ends it, and refusing to render a form this library does not own is not a reason to end
somebody's turn. None of the request's own fields (`message`, `requestedSchema`, `content`,
`serverName`, `url`) are ever deserialised, so none of them can reach a host-visible event or a
log. A `QuestionResolved` event carrying `UnsupportedQuestion::ArbitraryForm` records that the
vendor asked and this library said no; no `QuestionAsked` is ever emitted for one, because a form
is never put to a host.

Every other server-initiated request is refused with a JSON-RPC error rather than left hanging:

| Request                                                                     | Refusal                                                 |
| --------------------------------------------------------------------------- | ------------------------------------------------------- |
| `item/tool/call`                                                            | Vendor tools never enter the host's tool registry       |
| `account/chatgptAuthTokens/refresh`                                         | This library reads, stores and forwards no vendor token |
| `attestation/generate`, the v1 `execCommandApproval` / `applyPatchApproval` | No answer in the neutral approval contract              |

## Auth, without reading a credential

`account/read` answers with the kind of account and, for a ChatGPT sign-in, a plan name and an
email. `~/.codex/auth.json` is never opened, the email is never modelled, and there is no login
method anywhere.

**The account fingerprint.** A host that keeps a Codex continuation across restarts has to notice
when the signed-in account changed, and the email is the only non-secret account identity the
app-server reports ([app-server][app-server]: "`email` is null when the ChatGPT account doesn't have
an email address"). `CodexHarness::discover_with_account(host, key)` runs the ordinary probe and also
returns `CodexAccount { plan_type, fingerprint }`, where the fingerprint is
`hex(HMAC-SHA256(key, "codex:" + email))[..32]` — the value the TypeScript adapter stored, so a
migrating host keeps matching its continuations. The address is borrowed from the raw `account/read`
answer for that one digest and returned nowhere. A plain hash is refused on purpose: anyone holding it
could test a guessed address offline, so the key is required (`AccountFingerprintKey` refuses an
empty one) and never leaves the host. `Harness::discover`, which has no key, computes nothing. A
ChatGPT account without an email, an API-key account, a Bedrock account, a GCP account and an
unknown account kind have no fingerprint.

| `account/read`                      | `AuthState`                               |
| ----------------------------------- | ----------------------------------------- |
| `{"type":"chatgpt"}`                | `LoggedIn { Subscription }`               |
| `{"type":"apiKey"}`                 | `LoggedIn { ApiKey }`                     |
| `{"type":"amazonBedrock"}`          | `LoggedIn { Other("amazon-bedrock") }`    |
| `{"type":"gcp"}`                    | `LoggedIn { Other("gcp") }`               |
| an unknown future account kind      | `Unknown`                                 |
| `null`, `requiresOpenaiAuth: true`  | `LoggedOut { login_hint: "codex login" }` |
| `null`, `requiresOpenaiAuth: false` | `Unknown`                                 |

The last row matters: a build pointed at a provider of its own is not signed out of anything that
would stop a turn, and telling the user to run `codex login` would send them to fix something that
is not broken. Opening a session against a signed-out CLI fails with `Error::AuthRequired` carrying
the vendor's own command as text. The library never runs it.

The official Codex 0.166.0 schema describes `gcp` as Google Cloud Vertex AI with externally
managed credentials. This account kind is read from the documented
[app-server surface](https://developers.openai.com/codex/app-server), generated from the
[official 0.166.0 release](https://github.com/openai/codex/releases/tag/rust-v0.166.0). It adds a
non-secret sign-in mode; this library does not configure, inspect or forward those credentials.
Future account kinds decode without retaining their payload and report `Unknown`, regardless of
`requiresOpenaiAuth`. Malformed known account shapes remain decoder errors. The compatibility
tests use schema-shaped responses and a named fake launcher; they do not credit a real GCP login
or vendor turn. The startup minimum is now 0.166.0 for explicit gateway readiness.

In the unreleased 0.8 minor, `protocol::Account` gains `Gcp` and `Unknown` and becomes
non-exhaustive. Callers matching this wire enum must include a wildcard arm. The core `AuthMode`
stays unchanged: GCP uses `Other("gcp")`, and unknown kinds stay `AuthState::Unknown`. Install the
four library crates from the 0.8 minor together; published 0.7 consumers keep their existing API.

## Account quota

A host that drops `refresh_account_usage` releases its registered quota read synchronously.
A later sparse update can therefore request a missing baseline; answers from concurrent refreshes
still use read-generation ordering and retain the fresher full reading. This is host bookkeeping
around the documented `account/rateLimits/read` surface ([app-server][app-server]).

`account/rateLimits/read` returns the account's full quota, and `account/rateLimits/updated` is
"emitted whenever a user's ChatGPT rate limits change" ([app-server][app-server]) and may carry only
what changed. The session keeps the last full reading as a baseline: `Session::refresh_account_usage`
sets it, and each update is merged onto it before the result reaches the running turn as
`AccountLimits`. A window or plan the update omits or sends as `null` keeps the baseline's value; a
present one overwrites it. An update that arrives before any baseline is not shown: the session asks
for one `account/rateLimits/read` in the background and reports its full answer instead. Every full
read — that one or a host's `refresh_account_usage` — has any update that arrived while it was in
flight merged over its answer, and a refresh returns that merged reading. Updates held for a read
that failed are dropped with it rather than laid over a later one. Reads are numbered as they are
sent, and a read that answers after a later one was adopted is older than the baseline and is
dropped rather than rewinding it.

Beyond the windows and the plan, a reading carries what the documented `account/rateLimits/read`
reports about the rest of the account's quota ([app-server][app-server]):

| Vendor field                                        | `AccountLimits`                                                                      |
| --------------------------------------------------- | ------------------------------------------------------------------------------------ |
| `rateLimits.credits`                                | `credits: Credits { has_credits, unlimited, balance }`                               |
| `rateLimits.individualLimit`, `spendControlReached` | `spend_control: SpendControl { limit, used, remaining_percent, resets_at, reached }` |
| `rateLimitResetCredits`                             | `reset_credits: ResetCredits { available_count, credits }`                           |

Absence stays absent: a `null` spend-control state is unavailable rather than recovered, and
`reset_credits.credits` is `None` when only the count is known. Credits and spend control merge
like the windows — a `null` credit balance or reached flag keeps the baseline's. Reset credits are
reported only by a full read, so a sparse update leaves the last read's in place.

## Transports

`stdio` is the default and the only transport that spawns a process. The harness also declares
`unix-socket`: it attaches to an app-server the host already runs, over that server's Unix socket.
`ws://` stays undeclared. Any other pair is refused as `Error::UnsupportedTransport` before
anything is spawned or dialled.

OpenAI's [app-server documentation][app-server] (read 2026-11-13; `developers.openai.com/codex/app-server`
redirects there) lists three local transports:

> - `stdio` (`--listen stdio://`, default): newline-delimited JSON (JSONL).
> - `websocket` (`--listen ws://IP:PORT`, experimental and unsupported): one JSON-RPC message per
>   WebSocket text frame.
> - Unix socket (`--listen unix://` or `--listen unix://PATH`): WebSocket connections over Codex’s
>   default app-server control socket or a custom Unix socket path, using the standard HTTP Upgrade
>   handshake.

The page labels only the `ws://` listener ("WebSocket transport is experimental and unsupported"),
and the Unix socket line carries no such label, which is why one is declared and the other is not.
The sentence the 2026-09-30 read quoted, "The app-server command and WebSocket transport are
experimental and aren’t supported for production workloads", is no longer on the page. The
0.167.2 `codex app-server --help` still describes the command as "[experimental]", so this
transport follows a documented surface of a command OpenAI has not declared stable.

### Attaching over the Unix socket

```rust,no_run
# async fn example(host: &mango_external_agents::HostContext) -> mango_external_agents::Result<()> {
use mango_agent_codex::CodexHarness;
use mango_external_agents::{Harness, OpenSession, TransportKind};

let harness = CodexHarness::new().with_unix_socket("/run/user/1000/codex/app-server.sock");
let request = OpenSession::new("chat-1").over_transport(TransportKind::UnixSocket);
let session = harness.open_session(host, request).await?;
# let _ = session;
# Ok(())
# }
```

The transport needs Unix and this crate's `unix-socket` feature, which forwards the core's feature
of the same name and pulls the WebSocket handshake without a TLS stack. Elsewhere `TRANSPORTS`
holds `stdio` alone, so the request above is refused as `UnsupportedTransport`. The documented
surface has no Windows equivalent.

`mea turn` drives the same attach from a terminal. Start the server yourself in one terminal, then
point `mea` at its socket from another:

```sh
dir="${XDG_RUNTIME_DIR:-$HOME/.cache}/codex-app-server"
mkdir -p "$dir" && chmod 700 "$dir"
codex app-server --listen "unix://$dir/app-server.sock"
cargo run -p mea -- turn --harness codex --transport unix-socket --socket "$dir/app-server.sock" "summarise this repository"
```

The server refuses a socket whose parent directory another user could write into: one that is not
owned by the user or root, or that is group- or other-writable without the sticky bit (`0777`, for
example). It exits with `socket parent must be owned by the user or root and prevent other users from
replacing socket entries`. A `0755` or `0700` directory passes, and so does the sticky `/tmp`. Checked
on Codex 0.167.2 by starting the server under each mode. The host sees the server's own refusal; the
library does not repeat the check.

`--socket` is required with `--transport unix-socket`, refused with any other transport, and must be
an absolute path. `mea` passes it to the harness as typed and prints the harness's refusals as they
are: a path too long for a socket address, a server owned by another user, a `401` or `403` on the
upgrade. It never starts a server. `turn` skips the local `codex` probe, because an attach spawns
nothing; the server's own handshake supplies the version gate and the signed-in check.

`mea doctor` and `mea discover` take neither flag. They probe the local CLI and stay read-only;
attaching would mean opening a session, and a session start leaves a thread on the server. Given
`--socket` or `--transport unix-socket` they refuse with `(mea <command>): expected no --socket and
no unix-socket transport; <command> probes the local CLI and never opens a session`, naming
themselves as `<command>`.

- **The host owns the server and the path.** The library never starts `codex app-server`, its
  `daemon` subcommand or its `proxy`, and takes no default control-socket path: the host passes the
  socket it started or discovered. The path must be absolute and fit `sockaddr_un` (107 bytes on
  Linux, 103 elsewhere); a symlink works, and its own path is the one measured. No error or `Debug`
  line carries the path.
- **Same user only.** After connecting and before the upgrade, the harness reads the listener's
  credentials from the kernel (`SO_PEERCRED`) and refuses a server whose uid differs from this
  process's effective uid, as `Error::HostConfiguration` naming both uids. A path in a shared
  directory can be bound by whoever got there first, and nothing is sent to that server. The effect:
  a socket served by another user is refused, notably a root-owned managed daemon socket for a host
  that does not run as root. Run the server as the host's user, or run the host as the server's.
- **The upgrade.** The harness connects, sends `GET / HTTP/1.1` with `Host: localhost` and the
  standard WebSocket upgrade headers, and speaks the same JSON-RPC dialect as stdio, one message per
  text frame. A 0.167.2 server accepted that request with `101 Switching Protocols`, and answered
  the same for other targets and hosts, so the fixed values are not load-bearing there.
- **No token.** The harness presents no credential. A `401` or `403` on the upgrade is refused as
  `Error::HostConfiguration`, the same as a missing path. The documented `--ws-auth` flags belong
  to the `ws://` listener and are not driven. Login state still comes from `account/read` during
  the handshake: a signed-out server is `Error::AuthRequired`, as over stdio.
- **No spawn, no local gate.** Nothing is launched, so `refuse_outdated_before_spawn` does not run
  and the local `codex` binary says nothing about the server. The version floor applies to the
  `userAgent` in the server's own `initialize` answer, as the second line of defence does over
  stdio. A receipt in `OpenSession::discovery` is checked against the effective transport and not
  used to skip a probe.
- **Closing detaches.** `close` sends the native `turn/interrupt` when a turn is running, closes
  the connection, and leaves the server and any thread it holds running. The session's process
  control is an `AttachedPeer`: no pid, no stderr, and `kill` signals no process but shuts this
  side's connection down, which fails a write blocked on a server that stopped reading. `wait`
  resolves when the connection ended, whether this side closed or severed it or the server went
  away, so a stalled server cannot leave the teardown with a control it can never resolve. In that
  case `close` may still report that the link's own shutdown timed out, as it does for a child whose
  pipe is blocked, but the session reaches `Closed` and the host owes no cleanup. A server that
  disappears mid-turn fails the turn with `connection-terminated`, as a dead child does, and the
  message reports an unknown exit code.
- **A turn may outlive its session.** Over stdio, reaping the child guarantees a running turn
  stops. Here the only lever is the native `turn/interrupt`, sent before the disconnect and bounded
  by `kill_grace`. When the server does not acknowledge it in that bound, or a `cancel` escalates
  past `cancel_settle_timeout` because the turn never ended, the session still disconnects, and the
  host's server may keep running that turn. The turn's stream reports `Cancelled` with the reason
  either way; it records what this side did, not what the server did next.
- **Limits.** Connect plus upgrade is bounded by `Limits::request_timeout`; a server that accepts
  and never answers is `Error::Timeout`. The host's cancel token ends the dial sooner: it is
  `Error::Cancelled` with `Dispatch::NotSubmitted`, and a token cancelled before the open never
  connects. Messages are capped at `Limits::line.max_line_bytes`
  after decoding, so the reducer's three-times bound is never the one that binds on this transport.
- **Refusal shapes.** A missing path, a path that is relative or too long, a server of another
  user, and a `401` or `403` are `Error::HostConfiguration`. A socket nobody listens on is `Error::Link` naming the
  `io::ErrorKind`. Each is raised before `thread/start`, so each carries `Dispatch::NotSubmitted`.
- **Scope.** Only `open_session` attaches. `probe`, `discover` and `list_native_sessions` still run
  the `codex` executable over stdio and need it installed.

Not driven: `ws://`, `--listen off`, the vendor's default control-socket path resolution, and
`--remote` (a client option of the `codex` CLI, not of the app-server).

## MCP

`Capabilities::mcp_passthrough` is `true`. Host entries travel in the `config.mcp_servers` map
on `thread/start` or `thread/resume`, the app-server's documented per-thread override. Stdio
entries preserve command, arguments and server-only environment. Streamable HTTP entries preserve
URL and literal headers. The harness validates the URL, header names and header values with the
core `http_endpoint` module before launching Codex, the same grammar Claude and ACP apply: an
ASCII `http` or `https` URL without user information or a fragment.
Invalid, duplicate or unsupported entries fail before launching Codex;
the harness never edits the user's `config.toml` or adds server credentials to the Codex child's
environment. Servers the user configured with `codex mcp` remain available to the vendor.

The `config` field is declared on both requests by the [pinned protocol][thread-protocol], and
the field names follow the [official config reference][config-reference]. A 0.154.0 app-server
probe with an isolated `CODEX_HOME` accepted a stdio `config.mcp_servers` override at
`thread/start` and wrote no persistent `config.toml`. Fake app-server tests cover both start and
resume mapping, header and environment separation, and pre-spawn refusals. MCP tool calls still
render as `ActivityKind::Mcp`.

The `config` of both requests is written with every object sorted by member name, so its bytes are
the same whether or not some crate in the host's build turns on `serde_json/preserve_order`
(`mango-agent-acp` does). A `Value` object would otherwise keep the host's server order in one build
and sort in the other. The field stays a `BTreeMap<String, serde_json::Value>`; a sorting
`serialize_with` fixes the order without changing the public type, and arrays such as `args` keep
theirs. The [config reference][config-reference], read on 2026-11-17, describes `command`, `args`,
`env`, `url` and `http_headers` as keyed fields of an `mcp_servers.<id>` table and gives member
order no meaning, so this is about stable fixtures and captures, not a dialect difference.

## Environment

One variable survives the allowlist: `CODEX_HOME`, the directory the user's own CLI keeps its
configuration in. A child that could not find it would run under a configuration the user never
chose. `OPENAI_API_KEY` is deliberately absent — this library does no API-key plumbing of any kind.
The document is [Codex advanced configuration](https://learn.chatgpt.com/docs/config-file/config-advanced),
read 2026-10-13: "Codex stores its local state under `CODEX_HOME` (defaults to `~/.codex`)."

The base allowlist reaches this CLI too: `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`,
`XDG_CACHE_HOME`, `APPDATA` and `LOCALAPPDATA`, beside `HOME`. No Codex document found names an
XDG variable; the state this harness depends on, the account and the sessions, lives under
`CODEX_HOME`. An observation on the installed `0.162.1` standalone binary
(`strings -a <codex> | grep -o -E 'XDG_[A-Z_]+|APPDATA|LOCALAPPDATA|CODEX_HOME' | sort | uniq -c`)
finds `CODEX_HOME` 56 times and `XDG_CONFIG_HOME`, truncated fragments of the data, cache and
runtime-directory names, `APPDATA` and `LOCALAPPDATA` a few times each, the shape of a directories
library bundled into the binary. Whether the CLI calls it for
anything the harness uses was not determined, so the XDG variables reaching Codex are a
consequence of the shared base list, not something this harness relies on.

## Why the protocol types are hand-written

The plan for this crate was to vendor `codex-rs/app-server-protocol` and `codex-rs/protocol`,
because crates.io refuses git dependencies and the crates.io packages of those names are a
third-party mirror. Measuring the closure settled it the other way:

|                               |         |
| ----------------------------- | ------- |
| In-repo crates in the closure | 32      |
| Rust files                    | 421     |
| Lines of Rust                 | 177,655 |
| Third-party crates named      | 107     |

Among those 107: **`native-tls`**, which `deny.toml` bans and `scripts/check-tls.sh` exists to keep
out; **`opentelemetry`**, in a library that promises no telemetry; plus `sqlx`, `libsqlite3-sys`,
`starlark`, `tree-sitter`, `keyring`, `landlock`, `seccompiler`, `portable-pty`, `reqwest` and
`gix`. Copying that tree in to obtain a few dozen wire structs would import a TLS stack this
workspace refuses and a dependency surface no MSRV lane could hold.

What is vendored instead is OpenAI's own description of the wire.
`codex app-server generate-json-schema` is a documented subcommand; `scripts/vendor-codex.sh` runs
it against the pinned build. The broad inventory in `vendor/schema.json` lists field names, enum
values and JSON-RPC method discriminators for the existing `src/protocol/schema.rs` name tests.
It may also change when the vendor adds a field the harness ignores.

A separate `consumed` projection uses an explicit allowlist of the fields and alternatives this
harness reads or sends. It records each definition's source bundle, selected property types and
references, requiredness, nullability and variant ownership. A referenced scalar's type is also
recorded, and a non-equivalent referenced definition retains its own source path and selected
shape. A selected field or value the pinned bundle does not declare is listed as `undeclared`
on its definition or variant instead of being dropped, so an allowlist typo shows in the diff and a
vendor release that adds it shows as drift. Opaque JSON is not expanded into a vendor API. Description changes and unselected
additions do not change this projection. The recorded requiredness is the vendor schema's, not a
new rule for the Rust decoder. This is an offline drift signal, not a runtime validator: unknown
fields and variants retain their existing fallbacks, and the observed approval and reviewer
fallbacks discard unknown payloads without changing outgoing choices.

Re-pinning is `scripts/vendor-codex.sh <version>`, which requires the vendor's CLI at exactly
the requested version. Maintainers run it to update the inventory; the pinned CI lane runs the
same generator to reproduce that contract without modifying the checkout.
The schema test checks that `vendor/PIN` matches the inventory version stamp and that the pin
is accepted by the qualified minimum-version gate. It does not require pin and minimum equality.

## Fixtures

Bare `mea discover` probes every linked harness. Select Codex explicitly for its detailed report;
`mea turn` defaults to Claude when `--harness` is absent:

```sh
cargo run -p mea -- discover --harness codex
cargo run -p mea -- turn --harness codex "summarise this repository"
cargo run -p mea -- capture --harness codex       # public schema contract
cargo run -p mea -- capture codex                 # archival authenticated transcripts
cargo run -p mea -- capture codex --scenario subagent # one attribution scenario
```

`mea capture --harness codex` records the public CLI version, the text of `codex --help` and
`codex app-server --help` (`help.txt`, `app-server-help.txt`), and the generated initialization
schemas under `fixtures/codex/contract/`. None of these probes needs a login or starts an
app-server session. The complete schema inventory remains under
`crates/mango-agent-codex/vendor/`, generated by `scripts/vendor-codex.sh`.

The help files are stored as printed, as `fixtures/claude/contract/help.txt` is, except that the
desktop-only `app` subcommand (listed on macOS and Windows, not on Linux) is dropped from
`help.txt` so the contract reads the same on every system. They make the CLI's
command and transport surface part of the drift check. A new subcommand (a native `codex acp`, say),
a changed `--listen` transport list, or an `app-server` subcommand such as `daemon` or `proxy`
being added or removed fails the weekly latest-contract job and, on a re-pin, the pinned job.
At 0.172.0 (and 0.169.0 and 0.167.1 before it) neither help lists an ACP mode, so the dedicated Codex harness stays. A native mode is
the condition the ACP convergence watch in #363 waits for.

`fixtures/codex/` also holds archival conversations recorded by `mea capture codex` against a real
`codex app-server`: `handshake`, `turn`, `approval`, `interrupt`, `review`, three additional review
targets, `permission-transitions` and `user-defaults`, plus the opt-in `subagent` (below). The redaction happens in the capture
(`examples/mea/src/redact.rs`). Incoming frames retain the wire shape, enum values and opaque
identifiers that replay needs, while every other vendor string becomes `[REDACTED]`. Fixtures are
protocol evidence, not a record of a model answer, command, tool result, review or reasoning.

`--scenario NAME` selects one named Codex transcript conversation; it also works with
`--harness codex --transcripts`. Other capture modes reject it before launching a vendor. The
`subagent` scenario is opt-in with `--scenario subagent`; the default archival run keeps the ten
existing conversations. It enables `multi_agent_v2` only for its app-server process, starts a read-only
thread with approvals set to `never`, and asks for exactly one child that replies without tools.
It waits for the parent thread's terminal frame, then requires a received `subAgentActivity` item
with a nonempty, unmasked `agentThreadId`. A completed turn without that evidence fails rather
than being credited as a capture. The generated header records the CLI version, capture version,
timestamp and process feature. Failed conversations retain redacted traffic in
`subagent.partial.jsonl`; a timeout names the scripted request that stalled. Neither a partial
record nor an unqualified completed transcript proves attribution. An unqualified completion goes
to `subagent.unqualified.jsonl` with an explicit first-line marker; its error reports the received
item types, or none. Completed evidence replaces a stale partial diagnostic, and a qualified
capture also removes the stale unqualified diagnostic. Only qualified evidence uses
`subagent.jsonl`. The identity is structural;
the child's display path and free-form text remain redacted.

This follows the official [app-server protocol](https://developers.openai.com/codex/app-server)
and [subagent configuration](https://learn.chatgpt.com/docs/agent-configuration/subagents).
Feature availability must be checked against the captured CLI version; enabling a process flag
does not prove that the selected model emitted an attributed item.

### The real subagent capture

`fixtures/codex/subagent.jsonl` is one qualified capture: Codex 0.167.2, recorded on 2026-11-14
(`capturedAtUnixSeconds` 1794636868 in its `# capture` header) with
`mea capture --harness codex --transcripts --scenario subagent --model gpt-5.6-terra`. It is a
maintainer capture that CI cannot reproduce, so it stays fixed; refreshing it means repeating that
command on a machine with a working login. The transcript shows the parent turn start, a
`subAgentActivity` item (`kind: started`) on `item/started` and `item/completed` that names the
child in a nonempty `agentThreadId`, the child thread running its own turn, a
`collabAgentToolCall`, and a second `subAgentActivity` (`kind: completed`, item id
`subagent-completed-...`) before the parent's `turn/completed`.
`tests/it/replay/subagent.rs` replays those bytes through `CodexHarness`: the child id becomes
`Activity::subagent_id` on both subagent items; the parent turn stays the host's and ends once,
since the child thread's own `turn/completed` does not end it; and no approval, question, broker
call, or response frame follows. `ThreadItem::SubAgentActivity` models only `id`, `agentThreadId`
and `kind`, and the `collabAgentToolCall` is a `ThreadItem::Other` that keeps only `type`, `id`
and `status`. The rest, including the `[REDACTED]` `agentPath`, `senderThreadId` and `tool`, is
unmodelled JSON that deserialisation drops, so none of it is carried or interpreted. A second test reads the fixture's header and server frames, so a
synthetic file in its place fails by name. These tests are separate from the schema-shaped
attribution tests that predate the capture.

What the capture does not show:

- It is one run, on one account type (a ChatGPT `free` plan), and the account's default model was
  refused, so the capture passed `--model` with a model that account lists.
- The `collabAgentToolCall` arrives with `[REDACTED]` sender and tool and an empty
  `receiverThreadIds`, so no link from that call to the child is observed. `parent_id` stays
  absent, and the harness does not infer one.
- The child thread's own frames (`turn/started`, token usage, `turn/completed`) are on the shared
  connection and are ignored as another conversation's, not attributed.
- The model's reply text is redacted, so the capture says nothing about subagent output.

`--model ID` opens every conversation's thread on that model instead of the user's configured
one, and works with `--harness codex --transcripts` and with `mea capture codex`:

```sh
cargo run -p mea -- capture --harness codex --transcripts --scenario subagent --model gpt-5.2-codex
```

Before any thread starts the capture walks `model/list` by cursor, the same picker-visible catalog
the harness reads, and refuses an id the server did not list: `expected a --model id that
model/list names, received "<id>"; listed ids: <id>, <id>`. The walk stops at 16 pages and at a
repeated cursor. The sent `model/list` pages and their answers are part of the transcript, after
`account/read`. A capture that chose a model also records it on a `# model: ID` line under the
first header line, so a fixture states what it ran on; a capture without the flag has neither the
line nor the check, and the committed fixtures are unchanged. The `user-defaults` scenario exists to
record the user's own defaults, so under `--model` it records the user's defaults for everything
except the model. Contract captures and the harnesses with no transcript recorder refuse the flag with `(mea
capture): expected --model with a transcript capture ... | received ...`; Claude takes it too, see
[the Claude guide](harness-claude.md#transcript-capture).

The approval fixture records a **refusal**. A fixture that captured a grant would be a recording of
this tool letting an agent out of its sandbox, checked into the repository.

## Answer text

The answer streams as `item/agentMessage/delta` and arrives again, whole, on the `agentMessage`
item's `item/completed`. Deltas are emitted as they come; the completion adds only the text its
deltas did not deliver, so a message that was never streamed — as a resumed conversation can
deliver one — still reaches the host exactly once. When the completed text does not start with what
was streamed, the vendor rewrote the message and the whole text is emitted. The streamed text is
kept per message only up to what one stdio line can carry once decoded (three times
`Limits::line.max_line_bytes`, since repairing invalid UTF-8 can triple a line, and never more than
`max_buffered_bytes`): a completion cannot begin with more than that, so past
it the text is dropped and the completion is emitted whole, never refused. The documented item
shape is `agentMessage - {id, text, phase?} containing the accumulated agent reply`
([app-server][app-server]).

A turn may hold at most 1,024 activities open at once (`MAX_OPEN_ACTIVITIES`, the same figure as
the default `Limits::turn_channel_capacity`). The app-server decides how many items a turn starts,
and each open one keeps an id and a bounded output tail, so the count is capped here rather than by
the vendor. The start past the cap is not forwarded. The reducer records the failure and the
session fails the turn the way it does for an event the core refuses: every activity the host was
told about is closed as failed, the turn ends as an `Error` coded `codex-activity-overflow` naming
the limit and the count reached, and the native turn is interrupted. Admission stays held until
Codex reports the turn over, so a second `start_turn` is `Busy` until then, and frames that arrive
after the failure do not reach the host. A repeated id is not a new activity, and a completed one
frees its slot. The cap is a constant, not a `Limits` field.

## Structured content

What an item reports reaches a host as structure rather than as one more line of `detail`:

| Item                                | `ActivityContent`                                                                  |
| ----------------------------------- | ---------------------------------------------------------------------------------- |
| `fileChange.changes[]`              | `Diff { files }`, one `FileChange` per change, `diff` as the unified diff          |
| `commandExecution.aggregatedOutput` | `Output { text }`, beside the detail that also carries the exit code               |
| `plan.text`                         | nothing — freeform at this pin, and splitting it into steps would invent structure |

While an item runs, its streamed progress updates the same activity through `ActivityUpdated`,
following the [item notifications][app-server] the app-server documents:

| Notification                        | `ActivityUpdate`                                             |
| ----------------------------------- | ------------------------------------------------------------ |
| `item/commandExecution/outputDelta` | `detail`: the most recent 2,000 characters of output         |
| `item/mcpToolCall/progress`         | `detail`: the most recent 2,000 characters of progress lines |
| `item/fileChange/patchUpdated`      | `detail`: the paths; `content`: `Diff` of the patch as it is |

An activity reports at most one update every five seconds — the first after a quiet window is
emitted at once, and what was held back rides the next one — and `truncated` says when the tail
dropped older output. The completed item still carries the whole `aggregatedOutput`. Progress for
an item this turn never announced as an activity, or already completed, is dropped rather than
addressed to a call id the host was never told about.

`FileChange::kind` stays **absent**: the pinned schema states no per-file kind, and reading one off
the diff text would be the re-parsing the type exists to prevent. Every activity carries the item's
own id in `item_id`. The per-variant inventory regenerated from Codex 0.154.0's documented
`app-server generate-json-schema` confirms `agentThreadId` on `subAgentActivity`; it travels as
`Activity::subagent_id` through `Activity::by_subagent`. The collaboration family's `senderThreadId`
and `receiverThreadIds` do not identify this item. Missing or empty child identities stay absent,
and no parent call id is inferred. This identity is for display only, never a host tool executor.
The offline tests parse schema-shaped wire values; the replay of the real 0.167.2 capture
(see [Fixtures](#fixtures)) checks that the same attribution holds on the vendor's own frames.

In 0.8, `ThreadItem::SubAgentActivity` gains `agent_thread_id: Option<String>`. A host constructing
the wire variant must supply it (`None` preserves the previous behavior); a host matching the
variant can add `..` or bind the new field. Install the four library crates from the 0.8 minor
together. Published 0.7 sources and registry consumer fixtures retain their existing API.

An item family this build does not model — `imageView`, `dynamicToolCall`, `sleep`, or one a
newer Codex adds — is still work the agent did, so it renders as an `ActivityKind::Other` activity
named by the vendor's own `type`, bracketed by its `id`. Echoes of the client's own input
(`userMessage`, `hookPrompt`, `functionCallOutput`) render nothing, and an unknown item without an
id renders nothing because no completion could address it. The item families are listed in the
[app-server documentation][app-server].

Starting and completing an item use the same family/identity eligibility decision. Completion
checks that decision directly, so finishing a patch does not construct and discard a started
activity with another copy of its diffs.

## Host tests

The optional `mango-agent-codex/testing` feature exports `testing::VersionAnsweringLauncher` for
hosts that queue a fake app-server process. It answers the exact `codex --version` probe at this
crate's minimum version without consuming the queued child. Configure an additional executable
with `with_executable` and an older or changed banner with `with_version_line`. Other programs
and argument shapes retain the inner launch specification, I/O, controls and typed errors.
The [crate README](../crates/mango-agent-codex/README.md#host-tests) describes the unreleased API.

## Known gaps

- No `ws://` transport, which the vendor labels experimental and unsupported, and the Unix socket
  attaches sessions only: `probe`, `discover` and `list_native_sessions` stay on stdio (see above).
- Subagent attribution has one real capture (Codex 0.167.2, one `free` account, one model) and
  the pinned schema. No capture links the collaboration tool call to the child, so no parent call
  id is carried.
- Claude-style plan structure has no counterpart; `plan` is freeform text at this pin.
- `PermissionLevel` sends `AskForApproval::Never` (`never`) for read-only/full access and
  `AskForApproval::OnRequest` (`on-request`) for default access. `Untrusted` is modeled but
  never sent by this mapping; the vendor's `granular` variant is accepted on responses only.
- `thread/fork`, thread archival, the queue and the realtime families are not driven.
- Vendor steering refusals other than "no active turn" and "cannot steer a review/compact turn"
  retain the vendor error; native reviews are rejected locally as `TurnNotSteerable`.

Compliance posture: see [compliance.md](compliance.md).

The [interface README][readme] is pinned to document revision
`41e22fee981a63b3698df7ed36bad393cda24715` (`rust-v0.153.0`), re-read on 2026-10-22.
Its rich-client, `clientInfo` and WebSocket statements match the quotations in
[compliance.md](compliance.md#openai-codex-mango-agent-codex). The tested CLI remains
`rust-v0.154.0`; that tag does not contain the README. This citation repair does not
requalify a vendor build.

[readme]: https://github.com/openai/codex/blob/41e22fee981a63b3698df7ed36bad393cda24715/codex-rs/app-server/README.md
[resume-error]: https://github.com/openai/codex/blob/rust-v0.154.0/codex-rs/app-server/src/request_processors/thread_processor.rs
[thread-protocol]: https://github.com/openai/codex/blob/rust-v0.154.0/codex-rs/app-server-protocol/src/protocol/v2/thread.rs
[config-reference]: https://developers.openai.com/codex/config-reference
[app-server]: https://learn.chatgpt.com/docs/app-server
[cli-reference]: https://learn.chatgpt.com/docs/developer-commands?surface=cli
