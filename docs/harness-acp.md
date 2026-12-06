# Agent Client Protocol harness (`mango-agent-acp`)

One harness for every agent that speaks the [Agent Client Protocol][acp] as the agent side. The wire
types are the official [`agent-client-protocol-schema`][schema] crate's; the connection is this
library's own JSON-RPC 2.0 peer, the one the Codex harness uses. What differs between agents is not the protocol — it is
the argv, the version string, the login command and the documents a host's disclosure links, and those
live in a **profile**. Adding an agent is a table entry, not a new harness.

Evidence is dated per section below: profile live checks, committed captures and vendor
documentation reads are separate receipts. Later documentation reads do not requalify
a vendor binary. Re-verify the linked pages before relying on them.

[acp]: https://agentclientprotocol.com/protocol/overview
[schema]: https://crates.io/crates/agent-client-protocol-schema

## The surface driven

ACP **v1 only**. Every `unstable_*` feature of the schema crate stays off, so
the wire this crate speaks is the one the specification documents as stable. An agent whose
`initialize` answers a different `protocolVersion` is refused before a session exists — negotiating
down would mean sending v1 messages to an agent that answered something else.

| What          | Method                                                                  | Reference                                                                                    |
| ------------- | ----------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| Handshake     | `initialize` (`protocolVersion: 1`, `clientCapabilities`, `clientInfo`) | [initialization](https://agentclientprotocol.com/protocol/v1/initialization)                 |
| Open          | `session/new` with the host's authorised working directory              | [session setup](https://agentclientprotocol.com/protocol/v1/session-setup)                   |
| Resume        | `session/load`, when `agentCapabilities.loadSession`                    | [session setup](https://agentclientprotocol.com/protocol/v1/session-setup)                   |
| Turn          | `session/prompt`, whose response is the turn's end                      | [prompt turn](https://agentclientprotocol.com/protocol/v1/prompt-turn)                       |
| Stream        | `session/update` notifications                                          | [prompt turn](https://agentclientprotocol.com/protocol/v1/prompt-turn)                       |
| Approvals     | `session/request_permission`                                            | [tool calls](https://agentclientprotocol.com/protocol/v1/tool-calls)                         |
| Cancel        | `session/cancel`                                                        | [prompt turn](https://agentclientprotocol.com/protocol/v1/prompt-turn)                       |
| Level         | `session/set_mode`, when the profile knows a mode id                    | [session modes](https://agentclientprotocol.com/protocol/v1/session-modes)                   |
| Configuration | `session/set_config_option`; complete `configOptions` replies           | [session config options](https://agentclientprotocol.com/protocol/v1/session-config-options) |
| Listing       | `session/list`, when `sessionCapabilities.list`                         | [session setup](https://agentclientprotocol.com/protocol/v1/session-setup)                   |
| Close         | `session/close`, when `sessionCapabilities.close`                       | [session setup](https://agentclientprotocol.com/protocol/v1/session-setup)                   |
| Give up       | `$/cancel_request`, for a request given up after its write began        | [cancellation](https://agentclientprotocol.com/protocol/v1/cancellation)                     |

`authenticate` is **never sent**. See [Auth](#auth).

## Transport

`TransportKind::Acp` only, through `AcpSpec::ChildPipes`. The host's `ProcessLauncher` spawns the
agent and the library receives the pipes. The official Rust SDK (`agent-client-protocol`) is not a
dependency: its connection, its process spawner and its stdio adapter are all things the host or
the core already own, and `deny.toml` bans the crate so it cannot come back through another one.
Only its schema crate is used, pinned exactly, with `schemars` and `tracing` off.

The core's `LineStream` and `ByteSink` frame the pipes, one JSON-RPC message per line each way
and incoming lines under `Limits::line`, and `transport::frame` hands them back as a `Link`. The core's
`jsonrpc::Client` speaks over that link and enforces every queue bound:

| Bound                    | Limit                                                                    | Unit                                | Default           | Passing it               |
| ------------------------ | ------------------------------------------------------------------------ | ----------------------------------- | ----------------- | ------------------------ |
| Queued incoming messages | larger of `Limits::turn_channel_capacity` and `max_pending_requests`     | notifications and agent requests    | 1,024             | ends the connection      |
| Queued incoming bytes    | `Limits::turn_buffer_bytes`                                              | serialized bytes                    | 8 MiB (8,388,608) | ends the connection      |
| One outgoing frame       | `HostContext::outbound_buffer_bytes()` (defaults to `turn_buffer_bytes`) | serialized bytes, excluding newline | 8 MiB (8,388,608) | refuses that frame alone |
| Queued outgoing bytes    | twice `HostContext::outbound_buffer_bytes()`                             | serialized bytes, excluding newline | 16 MiB            | ends the connection      |
| Queued outgoing frames   | the incoming message limit + 2 x `max_pending_requests` + 3              | frames                              | 1,155             | ends the connection      |

Incoming messages are counted individually: a batch is charged one message per member that is a
notification or a request, and the whole batch is counted before any of it is handled, so a batch
that does not fit ends the connection with nothing of it delivered. A response takes none of the
message budget: its place was reserved when its request was admitted. The message cap is
deliberately not `max_pending_requests` alone: a burst of ordinary notifications is not request
concurrency. Notifications and turn events are related but not one to one (a first thought chunk
opens reasoning and adds a delta; a completed tool call starts and completes an activity), so the
message count is a coarse guard and the byte budget is what bounds retained wire payloads. These
are not heap bounds. A host may set a very large count to rely on bytes alone; the queues and the
request admission semaphore are clamped to what tokio can allocate rather than panicking (a
`usize::MAX` there means no cap in practice, and opens, runs turns and closes like any other
value).

The incoming budgets bound what waits for the handler, not how much an agent may write. The
reader yields before each line, so on a current-thread runtime a line is normally handled
before the next is counted, and a burst many times the budget costs nothing. On a multi-thread runtime the
reader and the handler run at once: the budget has to absorb how far the reader gets ahead, and
nothing makes the reader wait. The handler never waits on the host (see below), so in practice
it keeps up; the default 1,024 messages is the margin.

A host can set `HostContext::builder().outbound_buffer_bytes(bytes)` independently of incoming
frames and turn events. An explicit override must be nonzero and at most the smaller of
`u32::MAX` and tokio's `Semaphore::MAX_PERMITS`; invalid values are configuration refusals.
Unset preserves existing default and custom `Limits::turn_buffer_bytes` behavior.

`outbound_buffer_bytes` means two things, and a host sees a different outcome at each:

- **One frame may be that large.** A larger one is refused alone: the call returns
  `Error::LimitExceeded` ("bytes in one frame to the ACP agent") with `Dispatch::NotSubmitted`,
  nothing is queued and the session stays usable. A prompt meets this in `start_turn` (see
  [Attachments](#attachments)).
- **The queue may hold twice that**, counting the frame being written until its write returns.
  That is room for the largest frame and as much again behind it, so a prompt that fills the
  frame budget can still be followed by its `session/cancel`. A frame that would pass it, or the
  frame count, ends the connection.

The frame count is sized so that what this side queues by itself always fits. With `r` for
`max_pending_requests` that is at most 2`r` + 3 counted frames at one moment: the prompt, the
`r` requests beside it, the answers to `r` parked questions withdrawn at once by a cancel, and
`session/cancel` with its one repeat. `$/cancel_request`, `-32700` and `-32600` are queued beside the
bounds and count for nothing. The incoming message limit is added on top for answers the agent
asks for and this side gives on the spot (`-32601`, a question past the cap). Only those can
fill the frame count, so a host's own `cancel` or `close` never passes it, and a frame-count
overflow is always an agent that keeps asking and reads nothing.

The byte bound has no such guarantee. It counts every frame whatever its source, so with
`outbound_buffer_bytes` set smaller than what this side has to say at once (a cancel's withdrawn
answers, say, behind an agent that is not reading) this side's own frames can pass it. Either
overflow is reported as `acp-transport-overflow` even when the host had asked for the turn to
stop: the session is gone, and that is why.

So the outgoing ACP frames a host holds for one session are bounded by twice
`outbound_buffer_bytes`, 16 MiB at the defaults, not by that number itself, apart from the few
small frames queued beside the bounds. String allocation
capacity, parsed messages, attachments and host-supplied sinks are outside that accounting, so
this is not a hard memory bound either.

What the host observes when a queue bound ends the connection: the turn in flight ends with one
`EventKind::Error` whose code is `acp-transport-overflow` and whose message is the core
`Error::LimitExceeded` text, for example
`expected at most 8 JSON-RPC messages queued from the ACP agent, received 50`, instead of a
`Cancelled { reason: Requested }` or the generic `acp-link-closed`. That holds when a host `close`
races the overflow's cleanup. One outcome takes precedence: if the process cleanup itself fails,
the turn ends with `acp-link-closed` naming the cleanup failure, because a possibly live child
is the more urgent fact. A session request
awaiting an answer on that connection returns `Error::LimitExceeded` with the same subject, limit
and received value. The session then reaches `Closing` and, once the child is reaped and the turn's
terminal is written, `Closed`. An inbound overflow does not drain what was read before it: an
agent's own refusal still waiting its turn behind notifications is reported as the overflow.

A host `ProcessControl` that panics while the child is stopped is the host's failure, not the
agent's. The cleanup error is still `Error::CleanupRequired`, carrying the control for
reconciliation, and its cause keeps the `acp-link-closed` code, but the message names the party:
`the host's process control failed: expected the host's process stop to return | received: it
panicked` (`it was cancelled` when the stop task was cancelled instead).

`AcpSpec::Http` represents an endpoint in configuration and remains **unsupported**. The public
`transport::connect` API returns `Error::UnsupportedTransport` for it before launching a child.
Only `AcpSpec::ChildPipes` is supported; accepting an HTTP URL in configuration does not make it a
working transport.

The policy decision in [#10](https://github.com/juliopolycarpo/mango-external-agents/issues/10) keeps
TLS `ring`-only. The evaluated `agent-client-protocol-http` 3.3.0 dependency path pulls `aws-lc-rs`
through `reqwest` 0.13's `rustls` feature and `async-tungstenite`'s
`tokio-rustls-webpki-roots`, which this workspace's `deny.toml` bans. HTTP support requires a concrete
supported-agent need, a reviewed compatible dependency path and supported-target evidence. An
upstream backend change alone does not enable a carrier or relax that policy.

## The driving model

`client::drive` connects the peer over the framed link and returns a `ConnectionHandle` that owns
it and the child. The peer reads on one task and hands notifications and the agent's requests to
the handler in arrival order on a second, a request with the responder that answers it. No
`LocalSet` and no thread per session.

Every answer to the agent is queued, not written, by the call that gives it: it takes its place
behind what this side queued before it and ahead of what it queues after, and it counts against
the outgoing queue's bounds like any other frame. A withdrawn question and then `session/cancel`
reach the agent in that order.

What the handler does with the agent's traffic:

- A `session/update` is reduced and emitted on the notification call. The call reserves bounded
  transcript capacity and returns. If the transcript budget is exhausted, the stream commits its
  terminal error and the prompt owner cancels native work; the handler never waits for a host to
  read.
- A `session/request_permission` must not wait for an answer inline, because the answer arrives
  through `Session::respond` on another task. It parks the reply and returns, and it has done so
  before anything the agent sent after it is handled, the answer to the prompt included: a
  question still parked when the turn ends is always there for the turn to withdraw. Broker
  deliberation is a separate callback that lives only as long as its question stays parked, so
  `Limits::max_pending_requests` caps it too. Once the question is answered, withdrawn, expired,
  cancelled or swept by a close, the broker's `decide` future is dropped rather than left to run
  out the approval deadline; a broker must tolerate that, as it already must at the deadline.
- Permission registration, announcement and native reply serialize with the turn's terminal drain.
  Prompt completion and a refused update both seal permission settlement before draining pending
  requests. A stream overflow can commit a terminal before that drain; registration, announcement
  and decisions also check the stream terminal and withdraw when it is already committed. A
  decision checked before a concurrent terminal may still take effect. Later requests and broker,
  host or deadline decisions receive ACP's `cancelled` outcome. During a terminal drain, an
  announced request resolves once as withdrawn before the terminal; an unannounced request produces
  no audit row. A stream overflow may already have committed its terminal. This follows ACP's
  [permission cancellation](https://agentclientprotocol.com/protocol/v1/tool-calls#requesting-permission)
  outcome and also covers a prompt that finishes before its permission request does. Withdrawal
  keeps its audit ownership until cancellation and terminal draining can observe that resolution;
  single-request, bulk and explicit-cancel cleanup follow the same rule.
- If a refused update starts draining first, it publishes the failure before the prompt owner
  releases the slot. If the prompt owner claims the terminal first, it keeps the cancel reason
  and closes the remaining activities. A later cleanup preserves the call IDs already closed by
  the failure.
- Any other request is answered `-32601` (`Method not found`), and one whose `session/request_permission`
  parameters cannot be read `-32602`, with no `data`: nothing the agent sent is echoed back.
- Any other notification is dropped without an answer.
- A `session/update` this build cannot read is dropped too, and the turn is told once: the first
  one in a turn becomes a warning `EventKind::Notice` ("The agent sent an update this client
  could not read") in this library's own words, with nothing of the frame in it. A readable
  foreign `sessionId` is dropped without consuming this warning; an unidentifiable envelope still
  warns the turn that owned it at admission. It is not
  progress, so it does not restart the idle deadline, and it does not fail the turn. A tool
  call whose first frame was lost this way is opened by its next `tool_call_update`.

One stretch on the notification call must run whole: a `session/update` whose event the core
refuses to publish fails the turn there, taking the turn's reducer and questions and then
committing `acp-refused-event`. The peer cancels a notification call when the agent passes an
inbound budget and when the connection is closed, so that stretch asks for
`Client::hold_cancellation` first, and those ends wait for it, up to `shutdown_timeout`. A hold
asked for after the end was decided is refused: the call ends at the ask, before it has taken the
turn's reducer or its questions, and nobody waits for it. The turn's owner then finds the running
calls to close and the questions to withdraw, as it does for any end, and writes the one terminal.
Apart from that and the stream's own overflow terminal, which `emit` commits where it is called,
every terminal is committed off the notification call, by the prompt's own task or by `close`.

Every request asks for its answer behind the notifications read before it
(`RequestOptions::after_earlier_notifications`). A `session/prompt` answer reaches the prompt's
owner only after the turn's last `session/update` was emitted, a `session/set_config_option`
answer only after a `config_option_update` the agent sent ahead of it, and a `session/load`
answer only after the replay.

Every request except `session/prompt` is bounded by `Limits::request_timeout` and fails with
`Error::Timeout` naming the method. The prompt is a turn and may take as long as the agent needs:
its answer has no deadline and it stands outside the request budget, in both directions. Its
frame, like every frame, must still be written within `request_timeout` of being queued. Timing out or
abandoning a generic request seals request admission, tells the agent which request was given up
(`$/cancel_request` naming its id) and starts owned connection cleanup. Returning the permit
while keeping the connection open would allow an unresponsive agent to defeat the pending-request
budget.

What the peer writes that the agent did not ask for, all JSON-RPC 2.0:

| Frame                            | When                                                                                                                                                                                                                                                                                                                                                                                             |
| -------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `-32700`, `id: null`             | a line that is not JSON, not quoted back; at most 8 wait at once                                                                                                                                                                                                                                                                                                                                 |
| `$/cancel_request` (`requestId`) | a request this side gave up after its write began                                                                                                                                                                                                                                                                                                                                                |
| `-32600`                         | JSON that is neither a request nor a response: a bare value, an empty batch, a batch member that is not an object, or an object with no `result` or `error` and no `method` that is a string. An object with only a string or number `id` stays what it always was, a response with no result. The id is echoed when usable and at most 128 bytes, and is null otherwise. At most 8 wait at once |
| nothing                          | a blank line                                                                                                                                                                                                                                                                                                                                                                                     |

Request ids are decimal strings counting up from `"1"`. An id is the client's to choose and an
agent only echoes it.

## Turns

One `session/prompt` in flight per session. The response *is* the turn's end, so two prompts would race
for one stream of updates with nothing on the wire to tell them apart; a second is refused with
`Error::Busy` rather than queued. The slot belongs to the prompt. Dropping its `TurnStream`, an
overflow, or an explicit cancel first sends ACP's `session/cancel`, waits for `Limits::kill_grace`,
then escalates through the host's process control if the prompt remains live. The owner remains
installed until that native work can no longer report, and each turn carries a generation so a late
prompt can only ever end its own turn.

ACP v1 does not acknowledge a submitted prompt or assign it a turn handle. A prompt queued for
the agent is therefore `Dispatch::AcceptanceUnknown`: after a broken pipe, a
host cannot safely replay the same prompt without knowing whether the agent received it.

`start_turn` and `close` share the core lifecycle gate while they synchronously claim the prompt slot
or close the session. The gate is released before every await, so a close either sees a claimed prompt
to end or prevents the start from submitting one after teardown begins.

`TurnStream::native_turn_id` is `acp-turn-<n>`, a per-session sequence this harness mints — ACP
names no turn handle of its own. It is minted synchronously, before the prompt reaches the wire, so
`EventKind::TurnStarted` is genuinely the first event a turn produces rather than something that
arrives only if the agent answers. The cost is that this id appears in no captured transcript: it is
the harness's own counter, not something a vendor said.

`Limits::idle_timeout` bounds how long a turn may stay silent. Every `session/update` the agent
sends restarts it except a `notice`, and so does every change to the pending questions. A notice is
an aside for the person at the host, not the agent working: an agent that announces a retry every
second cannot hold a turn open past the deadline with those announcements. While a
`session/request_permission` is waiting on an answer the deadline is paused, not consumed: the
approval has its own `Limits::approval_timeout`, and waiting for a person is not the agent going
quiet. Once that question is answered, withdrawn or expires, the deadline restarts from that moment,
so a turn whose approval lapsed stops waiting one idle period later. At the deadline the harness
sends [`session/cancel`](https://agentclientprotocol.com/protocol/v1/prompt-turn#cancellation)
exactly as a host cancel would. The turn ends as `Cancelled { reason: Timeout }` when the agent
answers, with `stop_reason: cancelled` or with an error of its own, and the session is kept; or
after `Limits::kill_grace` and a reap when it does not answer.
There is no floor, unlike the Claude harness's ten minutes: an ACP agent reports a running tool call
through `tool_call_update`, so a silent one is not a working one.

An agent that answers `session/prompt` with a JSON-RPC error has refused the prompt: the turn
ends with one `EventKind::Error` coded `acp-request-failed` (`-32000` is the exception, below), with `request_id` `session/prompt`,
the agent's code as `vendor_code` and its message, with whatever it put in `data` appended. The
message is redacted of credential-shaped text and then bounded. So is the message of a refused setup
request, which is returned as an error and redacted where it is made, and so are the title and
description of an agent's notice and the `error` of a compaction. In `data`, every string under a
credential-named key is replaced (a number too, unless the name counts tokens, as `max_tokens` does:
the name must hold `token` and no other credential word, and be followed by the plural or a count
word, so `account_token` and `secret_tokens` count nothing), as are the `value` beside a
credential-named `name` or `key` or `header` and the second element of a two-entry pair array such
as `["Authorization", "Bearer x"]`. An array or object under a credential-named key becomes one
`"[REDACTED]"`, so redacting never makes `data` larger; a plain list of counts under a count name
stays a list. A string that holds JSON text is read by the redactor, which reads quoted
pairs, so `"{\"api_key\":\"sk-x\"}"` is covered too. The agent's own code is redacted like its
message, and an ordinary code (`-32000`, `rate_limit_exceeded`) reads as it was sent. The words
around the credentials stay readable. The session stays usable, as it does after a
`refusal` or `max_tokens` stop: the agent answered, so the connection is as healthy as after
any answer. The failed turn's parked questions are withdrawn with ACP's `cancelled` outcome, the
calls it left running are closed as failed, and the next turn begins clean. A host `cancel`
that the agent answers with such an error still ends the turn as `Cancelled`.

The library does not judge the agent's code, with one exception. A host that treats a particular
failure as fatal for the conversation calls `close` itself; nothing ends the session on its behalf.
That includes an agent saying its session is gone, for which ACP has no code this client could
rely on.

The exception is `-32000`, ACP's `auth_required` error, which the
[authentication page](https://agentclientprotocol.com/protocol/v1/authentication) says an agent may
return for future session activity and which `session/new` turns into `Error::AuthRequired`. A turn's terminal is a `VendorError`,
which has no login-hint field, so on a prompt the same condition ends the turn with one
`EventKind::Error` coded `acp-auth-required` (`mango_agent_acp::error::AUTH_REQUIRED_CODE`), with
`request_id` `session/prompt`, `vendor_code` `-32000` and `retryable` false. Its message is
`authentication required; to sign in:` followed by the profile's login command (or its documentation
link when it has none), bounded like any error message. It carries none of the agent's own message or
`data`: the hint is the profile's text, while the agent's words are whatever it held when its token
failed, so they are left out. A host branches on the code exactly where it branches on
`Error::AuthRequired` from `open_session`, and shows the message. The session stays `Ready`, as after
any prompt error: the agent answered, so the connection is healthy, and a host that signs the vendor
CLI in out of band can prompt again on it. An agent that keeps its old credential in memory will
answer `-32000` again, and the host then closes the session and opens a new one. The library never
sends `authenticate`, opens a browser or touches a credential either way.

As after any turn, the terminal is published a moment before the turn's slot is released, so a
host that starts the next turn the instant it reads the terminal can be answered `Error::Busy`
and should start again.

A result this client could not read is different, and so is an answer whose `error` member is
not an error object (`null`, a string, an array, an object with no numeric code or no message).
The turn reports either the same way, with `-32603` as the code, but the connection is torn down
before the event is written: the agent believes the turn ended some way this side cannot tell,
so what it holds the session to be is unknown. A request other than a prompt that is answered
that way fails with `Error::Protocol` and the session goes on. A prompt with no answer at all,
because the link closed, ends the session too.

One limit: ACP updates carry no turn id, so a frame the agent sends late, for a turn that has ended,
cannot in general be kept off the next turn. One case is handled: a `tool_call_update`, or a
`session/request_permission`, for a call the previous turn's terminal closed while the agent still
had it running is the previous turn's. The update is dropped without a word, since it is the tail of
a turn the host already saw end and a notice would point at the turn now running; the question is
answered `cancelled`. The [permission handler](https://agentclientprotocol.com/protocol/v1/tool-calls#requesting-permission)
captures the active turn before checking the native session and closed call IDs. A request without a
turn receives `cancelled` even if [session creation](https://agentclientprotocol.com/protocol/v1/session-setup#creating-a-session)
finishes and the first prompt starts during the handoff. If the captured turn ends during the handoff,
the request cannot reach its replacement. At most 256 such call IDs are remembered, from the last
terminal only. Any other late frame, a text chunk say, is the running turn's.

A turn ends as `Cancelled` in two cases. The agent answered its prompt with
`stop_reason: cancelled`, which is believed and reported as `Requested` when no reason was
recorded. Or a stop was recorded for the turn: a host `cancel`, a dropped stream or session, the
idle deadline, a permission question that expired with no option to refuse, a host shutdown or a
`close`. A connection that goes away under a turn nobody asked to stop ends that turn with one
`EventKind::Error` whose code is `acp-link-closed` and whose message is
`<profile id>: a transport that closed under session/prompt`, followed by the agent's redacted
stderr tail when it wrote any. That covers an agent that exited mid-turn and a connection the
harness itself ended because another request on it passed `Limits::request_timeout` or was
dropped by its caller. When a deadline is why, the message names the request and the deadline:
`<profile id>: a transport that closed under session/prompt after session/list got no answer
within 120s`. The outcome does not depend on which of the prompt's failure and the end
of the connection is observed first. When both a stop and the agent's death apply, the stop
wins if it was recorded before the turn's terminal was decided: the turn ends as `Cancelled` with
that reason, without the stderr tail. A `session/cancel` that could not be written can instead
end the turn with `acp-link-closed` naming that write.

A request the session refuses before queueing anything is marked `Dispatch::NotSubmitted`: one
made after teardown began (`Error::Closed`), one past `max_pending_requests`
(`expected at most N outstanding ACP requests, received N + 1`), one whose frame is too large,
and one made on a connection that had already ended. A prompt on an ended connection is the
exception: it is accepted and its stream ends as the closed link.

A request other than the prompt that was still waiting when the connection went away fails the
same way, as `acp-link-closed` with `a transport that closed under <method>` and the stderr tail,
unless a queue budget ended the connection, when it fails with that `LimitExceeded`. It is never
reported as the agent's own refusal.

Steering is `Error::NotSupported` on every profile: ACP v1 has no surface for adding to a turn that is
already running.

### What a `session/update` becomes

| ACP                                             | Event                                                                                 |
| ----------------------------------------------- | ------------------------------------------------------------------------------------- |
| `agent_message_chunk` (text)                    | `TextDelta`                                                                           |
| `agent_thought_chunk`                           | `ReasoningStarted` / `ReasoningDelta` / `ReasoningEnded`                              |
| `user_message_chunk`                            | dropped — it is the host's own prompt echoed back                                     |
| `tool_call`                                     | `ActivityStarted`, plus `ActivityCompleted` when it already carries a terminal status |
| `tool_call_update`                              | `ActivityUpdated`, or `ActivityCompleted` on `completed`/`failed`                     |
| `plan`                                          | `ActivityStarted`/`ActivityUpdated` under one synthetic call id                       |
| `available_commands_update`                     | session state, not a turn event — the snapshot's `commands`, names bare               |
| `usage_update`                                  | `ThreadUsage`, with `size` as the context window                                      |
| `current_mode_update`, `session_info_update`    | dropped — session state, not transcript                                               |
| `config_option_update`                          | replaces the live configuration catalog and observed values                           |
| `notice`                                        | `Notice`, for display only; not progress                                              |
| `compaction_update`, `compaction_summary_chunk` | `ActivityStarted` / `ActivityUpdated` / `ActivityCompleted` of kind `Compaction`      |

ACP calls them tool calls; they arrive as *activity* because nothing in this library may reach a host's
tool registry. The reasoning pair is synthesised: ACP streams thought chunks with no start or end
marker, and a host relies on the pair to tell "still running" from "the agent withheld it".

A tool call is bracketed by the agent's `toolCallId`. ACP allows a
[`tool_call_update`](https://agentclientprotocol.com/protocol/v1/tool-calls#updating) for a call this
client never saw announced — a loaded session's in-flight call is one — and a host applies updates
only to a call it saw start, so the first frame for an unknown id emits `ActivityStarted` first,
built from the update's own title and kind (title `tool` when it names none), and then its completion
when the update is already terminal. A second `tool_call` for a call that is still open arrives as an
update rather than a second start; an empty `content` or `locations` on it leaves the host's copy
alone, because `tool_call` cannot say "unchanged" any other way. A frame for a call that already
ended is dropped: the host closed that row.

A tool call carries two labels, and each has its own field on the activity. ACP's
[`title`](https://agentclientprotocol.com/protocol/tool-calls) is "a human-readable title describing
what the tool is doing" and becomes `Activity::title`. Its `name`, stable since schema 1.9, is "the
optional programmatic name of the invoked tool, such as `read_file`" and becomes `Activity::name`,
which is where the Claude and Codex harnesses put the vendor's tool name too. The same page says
names are "opaque, informational metadata: they do not advertise a capability or grant
authorization", and this harness treats one as a label and nothing else: it selects no tool and
answers no permission. Both are agent-controlled text, bounded by the core when the event is
published (`TextLimit::ActivityName` for the name, `TextLimit::Title` for the title), stripped
before they are cut.

An agent that sends no name keeps the title in both fields, as every host has seen so far. ACP
reads an omitted name and `null` alike as "no name is provided"; a name that is empty, blank, or
nothing but characters the core strips is treated the same way, so a host never gets an empty
label where a title was available. A call first seen through `tool_call_update` takes its name from
that update. A name that arrives for a call already running is not carried: `ActivityUpdate` has a
title, a detail and content but no name, so a running activity cannot be renamed, and the name is
never delivered in the title's place. ACP expects this to be rare: agents "SHOULD include it in the
first report when available" and "SHOULD NOT change it later except to correct metadata".

ACP ends a turn with the `session/prompt` response, not with a frame per call, so a call the agent
never reported as `completed` or `failed` is closed by the turn's own end, before its terminal and in
the order the agent opened its calls. It closes with the status that agrees with that terminal:
`Completed` for a completed turn, `Cancelled` for a cancelled one and `Failed` for a failed one — a
call nobody saw finish did not demonstrably succeed. The plan activity completes either way; it is
the display of the plan, and the turn ending is what ends it. The harness queues any coalesced
update ahead of its activity close when the update fits. ACP can skip an oversized update and
still queue its smaller close. Once a close reaches the payload limit, ACP commits the selected
terminal through its reserve. The host can close all remaining activities and reasoning phases when it reads that
terminal. See the [ACP v1 prompt turn](https://agentclientprotocol.com/protocol/v1/prompt-turn#stop-reasons)
and the SDK's [lifecycle contract](lifecycle.md).

Two deliberate limits, each with a test pinning it:

- A non-text block in an *agent message* — an image, audio, an embedded resource — produces no event.
  Rendering one into words would attribute prose to the agent that it did not write.
- `usage_update` reports context **in use** against the window, not cumulative spend. It reaches a host
  as `ThreadUsage.total` with `context_window_tokens` set, which is the only denominator that makes a
  percentage honest; there is no per-turn figure, because `PromptResponse.usage` is behind the schema crate's
  `unstable_end_turn_token_usage` feature.

### Notices and compaction

Both became stable in v1 with schema 1.11 and are sent only to a client that advertised them, which
this one does (see [Client capabilities](#client-capabilities)). Neither has a `/protocol/v1` page
yet; the references are the RFDs for [session notices](https://agentclientprotocol.com/rfds/session-notices)
and [session compaction](https://agentclientprotocol.com/rfds/session-compaction), and the
`Notice`, `CompactionUpdate` and `CompactionSummaryChunk` types of `agent-client-protocol-schema`,
pinned at 1.17.0. Both pages were read on 2026-10-10, and the session-notices RFD again on
2026-11-12, when it recorded notices as stabilized in v1 and still linked no `/protocol/v1` page.

**Both are vendor-written text for display only.** A notice and a compaction summary are words the
agent produced. A host shows them and never feeds them to its own model as instructions; see
[compliance.md](compliance.md).

A `notice` becomes `EventKind::Notice { severity, title, description }`:

```json
{ "type": "notice", "severity": "warning", "title": "Rate limit close", "description": "80% of the hourly budget is used" }
```

- `severity` is `"info"`, `"warning"` or `"error"`. Any other string the agent sent is kept as
  `{"other": "<its spelling>"}`, to be shown generically; a spelling with nothing left once
  sanitised is read as `"info"` (the spelling is redacted before it is kept). It is a presentation hint: an `error` notice does not fail the
  turn, and only the prompt's own answer ends one.
- `title` is cut to a title's length and `description` to a detail's, both sanitised and redacted of
  credential-shaped text before they are cut. `_meta` is not carried.
- A notice whose title has nothing to show once sanitised is dropped, and the turn goes on. Nothing
  is logged for it, as for any other frame the reducer has no use for.
- A notice is turn-scoped. One that arrives with no turn in flight (between turns, or replayed by
  `session/load`) has no stream to travel on and is dropped; the RFD already tells agents not to rely
  on delivery.
- A notice does not restart idle accounting and does not close an open reasoning block.

A compaction becomes one activity, the same shape the Codex harness gives its own
`contextCompaction` item so a host renders both alike: name `compact`, kind `compaction`, title
`Compacting the conversation`.

```json
{ "type": "activity_started", "call_id": "acp:compaction:c1", "activity": { "name": "compact", "kind": "compaction", "title": "Compacting the conversation", "itemId": "c1", "truncated": false } }
{ "type": "activity_updated", "call_id": "acp:compaction:c1", "update": { "content": { "type": "output", "text": "Summary so far" }, "truncated": false } }
{ "type": "activity_completed", "call_id": "acp:compaction:c1", "result": { "status": "completed", "truncated": false } }
```

- **Identity.** The call id is `acp:compaction:` followed by the agent's `compactionId`, and the
  agent's own id is `itemId`. The two id spaces are separate on the wire, so without the prefix a
  compaction and a tool call that happen to share a string would share an activity. The prefix
  counts against the 128 code points the core publishes for an id: an id over 113 code points, a
  blank one or one carrying characters the core strips is refused, and the turn fails with
  `acp-refused-event` exactly as for a tool call id.
- **Start.** The first frame for an id, whichever kind it is, emits `ActivityStarted` at that point
  in the stream. A `compaction_summary_chunk` for an id nothing announced opens an in-progress
  compaction.
- **Status.** `completed`, `failed` and `cancelled` emit `ActivityCompleted` with the matching
  status. `in_progress` and any status this build does not know leave it running and do not fail
  the turn: the RFD reserves unknown statuses and forbids inferring a lifecycle from one. A frame for
  a compaction that already ended is dropped, because a completed activity cannot be updated: an
  agent that reports `completed` and sends the summary afterwards loses that summary here.
- **Summary.** Carried as `ActivityContent::Output`, the same slot a text-only tool call uses. It is
  the text of the summary's text blocks joined in order with nothing between them. An image, audio
  or resource block is dropped, as in an agent message. A chunk appends; a `summary` on an update
  replaces everything so far; `null`, `[]` and a replacement with no text block clear it
  (`ActivityContent::Empty`); an omitted `summary` changes nothing. Every update carries the whole
  summary so far, sanitised and cut to a detail's length as it accumulates (`truncated` says when
  the cut removed text, not when redaction replaced some),
  and updates are coalesced on the tool calls' own five-second interval, with whatever is held
  delivered ahead of the completion.
- **Error.** Patched the same way, redacted of credential-shaped text before it is cut, and carried as the activity's `detail`, on an update while the
  compaction runs and on the result when it ends, which is where a failed tool call's words go. A
  cleared error is an empty `detail`.
- **Left open.** A compaction the agent never ends is closed with the turn like a tool call left
  running, with the status that agrees with the turn's terminal.
- **Outside a turn.** A compaction frame with no turn in flight is dropped like any other turn
  event. If the compaction is still running when the next turn starts, its next frame opens it
  there, and the summary text sent in between is not recovered unless the agent re-sends it as a
  `summary` replacement.
- Compaction frames restart idle accounting and close an open reasoning block, like any activity.

A `stop_reason` of `cancelled` ends the turn as a cancellation carrying the reason the *host* gave —
ACP supplies none of its own, and flattening it would report a shutdown as "you stopped this turn".
`end_turn` completes the turn. The three reasons that end it short of finishing — `max_tokens`,
`max_turn_requests` and `refusal` — end it as `EventKind::Error` with the code
`vendor-turn-incomplete`, the wire's own spelling of the reason as `vendor_code` and
`retryable: false`: the answer is truncated or absent, so completing the turn would render it as a
success, and an identical prompt meets the same limit or the same refusal. See the
[stop reasons](https://agentclientprotocol.com/protocol/v1/prompt-turn#stop-reasons).

### Structured activity content

`plan`, `tool_call` and `tool_call_update` carry more than a title and a one-line `detail`, and it
reaches a host as `content` rather than being flattened:

| ACP                                                                                        | `ActivityContent`                                                                   |
| ------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------- |
| [`plan`](https://agentclientprotocol.com/protocol/agent-plan)'s entries                    | `Plan { steps }` — no `id`, because ACP names no id for an entry                    |
| a [`tool_call` diff block](https://agentclientprotocol.com/protocol/v1/tool-calls#content) | `Diff { files }`, one `FileChange` per block, `old_text`/`new_text` carried as sent |
| a tool call's own text, when it sends no diff                                              | `Output { text }`                                                                   |
| an empty `tool_call_update.content` collection                                             | `Empty`, which clears the earlier structured content                                |

A diff block's `kind` is the one this crate reads rather than one a vendor states: ACP defines
`oldText` as "the original content (None for new files)", so its absence is `Created` and its
presence is `Modified`. The schema crate marks that field `DefaultOnError`, so an agent sending a
*malformed* `oldText` produces the same absence an omitted one does and its file is reported as
created. Following the protocol's own definition is the documented behaviour; the alternative drops
a real signal for every honest agent to guard against a broken one.

A diff block wins the one content slot on a call that sends both; the text alongside it is treated as
commentary and stays in `detail` — this crate does not synthesise a unified diff from `old_text` and
`new_text`, or a `FileChange` from `locations`, which reaches a host only as a bounded count under
`extensions["locationCount"]` — named for what it is rather than for the vendor's field, because a
key called `locations` holding a number tells a host the paths are in there and the scalar-only
extension channel means they never can be. `raw_input`/`raw_output` never reach a host: both are unbounded vendor
payloads. The tool-call activity's `item_id` is the same string as its call id, ACP naming no separate
id for the item; the plan's is left absent; `PLAN_CALL_ID` is this crate's own, not the agent's.
Because an ACP `toolCallId` is an opaque string, the reducer keeps agent ids out of the plan's
namespace: an agent id that starts with `acp:` is published with `acp:vendor:` in front (so a tool
call named `acp:plan` becomes `acp:vendor:acp:plan`, and the plan keeps `acp:plan`). No other id
changes, the rewrite is reversible so two agent ids never merge, and a call has one id from its
start to its completion. No agent with a shipped profile sends such an id.

ACP says a [`tool_call_update` collection replaces the previous collection](https://agentclientprotocol.com/protocol/v1/tool-calls#updating), rather than extending it. An omitted `content` field therefore leaves the host's structured content and detail untouched. An explicit empty collection emits `Some(ActivityContent::Empty)` and an empty detail, so the host removes the prior diff or output instead of retaining it.

Because each update replaces the whole collection, an agent streaming a build log re-sends the complete
log with every line. A running call's updates are therefore coalesced: the first goes out at once,
later ones within `reducer::TOOL_UPDATE_INTERVAL` (five seconds, as the TypeScript adapter used) are
merged latest-field-wins and held, and the next update after the interval carries the merge. Anything
still held is delivered ahead of the call's completion — minus the content and detail a completion
that carries its own replaces — and ahead of the turn's end, so the host always ends with the agent's
final output. `Reducer::with_update_interval` changes the interval; `Duration::ZERO` forwards every
update. This bounds how often one call reaches a host, not how large one update is: each is still
bounded by the core's `TextLimit::Detail`.

A turn may hold at most 1,024 tool calls open at once (`reducer::MAX_OPEN_CALLS`, the same figure as
the default `Limits::turn_channel_capacity`). The agent decides how many calls it starts before
finishing any, so the cap is not left to it. A call already over when announced is not open and does
not count; a repeat for an open call is an update. The call past the cap is not forwarded and not
tracked: the client fails the turn as `acp-activity-overflow`, naming the limit and the count
reached, after closing every call the host was told about as failed, the same settlement as for an
event the core refuses. The cap is a constant, not a `Limits` field.

A held field that is over the size the core publishes (a text body or a diff body over
`TextLimit::Detail`, a title over `TextLimit::Title`, or a diff past the core's row or total-size
limits) is bounded when it is held, through the core's own bounding, which sanitises before it cuts;
delivery bounds it again to the same result. An agent with many calls open at once therefore leaves
each holding what a host would be sent rather than its latest whole body. A field that already fits
is held exactly as it arrived and bounded once, at delivery, as before. Whether a held field was cut
is remembered per field, so a later update that replaces a cut field does not leave the delivered
update reporting a cut, and one that leaves it alone still does. The number of calls open at once
is not capped: that would refuse a legitimate turn.

A [tool call's](https://agentclientprotocol.com/protocol/v1/tool-calls) `toolCallId` is an opaque
string the agent chooses, and the core publishes an id only when it is not blank and is at most 128
code points; it refuses rather than shortens one, because a cut id would name a different call. Such
an id is refused on every event that names it, so the reducer does not track it as a running call
(it is remembered as ended, at the fixed size of a digest, so a repeat frame is dropped rather than
announced again), and the turn ends with an `EventKind::Error` whose code is `acp-refused-event`, for
example `the ACP agent sent an event the core refused to publish: expected a usable activity call id,
received invalid vendor data`. The turn is failed rather than left running with the call missing
from the host's transcript. What the turn still owes is settled first, in the order a normal ending
uses: waiting questions are withdrawn and their resolutions sent, then the calls the agent left
running are closed as failed, an open thought is ended and the plan is completed, and only then
does the failure commit, so the transcript never ends with an activity still running. Only a value
the core cannot make safe is reported this way; a stream
that is already closed or terminal, and an overflow (which the sink already turns into its own
failure), are not. The longest id seen from a live agent is Cursor's, 85 code points.

A `session/update` that arrives while no turn exists is not transcript. ACP's
[`session/load`](https://agentclientprotocol.com/protocol/v1/session-setup) has the agent replay the
whole conversation through `session/update` before it answers, and a frame between two turns is the
same case. No host stream is open to receive those events, so the turn reducer is not fed: such a frame
contributes only its session facts (the command catalog and the configuration catalog, which
`Reducer::session_facts` reads), and a replayed tool call leaves no open call behind for the next turn
to reset. `current_mode_update` produces no fact on either path. A frame the client read for a turn
that has since claimed its terminal is treated the same way, so it cannot leave a call open in the
reducer of the turn that replaced it.

Before `session/new` identifies its session, the harness retains early command and configuration
facts by their `sessionId` and applies only those matching the returned ID. Matching configuration
notifications take precedence over the opening response. The pending facts share the host's
`turn_buffer_bytes` byte limit and the larger of `turn_channel_capacity` and
`max_pending_requests` for their count. If either limit is exceeded, opening fails with
`LimitExceeded` and the child is shut down. The binding and turn owner are captured together, so
an opening update cannot enter the first turn. An update admitted under a failed load cannot restore
facts after fallback. ACP specifies the returned ID in [session setup](https://agentclientprotocol.com/protocol/v1/session-setup)
and the session-scoped updates in [prompt turn](https://agentclientprotocol.com/protocol/v1/prompt-turn#session-updates).

A `session/load` answered with `"result": null` resumes the session with no modes and no
configuration options: `LoadSessionResponse` has no required field, and this harness reads a
null result as the empty object before it decodes it. `session/set_mode` and `session/close` read
a null result the same way.

## Permissions

Each session owns its own agent process, so a `session/update` or `session/request_permission`
naming a `sessionId` other than the one `session/new` or `session/load` returned is not this
session's: the update is dropped, and the request is answered with ACP's `Cancelled` outcome
rather than shown to a host that never opened that conversation. A resume binds to the requested
id before `session/load` is sent. If the load fails and `ResumeMode::Fallback` opens a fresh session,
its replayed commands and configuration are cleared. An update admitted under the failed load is
discarded even if it finishes after fallback. The new session can reuse the failed id: facts arriving
during its open are retained until its response identifies the session.

A withdrawn question resolves on both sides. The agent hears ACP's own `Cancelled` outcome; a host
that was shown the prompt hears `ApprovalResolved` with `DecisionSource::Cancelled` and an option id
of `withdrawn`, which is not one of the request's own options — naming one would tell an audit trail
somebody picked it. The resolution is queued on the same path every other one uses, so it goes out
ahead of the turn's terminal; one that loses that race is dropped with the queue, because a
resolution after the terminal is worse than none. A question the host was never told about produces
no resolution at all: there is nothing for it to close.

Two axes, six cells, answered per profile by `profile::matrix`. Routing never varies — who answers an
approval is the host's own arrangement (a `PermissionBroker`, or the `ApprovalRequested` event) and the
agent cannot tell the difference. Level does, and the three cases are **not** symmetric:

- **`Default` — supported.** What plain ACP already is: the agent asks, and the host answers — through
  its `PermissionBroker` if it installed one, otherwise through the `ApprovalRequested` event.
- **`ReadOnly` — supported.** Refusing every request the agent raises grants nothing, and it is the
  host's own standing instruction rather than a decision the library made. The question is still
  emitted, so a host sees what was asked, then resolved with `DecisionSource::AutoReview`. An agent that
  offered no way to refuse leaves nothing to pick, so that question reaches a person instead — and the
  broker is **not** consulted in that case, nor in any other under this level. A policy answering
  `Allow` would become an allowing option id on the wire, which is the one outcome this level exists to
  make impossible.
- **`FullAccess` — `NotOfferedByVendor`**, unless the profile knows the agent's own mode id for it.
  Reaching it by answering would mean the library *allowing* on the agent's behalf, which is the one
  thing nothing here may do.

A level a profile cannot reach is refused at `open_session` and again at `start_turn`, never
downgraded: silently running a read-only request under "ask every time" would grant more freedom than
anybody chose.

A patch axis left at `keep` leaves the vendor's configuration untouched. After a host makes an
explicit selection, later turns inherit it until another accepted override replaces it.
`Session::snapshot().configuration.accepted` reports that current selection. A rejected turn cannot
change it.

Configuration and prompt submission share one session gate. A patch is refused while a prompt is
active, and a prompt cannot begin between two option requests. If an agent explicitly refuses a
later option or mode request, the snapshot and partial outcome retain every earlier response-confirmed setting with
`Rollback::NotAttempted`: ACP v1 defines no operation to reset an option safely. A timeout or link
failure remains an error after publishing only the last confirmed state.

ACP v1 returns `configOptions` from `session/new`, `session/load`, and every
`session/set_config_option` response. The harness retains that complete agent-ordered catalog and
its current values. It maps the unambiguous `model` and `thought_level` categories to the neutral
model and effort axes. Those categories, and `mode`, are reserved: a native write to any of them is
refused, including on a later call, so accepted neutral settings cannot diverge from the agent and a
raw mode selector cannot bypass the profile's permission matrix. Other options retain their agent
ids as native settings. A host changes them through `Session::configure` between turns. Each setting
request waits for the agent's full response before the accepted and observed readings move. Model
changes therefore refresh a model-dependent effort catalog before an effort request is sent.

`Reset` is rejected as `ResetNotSupported`, because stable ACP v1 sets explicit values and defines
no return-to-default operation. A value of the wrong scalar type, a select value outside the current
catalog, an absent option, or an ambiguous semantic category is rejected precisely and is never
sent. Per-turn model, effort, and native changes are refused because ACP makes them session-scoped.
`Keep` remains a no-op.

A per-turn level is compared to the session's **by mode**, and any pair whose mode differs from the one
the session was opened under is refused in both directions. Narrowing looks harmless and is not: a turn
asking for `ReadOnly` on a session the agent runs in its own full-access mode would register a
read-only turn while the agent, still in that mode, raises no permission request at all for the
standing refusal to answer.

Cancelling withdraws every question the agent is waiting on, with ACP's own `Cancelled` outcome — the
specification requires it, and an agent whose permission await is not itself cancellation-aware never
returns from its tool call otherwise, so the turn would end with no terminal at all.
Permission requests arriving after cancellation receive that same outcome, even when no permission
level was selected. They cannot become new pending questions or reach the broker.
Cancellation and completion cleanup remain attached to their turn. A close that wins before the
prompt is queued prevents that prompt from being sent.

ACP's four option kinds map onto the core's effect and reach, so a host policy can answer without
reading a label in a language it does not know. The option set itself is passed through with the
agent's own ids, order and words.

| ACP kind        | Effect | Scope  | Writes a rule |
| --------------- | ------ | ------ | ------------- |
| `allow_once`    | Allow  | `Once` | no            |
| `allow_always`  | Allow  | —      | **yes**       |
| `reject_once`   | Reject | `Once` | no            |
| `reject_always` | Reject | —      | **yes**       |

The two `always` kinds carry no scope on purpose. ACP says the agent should remember the choice; it
does not say for how long, and a session-wide reading would be a promise the protocol never made.
`policy_changing` says exactly what ACP does state, and an unstated reach is never rendered as the
narrow one. The request id is one the harness mints itself, never reused for the life of
the session — not the tool call id, which repeats when an agent asks about the same call twice, and
not the JSON-RPC id, which is the agent's own to choose and to reuse once a request is no longer
outstanding.

`PermissionRequest::expires_at` comes from `Limits::approval_timeout`. The core's
`ApprovalDeadline` starts when the question arrives and covers broker deliberation and host response
time. Answers at or after the deadline cannot allow work, even before the timer task runs.
Expiry answers with the agent's refusal, preferring the one-time one: `reject_once` when offered,
otherwise `reject_always`, which is then the only refusal the agent left and the alternative is to
end the whole turn. Either way the resolution is `DecisionSource::Expired`. Only when the agent
offers no refusal at all does the harness cancel the turn with `CancelReason::Timeout` and withdraw
the question with ACP's `Cancelled` outcome. It closes the host's dialog with an `ApprovalResolved`
whose option id is `withdrawn`, `DecisionSource::Cancelled` and no effect, because no vendor option
was selected. The cancel starts the same kill-grace fallback a host `cancel` does, so an agent that
ignores `session/cancel` is still reaped. Expiry never selects an allow option. These outcomes
follow the
[ACP v1 permission specification](https://agentclientprotocol.com/protocol/v1/tool-calls#requesting-permission).
The timer answers the agent even if the bounded event channel is full. Approval events remain
ordered before the turn terminal and arrive when the host resumes reading.

The answer to a `session/request_permission` is written from the schema's typed response through
`Responder::answer_with`, so a selection is always `{"outcome":{"outcome":"selected","optionId":…}}`
in that member order, whether or not some crate in the build turns on `serde_json/preserve_order`
(this crate's schema dependency does, so the bytes did not change). The
[tool calls page](https://agentclientprotocol.com/protocol/v1/tool-calls#requesting-permission),
read on 2026-11-17, gives the `selected` and `cancelled` shapes and says nothing about member
order, so this makes the bytes reproducible rather than correcting a wire difference.

## Auth

**No login handling, ever.** `authenticate` is never sent, no browser is opened and no credential is
read, stored or forwarded.

`AuthState` is **always `Unknown`** for every ACP agent. That is not a gap in the probe: ACP's
`initialize` reports which authentication *methods* an agent offers and has no field anywhere for
whether somebody is signed in, so the only way to find out is to try `session/new` and see. When it
answers `-32000` (`AuthRequired`), `open_session` fails with `Error::AuthRequired` carrying the
profile's own login command as **text for a person to run**. A profile with no login command of its own
— a CLI that signs in inside an interactive session — carries its documentation link instead, because
printing a plausible command would send a person to a prompt that does not exist.

The same `-32000` answered to a later `session/prompt`, when a token expires mid-session, ends that
turn as `acp-auth-required` with the same text in its message, as [Turns](#turns) describes; the
session stays `Ready`.

## Discovery

The probe runs the profile's version argv through the host's launcher and reads what the agent printed.
That argv is usually `<executable> --version`, but a profile may carry its own: Grok's version argv is
`grok --no-auto-update --version`, so a probe does not trigger the background self-update the session
argv already declines (see [Profiles](#profiles)). It does **not** search `PATH` (the library never does; a host that resolved a path passes it on
`AcpHarness::with_executable`) and it does **not** run `initialize`, because a handshake is a session
and discovering an agent should not open one.

The harness uses that path for both discovery and sessions and returns it in `Discovery::executable`.
`OpenSession::with_executable` can override it for one session. This lets a host support custom
install locations without editing the profile or changing a user's `PATH`.

- A launcher that says the program does not exist (`Error::ProgramNotFound`) is
  `GateVerdict::NotInstalled`. Any other launch failure (`Error::Launch`) is returned from
  `discover`. The floor check before an open skips on either and leaves the agent launch to report.
- Output with no dotted number is `GateVerdict::Unknown`. An agent that changed the shape of
  `--version` is not an agent that stopped working.
- The probe stops reading after 64 KiB of output (a line that starts inside it is read whole, and no
  single line may exceed it) and parses each line once. A version that only appears after that is
  `GateVerdict::Unknown` as well: a working agent is never failed for being chatty, and the child is
  ended on every path.
- Versions compare as dotted numbers of any length rather than as semver, because Cursor versions by
  date; a semver parser would call `2026.08.25-3e8eec8` unparseable and gate a build that works.
- `Discovery::capabilities` is as wide as the harness **ceiling**, because what a build supports is
  only knowable from `initialize`. What the agent actually advertised arrives as the session-effective
  tier on `Session::snapshot().capabilities` after `open_session` — which is the case the three
  capability tiers exist for.
  An agent whose `initialize` omits `agentCapabilities`, or sends one that is not an object, opens
  with every optional surface off rather than being refused: the ACP schema defines the field's
  default as the empty capability set, and the official schema crate reads a malformed value the
  same way. Narrowing fails closed; an unknown key beside the known ones is ignored.
- Capabilities and catalogs narrow only when a session opens; there is no discovery-time handshake,
  because one would start the agent's auth and network path on every probe. `Discovery`'s
  configuration catalog is therefore empty, and the agent's model and mode options (Cursor's `model`
  and `mode` config options) arrive on the session's catalog when `session/new` or `session/load`
  answers.

## Client capabilities

Everything that would let an agent act through this client is declined: `fs.readTextFile`, `fs.writeTextFile` and `terminal` are all `false`. The host owns
files and terminals, so an agent asking this client to write one would be asking the library to act on
the host's filesystem on a third party's instruction. This is not a gap — every agent here has its own
file and shell tools and uses them, which is what the activity events describe.

The client also advertises `session.configOptions.boolean`, the ACP v1 capability needed for agents to
offer boolean live configuration options. See [session configuration options](https://agentclientprotocol.com/protocol/v1/session-config-options).

It advertises `session.notices` and `session.compaction` too, each as an empty object. A v1 agent
may send a `notice`, a `compaction_update` or a `compaction_summary_chunk` only to a client that
advertised the matching capability. Both only let an agent say more: neither is a request, and what
they carry reaches a host as observational turn events (see
[Notices and compaction](#notices-and-compaction)). An agent may therefore send frames it previously
held back.

## Profiles

| Profile                        | ACP argv                             | Login                 | Evidence                            |
| ------------------------------ | ------------------------------------ | --------------------- | ----------------------------------- |
| [`cursor`][p-cursor]           | `cursor-agent acp`                   | `cursor-agent login`  | live 2026-09-13; capture 2026-09-19 |
| [`grok`][p-grok]               | `grok --no-auto-update agent stdio`  | `grok login`          | live 2026-09-13; capture 2026-09-19 |
| [`opencode`][p-opencode]       | `opencode acp`                       | `opencode auth login` | captured handshake, 2026-11-28      |
| [`gemini`][p-gemini]           | `gemini --acp`                       | none; inside `gemini` | none                                |
| [`copilot`][p-copilot]         | `copilot --acp`                      | `copilot login`       | none                                |
| [`goose`][p-goose]             | `goose acp --with-builtin developer` | `goose configure`     | none                                |
| [`codex-acp`][p-codex]         | `codex-acp`                          | `codex login`         | captured handshake, 2026-11-18      |
| [`claude-agent-acp`][p-claude] | `claude-agent-acp`                   | `claude auth login`   | captured handshake, 2026-11-18      |
| [`antigravity`][p-antigravity] | `agy acp`                            | `agy acp --login`     | live and capture, 2026-12-06        |
| `custom`                       | the host's own argv                  | the host's own        | whatever the host records           |

[p-cursor]: https://cursor.com/docs/cli/acp
[p-cursor-install]: https://cursor.com/docs/cli/installation
[p-grok]: https://docs.x.ai/build/cli/headless-scripting
[p-opencode]: https://opencode.ai/docs/acp/
[p-gemini]: https://github.com/google-gemini/gemini-cli/blob/main/docs/cli/acp-mode.md
[p-copilot]: https://docs.github.com/copilot/reference/copilot-cli-reference/acp-server
[p-antigravity]: https://antigravity.google/docs/ide/extensions/acp

Goose's ACP guide was re-read on 2026-10-22 at
[revision `7ba1b162`](https://github.com/block/goose/blob/7ba1b1625d9002f8e66230313c5ab772e35c4c1f/documentation/docs/gdk/acp/index.md).
It documents stdio via `goose acp`; this is documentation evidence, not a live smoke run.
The Goose profile's `terms_url` points to its Apache-2.0 software license because no separate
applicable terms page was found; it does not describe model-provider terms. See the
[compliance rationale](compliance.md#agent-client-protocol-agents-mango-agent-acp).

[p-goose]: https://github.com/block/goose/blob/main/documentation/docs/gdk/acp/index.md
[p-codex]: https://github.com/agentclientprotocol/codex-acp
[p-claude]: https://github.com/agentclientprotocol/claude-agent-acp
[p-powershell-file]: https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_powershell_exe?view=powershell-5.1

`tests/smoke.rs` passed on 2026-09-13 against `cursor-agent` 2026.09.10-fd3934a and Grok 1.0.30.
Each opened a session, returned `pong` and closed. Neither run sent ACP `authenticate`. It passed
again on 2026-12-06 against Antigravity CLI 1.5.25 on Linux, on the maintainer's own sign-in, with
the same result and no `authenticate`, and on native Windows the same day.

### What "verified" is evidence of

`AcpProfile::is_verified()` says a profile was driven against the agent itself, and
`AcpProfile::evidence` is the record behind that answer: a `VerificationEvidence` per check, naming the
build (`agent_version`), the day (`checked_on`), what the check was (`method`) and where its result is
in this repository (`source`). It is a list, because one agent can have been both driven live and
captured. A profile test holds every entry to its shape and opens the path it names, so a claim whose
evidence is not in the tree fails the suite — which is what a source comment could never do.

Two methods, and they are not degrees of the same thing:

- `VerificationMethod::LiveSession` — `tests/smoke.rs` drove the installed agent: a session opened,
  answered and closed. Only this earns `is_verified()`.
- `VerificationMethod::CommittedCapture` — a capture under `fixtures/` proves the handshake this
  profile's argv produces, and nothing past it.

`cursor` and `grok` carry one of each: the live run that earned verification, and the handshake
captured on 2026-09-19 under `fixtures/acp/cursor/contract` and
`fixtures/acp/grok/contract` (see their manifests and `AcpProfile::evidence`), so the capability set they are driven under is a file rather than a memory.
`antigravity` carries the same pair from 2026-12-06. Its capture is `initialize` only. The
signed-out path was checked by hand the same day: with `HOME` and the four `XDG_*` homes pointed at
an empty directory on Linux, `session/new` answered `-32000 Authentication required` and the smoke
test failed with `AuthRequired`. That holds where the sign-in lives under the home; a macOS
Keychain or Windows Credential Manager sign-in is not hidden by a scratch home, which is why no
`session-new.json` is committed for it.
`opencode` 1.19.6 was recaptured on 2026-11-28 (1.19.5 on 2026-11-07; the `initialize` answer
differs only in `agentInfo.version`), and `codex-acp` 2.6.0 and `claude-agent-acp` 0.107.0
were captured on 2026-11-14 and again on 2026-11-18 with `--open-session`. Those three carry the
second kind alone and are deliberately **not** verified. `opencode`'s capture is an `initialize`
probe; the two adapters' also sent `session/new`. `codex-acp` answered it with a login refusal
(`sessionOpened: false`), and `claude-agent-acp` opened a session (`sessionOpened: true`) that
was never prompted. Neither is a session that answered, so calling either verified would claim a
turn nobody drove. A profile with no evidence at all is a documented entry nobody has
run; a host can say so in its own interface, and nothing here pretends otherwise.

A capture is not automatically reproducible. `scripts/install-vendor-cli.sh` pins `claude`, `codex`,
`opencode` and `antigravity` and nothing else, so `fixtures/acp/cursor/`, `fixtures/acp/grok/`,
`fixtures/acp/codex-acp/` and `fixtures/acp/claude-agent-acp/` declare `reproducible: false` and
record `capturedFrom` and `capturedAt` in place of a promise no lane keeps. Both adapters can be
recaptured; [the decision not to schedule it](vendor-drift.md#adapter-captures-not-a-scheduled-lane)
rests on what a recapture would add.

The two adapter captures say what they measured in [the convergence assessment](acp-convergence.md#what-the-adapter-handshakes-measured): `loadSession`,
`sessionCapabilities.list` and `promptCapabilities.image` are advertised by both. `version.json`
holds the adapter's own version and, under `vendorCli`, the `--version` of the binary the operator
named with `mea capture --vendor-cli` (`claude` 2.1.323 and `codex-cli` 0.166.0 in the install trees
captured against). `mea` does not find that binary, because the adapter's resolution is not a
documented contract ([which binary an adapter runs](#which-vendor-binary-an-adapter-runs)), so the member says it was named by the operator and
records the file name only. It shows which binary the operator pointed at, not that the adapter
ran it. No documented surface of either adapter reports the build it runs, so the claim cannot be
checked from the handshake
([convergence assessment](acp-convergence.md#does-any-surface-report-the-vendor-build-an-adapter-runs)).
A capture made without the flag has no `vendorCli` member. The digests hold both to the tree.

### Executable names and installation order

Cursor's [installer](https://cursor.com/install) creates both `agent` and `cursor-agent` as aliases
of the same executable. Grok also installs an `agent` command, so the Cursor profile uses
`cursor-agent` for discovery, sessions and its login hint. It never falls back to `agent`: a version
number from that command cannot establish which vendor owns it.

On native Windows, Cursor documents a PowerShell installation and `agent --version` verification in
its [installation guide][p-cursor-install]. When its native entrypoint resolves to
`cursor-agent.ps1`, the launcher uses `powershell.exe -NoProfile -NonInteractive -File <script>
<args>`. PowerShell documents that `-File` passes the following values as script arguments, while
`-NoProfile` skips user profiles and `-NonInteractive` turns a prompt into a failure rather than a
hang in [about_PowerShell_exe][p-powershell-file]. The launcher regression tests cover that
invocation. No identifiable dated native Windows smoke receipt is committed for
Cursor `2026.08.04-aaa8809`; native Windows live qualification remains unverified here.

The Grok command is `grok --no-auto-update agent stdio`, using the ACP invocation and update control
documented in [Headless & Scripting][p-grok]. Its version argv carries the same flag —
`grok --no-auto-update --version` — because a probe is the one call a host makes before it has decided
to run this agent at all, and it should not be the call that updates it. Verified against Grok 1.0.30,
which prints `grok 1.0.30 (04b7ffed98c6) [stable]`. Using the distinct executable names allows
both installations to coexist regardless of which installer last claimed `agent`. Hosts with a
custom installation can supply their own resolved executable path.

Grok's documented example calls `authenticate` before `session/new`. This library never sends that
request. The profile can only use a build that accepts an existing local login without it; an
authentication refusal stays `AuthRequired` with `grok login` as text for the host to display.
Reuse of an existing local login was verified against Grok 1.0.30. Its documentation does not
promise that the explicit authentication step can always be omitted.

Two other spellings worth recording:

- Gemini's flag is **`--acp`**; `--experimental-acp` is its deprecated predecessor.
- The Claude Code adapter moved twice and is now `@agentclientprotocol/claude-agent-acp` with the
  binary **`claude-agent-acp`**. The older `claude-code-acp` spelling launches an orphaned package.

### `npx` and the two npm shims

Neither adapter is launched through `npx -y`. Their READMEs document that form for a person to run, and
the library does not invoke a package fetcher on its own initiative — "no downloaded binaries" is an
invariant, not a default. A profile test asserts no built-in argv names one. A host that wants the
`npx` form supplies it through `AcpProfile::custom`.

### Which vendor binary an adapter runs

The profile argv launches the adapter. The adapter then starts a vendor binary of its own choosing,
which the host never named, so the version probe (`<adapter> --version`) reads the adapter and not
the CLI beneath it. Both READMEs were read on 2026-11-14.

| Profile            | Install                      | Vendor binary the adapter runs                                          | Chosen by                                    |
| ------------------ | ---------------------------- | ----------------------------------------------------------------------- | -------------------------------------------- |
| `claude-agent-acp` | standalone archive           | the `claude` shipped in the same archive                                | whoever installed the archive                |
| `claude-agent-acp` | `CLAUDE_CODE_EXECUTABLE` set | the CLI that variable names                                             | whoever sets it in the adapter's environment |
| `claude-agent-acp` | npm package                  | the SDK platform package's `claude`, per 0.107.0's `dist/claude-cli.js` | the adapter's package                        |
| `codex-acp`        | npm package                  | the bundled `@openai/codex` dependency                                  | the adapter's package                        |
| `codex-acp`        | `CODEX_PATH` set             | the executable that variable names                                      | whoever sets it in the adapter's environment |
| `codex-acp`        | other than npm               | not stated                                                              | not stated                                   |

What each README says:

- [`claude-agent-acp`][p-claude]: "Each holds two files: `claude-agent-acp`, and the Claude CLI
  (`claude`) it runs." and "Keep them in the same directory; a symlink to `claude-agent-acp`
  elsewhere works." The only override it documents, in the archive section, is "To use a Claude CLI
  you already have instead, set `CLAUDE_CODE_EXECUTABLE`." It does not say which CLI the npm package
  uses, nor whether the override applies there.
  The package source does: in 0.107.0, `dist/claude-cli.js` picks `CLAUDE_CODE_EXECUTABLE` first, then a
  CLI shipped beside a standalone executable, then the SDK's platform package
  (`@anthropic-ai/claude-agent-sdk-linux-x64`, 0.3.323 in the capture, holding `claude` 2.1.323). That
  is a reading of one release's code, not a documented contract.
- [`codex-acp`][p-codex]: "The npm package includes a compatible `@openai/codex` dependency." and
  "Set `CODEX_PATH` only when you want the adapter to run a different Codex binary". Its option list
  repeats it: "`CODEX_PATH` - run a specific Codex executable instead of the bundled package
  dependency." The README documents npm installs and a developer build (`npm run bundle:all`) and
  does not say which Codex a standalone binary runs.

So with a built-in profile and an archive or npm install, the vendor binary is the one the adapter
ships with, not an installation the user made separately. The host's control is the adapter it
launches: pass the adapter's resolved path as `ExecutablePath`, and for the archive the `claude`
beside it comes with that choice. The library does not probe, version-gate or otherwise inspect the
binary beneath the adapter, and neither profile has a floor or a pinned contract for it.

**`CLAUDE_CODE_EXECUTABLE` and `CODEX_PATH` are not forwarded.** Every key on the allowlist is a
home location or a sign-in switch, and each only changes where a CLI reads its state. These two
change which program runs. Forwarding them by name would let whatever is in the host's ambient
environment replace the binary under the adapter, with nothing in discovery or the version probe
able to see it. Left unforwarded, the adapter runs its default binary regardless of the host's
environment, and that default is the one the table above documents.

A host that wants a specific binary says so explicitly: it takes the built-in profile, clones it and
names the extra key, for example
`(*builtin_profile("codex-acp")?).clone().with_vendor_environment_keys(&["NO_BROWSER", "CODEX_HOME", "CODEX_PATH"])`.
Doing so makes the host responsible for the executable it names, the same as `ExecutablePath` does
for a dedicated harness.

### Antigravity CLI

Google documents one launch for an ACP client: `agy` with the single argument `acp`, over stdio,
in [Other editors (ACP)][p-antigravity] and the shorter [CLI page](https://antigravity.google/docs/cli/acp)
(both read 2026-12-06). The [Antigravity terms](https://antigravity.google/terms/), clause 6, name
"wrapping it with a third-party user interface (e.g., via agent client protocol)" as a supported
interface and forbid modifying or bypassing the runtime, using its OAuth tokens outside it, and
sharing an entitlement. So the profile adds nothing to that argv. `agy acp --help` also lists
`--cloud_code_endpoint`, `--override_user_agent_name`, `--gemini-dir` and `--worker`, which the
guide does not document; `--dangerously-skip-permissions` is documented and would grant every
request on the library's behalf. None of them is used.

- **Sign-in.** Credentials live in the OS keyring. The library sends no `authenticate` and reads
  no credential, so discovery reports `Unknown`; a `session/new` without a sign-in answers
  `-32000 Authentication required`, which becomes `AuthRequired` with `agy acp --login` as the
  text a host shows. The guide's API-key and Application Default Credentials methods read
  `GEMINI_API_KEY`, `GOOGLE_CLOUD_PROJECT` and `GOOGLE_CLOUD_LOCATION` from the agent's environment;
  none is forwarded, so those sign-ins are not available through this profile.
- **Keyring reach.** The base allowlist drops `DBUS_SESSION_BUS_ADDRESS` and `XDG_RUNTIME_DIR`. On a
  Linux desktop whose keyring is the Secret Service, the agent may therefore not reach a sign-in
  that works in the user's terminal. That case has not been checked here; it is an open limitation.
  On native Windows the smoke test passed through the same allowlist on 2026-12-06 (1.5.25,
  Windows PowerShell 5.1 host), so the stored sign-in is reached there. A WSL run, which also passed,
  says nothing about either keyring: that machine keeps the sign-in where the allowlist does not
  hide it.
- **Handshake.** 1.5.25 answers `initialize` with snake_case copies of `loadSession` and
  `sessionCapabilities` beside the camelCase members. The schema crate ignores the copies; a unit
  test in `harness.rs` holds that.
- **Modes.** `session/new` advertises `default`, `accept-edits`, `auto` and `plan`. The ACP guide
  documents none of them and none acts without asking, so no mode is mapped and `FullAccess` stays
  `NotOfferedByVendor`. Model and thinking level arrive as session config options (categories
  `model` and `thought_level`).
- **Slash commands.** A live session's `available_commands_update` listed the user's skills beside
  the built-in commands, so the profile sets `skills_are_slash_commands`.

#### Headless mode: declined

`agy -p` ([Headless mode](https://antigravity.google/docs/cli/headless)) has no approval
channel: an action that needs approval is soft-denied, the run exits `0`, and the only way to let
it proceed is a settings rule or `--dangerously-skip-permissions`. Approvals here are brokered and
never answered by the library, so print mode cannot carry a session. Its turn-complete check was
also reported lost through 1.4.10 on Linux and Windows
([google-antigravity/antigravity-cli#318](https://github.com/google-antigravity/antigravity-cli/issues/318),
closed as obsolete). A bounded run on 2026-12-06,
`agy -p "reply OK" --output-format stream-json --print-timeout 60s` under `timeout 90` with 1.5.25 on
Linux, emitted its `result` event and exited `0` in 5 seconds, so that report no longer reproduces
here; the approval channel alone decides it.

### No version floors

No built-in profile pins a `minimum_version`. A floor nobody has checked would refuse a build that
works, and `GateVerdict::Unknown` is the honest answer for a version this harness cannot read.

A host's custom profile may pin one with `AcpProfile::with_minimum_version`. Discovery reports it as
`GateVerdict::VersionTooOld`, and `open_session` and `list_sessions` apply it before the agent is
started: they refuse with `Error::VersionGate { found, minimum }` and launch nothing but the profile's
version argv. ACP has no handshake check behind it, so this is the only gate.

The version comes from the `DiscoveryReceipt` on the request only when the receipt vouches for the
executable being launched: it names a resolved path, the launch uses that same resolved path, and it
carries a version. A receipt from a `PATH` lookup, for another path, or without a version vouches for
nothing and the version argv runs. A profile with no floor pays for no probe, and a version that
cannot be read proceeds as `Unknown`.

The probe child is owned by a `ProcessCleanupGuard` from the moment it exists, so it is stopped and
reaped on a timeout, on garbage output and when the open is dropped, and a stop that fails is an
`Error::CleanupRequired`. A probe that never answers holds the open for at most `request_timeout`
plus the process stop (two `kill_grace` and two `shutdown_timeout`). The host's cancel token is read
after the probe, so a shutdown that arrived meanwhile ends the open as `Error::Cancelled` without
starting the agent.

### Environment keys

Built-in profiles do not forward API keys or tokens from the host's environment. Sign-in remains
the user's arrangement with the installed CLI. Beyond the core's base allowlist, a profile adds only
the location variable its vendor documents for relocating its own home, plus `NO_BROWSER` for
`codex-acp`, the [adapter's documented switch][p-codex] for suppressing a sign-in page. The
vendor documents were read on 2026-10-13.

| Profile    | Key added             | What it relocates                                   | Document                                                                                                                                                                                                                    |
| ---------- | --------------------- | --------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `cursor`   | `CURSOR_CONFIG_DIR`   | the CLI's config directory                          | [Cursor configuration](https://cursor.com/docs/cli/reference/configuration): "`CURSOR_CONFIG_DIR`: custom directory path"                                                                                                   |
| `grok`     | `GROK_HOME`           | "config, auth, sessions, skills, plugins, and logs" | [Grok settings reference](https://docs.x.ai/build/settings/reference); the [settings page](https://docs.x.ai/build/settings): "you can set `$GROK_HOME`"                                                                    |
| `opencode` | `OPENCODE_CONFIG_DIR` | the config directory                                | [OpenCode config](https://opencode.ai/docs/config/): "Specify a custom config directory using the `OPENCODE_CONFIG_DIR` environment variable."                                                                              |
| `gemini`   | `GEMINI_CLI_HOME`     | "user-level configuration and storage"              | [Gemini CLI configuration](https://github.com/google-gemini/gemini-cli/blob/main/docs/reference/configuration.md)                                                                                                           |
| `copilot`  | `COPILOT_HOME`        | the whole `~/.copilot` tree                         | [Copilot config directory](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference): "You can change the location of this directory by setting the `COPILOT_HOME` environment variable" |
| `goose`    | `GOOSE_PATH_ROOT`     | "all goose data, config, and state files"           | [Goose environment variables](https://github.com/block/goose/blob/main/documentation/docs/guides/environment-variables.md)                                                                                                  |

The two adapters forward the variable of the CLI they drive, which the Codex and Claude harnesses
already forward. Neither adapter's README names it, so the documents are the underlying CLI's:

| Profile            | Key added           | Document                                                                                                                                                                                                                                                                                |
| ------------------ | ------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `codex-acp`        | `CODEX_HOME`        | [Codex advanced configuration](https://learn.chatgpt.com/docs/config-file/config-advanced): "Codex stores its local state under `CODEX_HOME` (defaults to `~/.codex`)." The [adapter's README](https://github.com/agentclientprotocol/codex-acp) says it "starts the Codex App Server". |
| `claude-agent-acp` | `CLAUDE_CONFIG_DIR` | [Claude Code environment variables](https://code.claude.com/docs/en/env-vars): "Override the configuration directory (default: `~/.claude`)." The [adapter's README](https://github.com/agentclientprotocol/claude-agent-acp) says it is built on "the official Claude Agent SDK".      |

Without them the adapter reads the default-location account when the user relocated the home.

Location variables a vendor documents or reads that are **not** forwarded, because they are not
home locations or can carry a secret: the adapters' `CLAUDE_CODE_EXECUTABLE` and `CODEX_PATH`, which
select an executable rather than a location (see
[Which vendor binary an adapter runs](#which-vendor-binary-an-adapter-runs)); Cursor's
`CURSOR_DATA_DIR` (read in the bundle, undocumented), `CURSOR_API_KEY`, `CURSOR_AUTH_TOKEN`; Grok's `XAI_API_KEY`, `GROK_AUTH_PROVIDER_COMMAND` and
`GROK_LOG_FILE`; OpenCode's `OPENCODE_CONFIG` and `OPENCODE_TUI_CONFIG` (single files),
`OPENCODE_CONFIG_CONTENT` and `OPENCODE_SERVER_PASSWORD`; Gemini's `GEMINI_API_KEY`,
`GOOGLE_APPLICATION_CREDENTIALS` and the `GEMINI_CLI_*_PATH` file overrides; Copilot's
`COPILOT_CACHE_HOME` (cache only), `COPILOT_GITHUB_TOKEN`, `GH_TOKEN` and `GITHUB_TOKEN`; Goose's
`GOOSE_PROVIDER__API_KEY`, `GOOSE_DISABLE_KEYRING` and the Langfuse keys; Antigravity's
`GEMINI_API_KEY`, `GOOGLE_CLOUD_PROJECT`, `GOOGLE_CLOUD_LOCATION` and `AGY_ADC_AUTH` (it documents
no home-relocation variable, so its profile adds no key); every `*_PROXY`.

#### Why each base location key is there

The base allowlist carries the four XDG base directories and the two Windows per-user directories
beside `HOME` and `USERPROFILE`, because a vendor CLI resolves its own files from them. Without
them a user who keeps a CLI's configuration under a custom `XDG_CONFIG_HOME` saw the default
account's state through this library, and a Cursor turn ran on that account. Each key has a reader
that a person can check without logging in; documents were read on 2026-10-13.

| Key               | Reader           | Evidence                                                                                                                                                                                                                                                                                                                                                                |
| ----------------- | ---------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `XDG_CONFIG_HOME` | Cursor           | Document: [Cursor configuration](https://cursor.com/docs/cli/reference/configuration), "`XDG_CONFIG_HOME` (Linux/BSD): uses `$XDG_CONFIG_HOME/cursor/cli-config.json`". The page does not say where the login lives; the bundle does (below).                                                                                                                           |
| `XDG_CACHE_HOME`  | Copilot          | Document: [Copilot config directory](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference), Linux cache is "`$XDG_CACHE_HOME/copilot` or `~/.cache/copilot`".                                                                                                                                                                    |
| `XDG_STATE_HOME`  | Cursor; OpenCode | Observation: Cursor's bundle joins it with `cursor/agent-stores` (command below). OpenCode's source: `const state = process.env.XDG_STATE_HOME \|\| ...` ([`global-roots.ts` L8](https://github.com/anomalyco/opencode/blob/b4a57f6849b9a368439b5fc2511fe167db1a6863/packages/util/src/global-roots.ts#L8)); its docs do not mention it.                                |
| `XDG_DATA_HOME`   | OpenCode         | Source: `const data = process.env.XDG_DATA_HOME \|\| ...` ([`global-roots.ts` L5](https://github.com/anomalyco/opencode/blob/b4a57f6849b9a368439b5fc2511fe167db1a6863/packages/util/src/global-roots.ts#L5)). [OpenCode providers](https://opencode.ai/docs/providers/) documents the credential file at `~/.local/share/opencode/auth.json`, the default of that root. |
| `APPDATA`         | Cursor; Goose    | Document: [Goose config files](https://github.com/block/goose/blob/main/documentation/docs/guides/config-files.md), "Windows: `%APPDATA%\Block\goose\config\config.yaml`". Observation: Cursor's bundle joins `process.env.APPDATA \|\| ~/AppData/Roaming` with `Cursor/auth.json`.                                                                                     |
| `LOCALAPPDATA`    | Copilot          | Document: [Copilot config directory](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference), the Windows cache is `%LOCALAPPDATA%/copilot`.                                                                                                                                                                                       |

Observations, all read-only text searches that read no credential and run no CLI:

- Cursor `2026.09.10-fd3934a`:
  `grep -a -o -h '.\{80\}XDG_[A-Z_]*.\{80\}' ~/.local/share/cursor-agent/versions/*/*.js` shows
  `process.env.XDG_CONFIG_HOME || ~/.config` joined with `cursor/auth.json` for the login file on
  Linux, `XDG_STATE_HOME` joined with `cursor/agent-stores`, and `APPDATA` for the Windows login
  file. The same bundle lists `XDG_RUNTIME_DIR` among variables it strips from an environment it
  hands on.
- OpenCode: `curl -s https://raw.githubusercontent.com/anomalyco/opencode/b4a57f6849b9a368439b5fc2511fe167db1a6863/packages/util/src/global-roots.ts | grep XDG`
  prints the four `process.env.XDG_*_HOME` reads.
- A maintainer ran `cursor-agent status` with `XDG_CONFIG_HOME` pointing at an empty directory and
  got "Not logged in", where the same call without the variable reported the signed-in account. The
  variable-set side of that run was not repeated for this page.

`XDG_RUNTIME_DIR` is not forwarded: it holds the login session's sockets, and Cursor's bundle lists
it with `SSH_AUTH_SOCK`, `DBUS_SESSION_BUS_ADDRESS` and `WAYLAND_DISPLAY` among the variables it
strips from an environment it hands on. Grok's binary names no XDG base directory (only
`XDG_RUNTIME_DIR`) and relocates through `GROK_HOME`, so the base change does not alter what it
sees.

## Sessions

| Method                  | Behaviour                                                                                                                        |
| ----------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| `start_turn`            | `session/prompt`; one in flight                                                                                                  |
| `respond`               | answers one parked `session/request_permission`; an answer to an already-settled question is accepted and sends nothing further  |
| `cancel`                | withdraws every pending question, then `session/cancel`, recording the host's reason first                                       |
| `close`                 | idempotent: withdraws every pending question, sends `session/close` when advertised, ends the child, then settles the owned turn |
| `steer`                 | `Error::NotSupported`                                                                                                            |
| `list_sessions`         | `session/list` when `sessionCapabilities.list`, else `Error::NotSupported`                                                       |
| `start_review`          | `Error::NotSupported`                                                                                                            |
| `refresh_account_usage` | `Error::NotSupported` — v1 reports a session's context window, never an account's plan quota                                     |

`SessionSnapshot::resumability` is always `Resumability::Unknown`. Whether a stored session can be
loaded again is the agent's own answer, per profile: `session/load` exists only when the agent
advertises `loadSession`, and what a cancelled prompt leaves behind is not specified by the
protocol. A host strict-resumes and handles the refusal; `Unknown` is not a verdict either way.

Teardown has one owner per session: the connection's shutdown task, which closes the connection
and reaps the child through a single shared reaper. `close`, the watcher that notices an agent
exit or a failed transport, and an abandoned request all join that task rather than killing the
child again. A dropped session has no connection handle left to join, so its watcher reaps through
the same shared reaper instead. Every `close` waits for the shared result, so a second or
concurrent close never reports success before the child is reaped, and a cleanup failure is the
error each waiter receives. The reaper, connection and public session close all retain the core
`Error`: its typed cause, dispatch annotation and cleanup-control identity survive every waiter.
The top-level cleanup control owns the launched child; any control already carried by a nested
failure remains in its source chain. See
[host reconciliation](lifecycle.md#owners-and-cancellation). Once the watcher sees the agent go,
it refuses new turns before it waits on anything. `Closed` is published only after the reap succeeds
and the running turn has written its terminal; when a close is in progress, the close publishes it.
After a successful cleanup, a close waits for a turn another task is still settling, bounded by
`Limits::shutdown_timeout`. Past that bound the close returns `Error::Timeout` naming the turn slot
release and the session stays `Closing`: it admits no new work, but it does not claim the turn
settled. After a failed cleanup the close returns that failure at once. The watcher waits under
the same bound, but it has no caller to report to: if the turn slot is still held when the bound
expires, it leaves the session `Closing` without an error. A host that watches status only should
call `close` on a session that stays `Closing`: the close either settles the turn and publishes
`Closed`, or returns the `Error::Timeout` described above.

The host's `CancelToken` is a shutdown signal the same watcher observes. `open_session` refuses an
already-cancelled token before it launches anything (`Error::Cancelled`, `NotSubmitted`) and ends
a handshake or a mode and setting request still in flight when the token fires, reaping the child
and reporting `Shutdown` to the launcher. Once the session is open, a
cancelled token takes the watcher's path: admission closes, the running turn is cancelled with
`CancelReason::Shutdown` and its parked questions are withdrawn with ACP's `Cancelled` outcome, as
[the prompt-turn cancellation rules](https://agentclientprotocol.com/protocol/v1/prompt-turn#cancellation)
require, then the same bounded cleanup runs
and the turn writes its terminal before `Closed` is published. The watcher holds the connection only
weakly, so the token does not keep a dropped session's child alive. After the token fires,
`configure` is refused as `Cancelled { reason: Shutdown }` (`NotSubmitted`), the same shape a turn
start gets, including a patch that touches no wire request. A session the watcher ends because the
agent vanished refuses `configure` too, as `Closed` on the ACP connection: the watcher sets a mark
of its own on every wake and never claims the close, so a later `close` still returns the shared
result.

Dropping the last session handle while a turn is running does the same for that turn. The prompt
task owns the connection while the turn runs, so the drop itself records `CancelReason::Shutdown`,
withdraws the parked questions and starts the connection's shutdown on the runtime it was driven
on, which also works from a thread with no runtime. The held `TurnStream` ends as
`Cancelled { reason: Shutdown }` then `Completed`, and the watcher publishes `Closed` after it. A
drop with no turn running keeps its earlier behaviour: the watcher reaps once the connection is
released.

### Deadlines

Nothing in ACP v1 bounds a stop, so every stage is bounded by the host's `Limits`:

| Stage                       | Bound                                                 | On expiry                                                          |
| --------------------------- | ----------------------------------------------------- | ------------------------------------------------------------------ |
| Request other than a prompt | `request_timeout`, from when it is queued             | `Error::Timeout`; the connection is torn down                      |
| Any frame's write           | `request_timeout`, from when it is queued             | the write fails and the connection ends                            |
| Silent turn                 | `idle_timeout`, paused while a question waits         | `session/cancel`, then the cancel stages                           |
| Parked question             | `approval_timeout`                                    | the refusing option is sent, or the turn is cancelled              |
| Cancel honoured             | `kill_grace`, from the `session/cancel`               | the connection is torn down                                        |
| `session/close`             | `shutdown_timeout`, only when the agent advertised it | abandoned; the close carries on                                    |
| Connection close            | `shutdown_timeout`                                    | given up; the child goes to the reaper                             |
| Process stop                | `kill_grace` twice, then `shutdown_timeout` twice     | `Error::CleanupRequired` carrying the host's process control       |
| Turn another task settles   | `shutdown_timeout`                                    | `Error::Timeout` naming the turn slot; the session stays `Closing` |

The stages add up. `mango_agent_acp::deadlines::Deadlines::from_limits(host.limits())` gives each
sum below as a `Duration`, computed from the same `Limits` the harness enforces, so a host reads
the bound instead of re-deriving it. With `rt` for `request_timeout`, `st` for `shutdown_timeout`
and `kg` for `kill_grace`, the worst cases are:

| Path, and what it is measured from                           | Worst case                | At the defaults | API                                               |
| ------------------------------------------------------------ | ------------------------- | --------------- | ------------------------------------------------- |
| Process stop, from its start                                 | `kg` + `kg` + `st` + `st` | 14 s            | `Deadlines::process_stop`                         |
| Teardown `T`, from its start                                 | `st` + process stop       | 19 s            | `Deadlines::teardown`                             |
| `close`, from the call to `close`                            | `st` + `T` + `st`         | 29 s            | `Deadlines::close`, `Deadlines::close_worst_case` |
| Cancel, from the queued `session/cancel` to the terminal     | `kg` + `T`                | 21 s            | `Deadlines::cancel_to_terminal`                   |
| Request timeout, from when it is queued to `Closed`          | `rt` + `T` + `st`         | 144 s           | `Deadlines::request_timeout_to_closed`            |
| Agent exit or overflow, from that event to `Closed`          | `st` + `st` + `T` + `st`  | 34 s            | `Deadlines::exit_to_closed`                       |
| Dropped session mid-turn, from the drop to the turn terminal | `T`                       | 19 s            | `Deadlines::dropped_session_mid_turn`             |

The teardown's terms are the connection's close and the process stop (a graceful interrupt and
its wait, then the kill and its wait). The process stop is the figure that holds for any
launcher; the built-in launcher finishes sooner, a host's own `ProcessControl` may use all of it.
`close` adds the `session/close` handshake in front and the wait for a turn another task is still
settling behind. `cancel` itself returns as soon as `session/cancel` is queued; the row is how
long the turn can then take to end when the agent ignores it. An agent that exits is told to the
handler after the peer has drained what it read, which the first `st` of that row bounds; the
second is for a stretch held under `hold_cancellation` at that moment, and is not spent
otherwise. The dropped-session row ends at the held stream's terminal; the session's `Closed`
follows within one more `st`.

`close` and an agent's exit are measured from different events, which is why one figure is 29 s
and the other 34 s. Measured from the call to `close`, the bound is 29 s whichever path the close
joins: `close` begins the teardown itself after at most one `st` for `session/close`, and it never
waits for the exit to be noticed. A close that joins a teardown the watcher, a given-up request
or an earlier close began ends sooner, never later, and so does a second call to `close`.
Measured from the agent's exit, with nobody calling `close`, the handler can be told up to two
`st` late, and the teardown and the turn wait follow: 34 s. A close called at that exit does not
wait for the 34 s. A host that puts a timeout around `close` should use
`Deadlines::close_worst_case` (the same figure as `Deadlines::close`); a host that waits for
`Closed` after an exit with no `close` should allow `Deadlines::exit_to_closed`. The wait for a
turn that ends `close`, `request_timeout_to_closed` and `exit_to_closed` runs only after a cleanup
that succeeded: a stage that runs out its bound fails the cleanup, the close returns that failure
after `st` + `T` and the session stays `Closing`, so the figures are upper bounds that stages
finishing just inside their limits approach. They leave out time the host itself spends, such as a stream consumer that stops
reading: the harness never waits for one.

The figures are asserted on a paused clock, with the limits set to 3 s, 7 s and 101 s so that no
term can stand in for another. `crates/mango-agent-acp/src/deadlines/tests.rs` holds every
default to this table, the formulas to distinct limits and `Duration::MAX` to saturation.
`crates/mango-agent-acp/tests/it/session/deadlines.rs` drives the stages against the real session,
with the agent's input blocked and its child ignoring the interrupt and slow to be killed and
reaped: the process stop (against the core function the reaper calls), the teardown and the
dropped-session row (to the turn's terminal), `cancel_to_terminal`, `close` and
`request_timeout_to_closed` (each all but its last `st`), and a close that joins the watcher's
teardown or meets the agent's exit part-way. `crates/mango-agent-acp/src/client/commit_hold_tests.rs`
drives the exit: the handler told after exactly two `st`, and the teardown after it. The last `st`
of `close`, `request_timeout_to_closed` and `exit_to_closed` is driven only on its own, to its
bound, in `src/deadlines/tests.rs`: the prompt task frees the slot right after the cleanup it
joined, so no fake holds it there. The exit row is therefore driven in two parts, not as one run
to `Closed`, and the watcher's own settle wait is not driven at all.

The peer bounds its own close at twice `shutdown_timeout`, and 100 ms more behind a handler that
blocks its thread: once for the answers it still owes the
agent and for a notification call that holds its cancellation off, once to write its queue and
close the link. The harness gives the close one `shutdown_timeout` and then moves on to the
process: both waits are over at once on a link that takes its writes, and behind a write the
agent never reads there is nothing to gain from the second. A close the harness gave up, or one
that reports an error, is not a failed teardown. The reap decides that.

A strict resume against an agent that does not advertise `loadSession` is an explicit `Resume`
refusal. `ResumeMode::Fallback` opens a new conversation when the handshake conclusively reports
that absence or the pinned profiles return a stale-session reply (`session/load` code `-32002`),
then records the fallback reason. Authentication, timeout, link, malformed-response, and other vendor failures do not grant
permission to create a different conversation.

Harness-level listing creates a short-lived initialized connection and sends `session/list` without
`session/new`. It always sends the host-authorised `cwd`, refuses a caller-supplied different
workspace before launch, and excludes returned rows whose `cwd` differs. Valid RFC 3339 `updatedAt`
strings become `NativeSession::updated_at`; malformed or absent timestamps remain unknown. This
follows ACP's [session setup](https://agentclientprotocol.com/protocol/v1/session-setup) contract.
ACP v1 `session/list` has no page-size field. If an agent returns more workspace rows than the
host requested, the call returns `LimitExceeded`: cutting that reply would skip rows when the
agent's cursor resumes after its full page.

## Attachments

`Attachment` bytes come from the host, which owns the filesystem — the library never reads a file. Text
goes as a text resource (an agent should not have to base64-decode a source file to read one line),
images as `ImageContent`, everything else as a blob. The URI scheme is `attachment:`, not `file:`: the
host has not said where the bytes came from, and a `file:` URI would name a path on the agent's own
machine that the agent might then try to read.

An attachment whose kind the agent never advertised in `promptCapabilities` is refused **before** the
turn starts. Rejected mid-turn it reads to a user as the agent breaking rather than as a file that was
never going to work.

The whole prompt is checked too, not only each attachment. The connection refuses any outgoing frame
over `host.outbound_buffer_bytes()` (8 MiB by default), and the encoding grows what it carries: base64
adds a third, and a control character in a text attachment becomes a six-byte `\u00XX` escape. Three
2 MiB images or one 2 MiB text of control characters pass the per-attachment cap and still exceed the
frame. `start_turn` answers such a prompt `LimitExceeded` ("bytes in one frame to the ACP agent")
with `Dispatch::NotSubmitted`, and the session stays usable for the next turn.

Two checks give that one answer. The first runs before the turn is admitted and measures the
`session/prompt` frame with a one-character request id, the shortest the connection assigns, so
it never refuses a frame that would fit. It serialises into a counting sink, so no second copy
of an attachment is built; it is one extra serialization pass per turn. The second is the
connection's own, on the frame it really queues, id included, and it catches the prompt the
first let through because the id had grown. Together the budget is exact: a frame of exactly the
outgoing budget is sent and one byte more is refused, whatever the id's width. A prompt refused
by the second check had been admitted and is released again; the host is told nothing but the
refusal. A prompt that fits is no longer at risk from what is queued beside it: the queue holds
twice the frame budget (see [Transport](#transport)). A host that wants larger prompts can set
`HostContextBuilder::outbound_buffer_bytes` without raising incoming or turn-event caps. This is
host budgeting around the documented [v1 prompt frame](https://agentclientprotocol.com/protocol/v1/prompt-turn);
it does not change the vendor wire, prompt capability checks, or per-attachment caps.

## Known caveats

- **MCP passthrough.** `OpenSession::mcp_servers` maps to `session/new.mcpServers` and
  `session/load.mcpServers`. Stdio preserves the host's name, command, arguments, and server-only
  environment. HTTP preserves name, endpoint, and headers only when `initialize` advertised
  `mcpCapabilities.http`; a request without that capability is refused before either lifecycle call.
  Before any ACP process starts, every entry must have a unique valid name; a stdio command must be
  an absolute, control-free path; each argument must be non-empty, at most 128 code points and free
  of control and bidi characters, and may start with `-` because it is the MCP server's own argv,
  sent as JSON and never parsed as an agent option (the core argv rule that refuses a leading `-`
  is unchanged, and Claude and Codex apply no MCP argument check at all); server-only environment
  entries must have valid shapes; and an HTTP endpoint must be an absolute ASCII `http` or `https`
  URL with a host, a valid port when one is written, no user information and no fragment. Header
  names and values are checked before launch. The core `http_endpoint` module holds that grammar,
  and Claude and Codex apply the same one. The mapping follows
  [ACP v1 session setup](https://agentclientprotocol.com/protocol/v1/session-setup).
  ACP-over-HTTP remains unrelated and unsupported.
- **System prompt.** ACP v1 documents a `systemPrompt` on `session/new`, `session/load` and
  `session/resume`, offered by an agent that advertises `sessionCapabilities.systemPrompt`
  ([session setup](https://agentclientprotocol.com/protocol/v1/session-setup), read on 2026-11-12;
  stable in the schema crate from [1.16](https://github.com/agentclientprotocol/agent-client-protocol/releases/tag/v1.16.0)). The harness deliberately omits all system-prompt settings.
  `OpenSession` stays neutral across harnesses and provides no host-supplied system prompt; the
  agent retains its own system instructions. The handshake may carry
  `sessionCapabilities.systemPrompt` (`{}` means append-only); the harness does not consult it, so
  nothing is surfaced. This harness resumes with `session/load` and does not emit `session/resume`.
- **Model selection.** ACP v1's documented session configuration surface carries model and
  reasoning selectors when an agent offers them. The harness never invents a static model catalog;
  it exposes the live negotiated catalog and refuses a model or effort mapping that is missing or
  ambiguous.

- **Public ACP contract captures.** `mea capture --harness acp --profile <id>` records the installed
  CLI's version and its v1 `initialize` answer under `fixtures/acp/<id>/contract/` — committed today
  for `opencode`, `cursor`, `grok`, `codex-acp`, `claude-agent-acp` and `antigravity`.
  It sends no `authenticate` request, and no `session/new` unless the operator passes
  `--open-session` for a maintainer capture (`claude-agent-acp`, `codex-acp`), which records the mode
  ids and `configOptions` or the login refusal in `session-new.json`
  ([what it measured](acp-convergence.md#what-sessionnew-measured)). That capture is
  unauthenticated by construction: `mea` runs the adapter under its own scratch `HOME`,
  `CLAUDE_CONFIG_DIR`, `CODEX_HOME` and `XDG_*` directories and removes them afterwards, so it never
  sees the operator's account. The capture keeps each auth method's `type`,
  `id` and `name` and the shape of `agentCapabilities`, drops `_meta` extension objects, and
  replaces every string *value* inside `agentCapabilities` with `[REDACTED]` rather than guessing
  which of them is a machine path. It ends the child immediately after the answer.
  `testing::FakeAcpAgent` still covers the full v1 lifecycle; `tests/smoke.rs` drives a real agent
  on demand.

## Smoke test

```bash
cargo run -p mea -- discover                      # all linked harnesses and ACP profiles
cargo run -p mea -- discover --harness acp:grok   # one profile in detail
MEA_ACP_PROFILE=cursor cargo test -p mango-agent-acp --all-features \
    --test smoke -- --ignored --nocapture         # one real turn
```

Compliance posture: see [compliance.md](compliance.md).

## Resolved schema policy

The policy lane and `scripts/check.sh` run `python3 scripts/check-resolved-acp-schema.py` from
the workspace root. It runs `cargo metadata --format-version 1 --locked --all-features` in the
current Cargo environment and checks the ACP dependency edge for the manifest's exact schema
version, the crates.io source identity, and no resolved features. The manifest policy remains a
separate check. Developer overrides can be used outside this gate. When a build passes Cargo
`--config` options, pass the same options to the check.

[Cargo metadata](https://doc.rust-lang.org/cargo/commands/cargo-metadata.html) reports logical
source identities and resolved features. It does not attest the downloaded archive or physical
origin. Cargo [source replacement](https://doc.rust-lang.org/cargo/reference/source-replacement.html)
permits equivalent mirrors, which can retain the original source identity.
