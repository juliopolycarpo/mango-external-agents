//! One [`Harness`] per profile, and what a probe of this machine can honestly say.
//!
//! # What the probe does, and what it refuses to do
//!
//! It runs the profile's version argv through the host's launcher and reads what the agent printed.
//! It does not search `PATH` — the core is explicit that the library never does, and a host that
//! resolved a path passes it on [`AcpHarness::with_executable`] — and it does not run `initialize`,
//! because a handshake is a session, and discovering an agent should not open one.
//!
//! [`AuthState`] is therefore always [`AuthState::Unknown`]. ACP's `initialize` reports which
//! authentication *methods* an agent offers and has no field anywhere for whether somebody is signed
//! in; the only way to find out is to try `session/new` and see. So the harness does not guess at
//! discovery, and a signed-out agent surfaces where it actually becomes known: `session/new`
//! answering `-32000`, which [`AcpHarness::open_session`] turns into
//! [`Error::AuthRequired`] carrying the profile's own
//! documented login command.
//!
//! ACP v1 reference: <https://agentclientprotocol.com/protocol/v1/initialization>

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use agent_client_protocol_schema::ProtocolVersion;
use agent_client_protocol_schema::v1::{
    AgentCapabilities, BooleanConfigOptionCapabilities, ClientCapabilities,
    ClientSessionCapabilities, CompactionCapabilities, EnvVariable, FileSystemCapabilities,
    HttpHeader, Implementation, InitializeRequest, LoadSessionRequest, McpServer as AcpMcpServer,
    McpServerHttp, McpServerStdio, NewSessionRequest, NoticeCapabilities,
    SessionConfigOptionsCapabilities, SessionId as AcpSessionId, SessionModeState,
};
use mango_external_agents::configuration::{
    Configuration, ConfigurationCatalog, ConfigurationState,
};
use mango_external_agents::permission::PermissionMatrix;
use mango_external_agents::session::{
    McpServer, McpTransport, OpenSession, ResumeMode, Session, SessionIds, SessionPage,
    SessionQuery, resume_fallback_reason,
};
use mango_external_agents::state::{SessionSnapshot, TransportSelection};
use mango_external_agents::transport::TransportKind;
use mango_external_agents::{
    AcpSpec, AuthState, Capabilities, CapabilityCeiling, DiscoveredCapabilities, Discovery,
    DiscoveryReceipt, Error, ExecutablePath, GateVerdict, Harness, HarnessDescriptor,
    HarnessIdentity, HostContext, LaunchSpec, LineLimits, LineStream, Result, SessionId, StdioSpec,
    http_endpoint, process::ProcessCleanupGuard,
};

use crate::client::{self, SessionState};
use crate::profile::{AcpProfile, matrix};
use crate::session::{
    AcpSession, accepted_axes, catalog_from_options, refuse_unsupported_reset,
    validate_listing_workspace,
};
use crate::transport;
use crate::version::{self, Comparison};

/// The transports an ACP agent is driven over.
///
/// One carrier: a host-owned child's pipes. [`AcpSpec::Http`] is representable configuration,
/// but [`transport::connect`] refuses it with
/// [`Error::UnsupportedTransport`](mango_external_agents::Error::UnsupportedTransport) before
/// launching a child. HTTP remains unsupported under the workspace's `ring`-only TLS policy.
/// Adding it requires a supported-agent need and a reviewed compatible dependency path with
/// target coverage; an upstream backend change alone does not enable it.
const TRANSPORTS: &[TransportKind] = &[TransportKind::Acp];

/// The ceiling of what this harness could reach given a new enough agent.
///
/// Read against the capabilities ACP v1 actually has:
///
/// * **No steering.** `session/prompt` is one request per turn and there is no surface for adding to
///   one that is running, so [`Session::steer`](mango_external_agents::Session::steer) stays the
///   trait's typed refusal on every profile.
/// * **No model catalog.** `session/new` takes a working directory and MCP servers. See
///   [`refuse_model_selection`].
/// * **No native review and no account usage.** Neither exists on the v1 surface. `usage_update`
///   reports a session's context window, which is thread usage rather than plan quota.
/// * **MCP passthrough.** ACP v1 requires stdio MCP support. HTTP is sent only after the agent
///   advertises it at initialization.
/// * **Session configuration.** ACP reports the catalog after opening and after every setting
///   change, so it is a live session service rather than an opening-only command-line setting.
fn ceiling() -> Capabilities {
    Capabilities {
        structured_streaming: true,
        reasoning_stream: true,
        interactive_approvals: true,
        resume: true,
        images: true,
        usage_reporting: true,
        cancellation: true,
        session_listing: true,
        configuration_catalog: true,
        session_configuration: true,
        configuration: true,
        mcp_passthrough: true,
        ..Capabilities::none()
    }
}

/// A [`Harness`] for one ACP agent.
///
/// One instance per profile: a [`HarnessIdentity::acp`] names the profile, so a host that drives
/// Cursor and OpenCode registers two of these in its
/// [`HarnessRegistry`](mango_external_agents::HarnessRegistry).
///
/// # Example
///
/// ```
/// use mango_agent_acp::AcpHarness;
/// use mango_external_agents::Harness;
///
/// let harness = AcpHarness::builtin("opencode").expect("a built-in profile");
/// assert_eq!(harness.descriptor().id().as_str(), "acp:opencode");
/// ```
#[derive(Debug)]
pub struct AcpHarness {
    profile: Arc<AcpProfile>,
    descriptor: HarnessDescriptor,
    executable: ExecutablePath,
}

impl AcpHarness {
    /// A harness for this profile.
    pub fn new(profile: Arc<AcpProfile>) -> Self {
        let descriptor = HarnessDescriptor {
            identity: HarnessIdentity::acp(profile.id.clone()),
            vendor: profile.vendor,
            capabilities: CapabilityCeiling::new(ceiling()),
            transports: TRANSPORTS,
            vendor_environment_keys: profile.vendor_environment_keys,
        };
        Self {
            profile,
            descriptor,
            executable: ExecutablePath::default(),
        }
    }

    /// Uses a host-resolved executable for discovery and sessions, unless a session overrides it.
    ///
    /// # Example
    ///
    /// ```
    /// use mango_agent_acp::AcpHarness;
    /// use mango_external_agents::ExecutablePath;
    ///
    /// let harness = AcpHarness::builtin("cursor").expect("built-in profile")
    ///     .with_executable(ExecutablePath::resolved("/opt/cursor/cursor-agent"));
    /// assert_eq!(harness.profile().id.as_str(), "cursor");
    /// ```
    #[must_use]
    pub fn with_executable(mut self, executable: ExecutablePath) -> Self {
        self.executable = executable;
        self
    }

    /// A harness for one of the profiles this crate ships, by id.
    pub fn builtin(id: &str) -> Option<Self> {
        crate::profile::builtin_profile(id).map(Self::new)
    }

    /// One harness per built-in profile, ready to register.
    pub fn builtins() -> Vec<Arc<dyn Harness>> {
        crate::profile::builtin_profiles()
            .into_iter()
            .map(|profile| Arc::new(Self::new(profile)) as Arc<dyn Harness>)
            .collect()
    }

    /// The profile this harness drives.
    pub fn profile(&self) -> &Arc<AcpProfile> {
        &self.profile
    }

    /// What the agent's own capabilities mean in the neutral vocabulary.
    ///
    /// Bounded by [`ceiling`] on the way out: every field this function does not read off the
    /// handshake keeps `ceiling()`'s own value, which is never wider than the descriptor's own
    /// declaration.
    fn capabilities_from(agent: &AgentCapabilities) -> Capabilities {
        Capabilities {
            resume: agent.load_session,
            images: agent.prompt_capabilities.image,
            session_listing: agent.session_capabilities.list.is_some(),
            ..ceiling()
        }
    }

    /// The client capabilities this harness advertises.
    ///
    /// Everything that would let an agent act through this client is declined, and the three that
    /// only let it *say* more are advertised: boolean config options, session notices and context
    /// compaction updates. An ACP v1 agent may send a `notice`, a `compaction_update` or a
    /// `compaction_summary_chunk` only to a client that advertised `session.notices` or
    /// `session.compaction`; both are empty objects and both arrive as observational turn events
    /// (see the reducer). Neither is a request, so neither can reach a host's executor.
    ///
    /// The host owns files and terminals, so an agent that asked this client to
    /// read or write one would be asking the library to act on the host's filesystem on a third
    /// party's instruction — and a vendor tool call must never reach a host's executor. Declining is
    /// not a gap: every agent here has its own file and shell tools and uses them, which is what the
    /// activity events describe.
    ///
    /// **Elicitation is declined too, and it is the one worth spelling out.** ACP's
    /// `elicitation/create` is the protocol's question surface, and advertising
    /// `ClientCapabilities::elicitation` is a promise to render an arbitrary JSON-schema form and
    /// return whatever fields it names — including a field named `password`. This library renders
    /// no forms and collects no secrets, so the capability stays unadvertised and an agent that
    /// sends the request anyway is answered `method not found`. That is the honest answer rather
    /// than a gap: a client that never advertised a surface does not support it, and returning a
    /// polite refusal instead would tell the agent the surface exists here and can be retried.
    /// Contrast Codex, whose `mcpServer/elicitation/request` arrives unsolicited and therefore
    /// *does* get a native `decline` — see `docs/harness-codex.md`.
    fn client_capabilities() -> ClientCapabilities {
        ClientCapabilities::default()
            .fs(FileSystemCapabilities::default())
            .terminal(false)
            .session(
                ClientSessionCapabilities::new()
                    .config_options(
                        SessionConfigOptionsCapabilities::new()
                            .boolean(BooleanConfigOptionCapabilities::new()),
                    )
                    .notices(NoticeCapabilities::new())
                    .compaction(CompactionCapabilities::new()),
            )
    }
}

/// Maps only MCP transports the current agent has established it can connect to.
fn map_mcp_servers(
    request: &[McpServer],
    capabilities: &AgentCapabilities,
) -> Result<Vec<AcpMcpServer>> {
    request
        .iter()
        .map(|server| match &server.transport {
            McpTransport::Stdio { command, args, env } => Ok(AcpMcpServer::Stdio(
                McpServerStdio::new(server.name.clone(), command)
                    .args(args.clone())
                    .env(
                        env.iter()
                            .map(|(name, value)| EnvVariable::new(name.clone(), value.clone()))
                            .collect(),
                    ),
            )),
            McpTransport::Http { url, headers } if capabilities.mcp_capabilities.http => {
                Ok(AcpMcpServer::Http(
                    McpServerHttp::new(server.name.clone(), url).headers(
                        headers
                            .iter()
                            .map(|(name, value)| HttpHeader::new(name.clone(), value.clone()))
                            .collect(),
                    ),
                ))
            }
            McpTransport::Http { .. } => Err(Error::HostConfiguration {
                expected: "an ACP agent advertising mcpCapabilities.http for an HTTP MCP server",
                received: String::from("an HTTP MCP server"),
            }),
            _ => Err(Error::HostConfiguration {
                expected: "a stable ACP v1 MCP transport (stdio, or advertised HTTP)",
                received: String::from("an unsupported MCP transport"),
            }),
        })
        .collect()
}

/// Whether text can be one argument of an MCP stdio server's own command line.
///
/// It is the vendor-argv value rule (non-empty, at most 128 code points, no control or bidi
/// characters) with one difference: a leading `-` is allowed. These arguments reach the ACP agent
/// as JSON in `session/new.mcpServers` and are the MCP server's own argv, never an option the agent
/// parses, so `--stdio` or `-y` is the server's flag, not an injected one. The core rule keeps
/// refusing a leading `-` for the values that do enter a vendor's argv.
///
/// ```ignore
/// assert!(is_mcp_stdio_argument("--stdio"));
/// assert!(!is_mcp_stdio_argument(""));
/// ```
fn is_mcp_stdio_argument(argument: &str) -> bool {
    match argument.strip_prefix('-') {
        // A stand-in letter keeps the dash counted by the length check while the rest of the rule
        // still applies to every other character.
        Some(rest) => mango_external_agents::normalize::is_argv_value(&format!("x{rest}")),
        None => mango_external_agents::normalize::is_argv_value(argument),
    }
}

/// Checks host-supplied MCP entries before a vendor process can observe them.
fn validate_mcp_servers(servers: &[McpServer]) -> Result<()> {
    let mut names = BTreeSet::new();
    for server in servers {
        if mango_external_agents::normalize::opaque_id(&server.name, "MCP server name").is_err() {
            return Err(Error::HostConfiguration {
                expected: "a non-empty MCP server name without control characters",
                received: String::from("an invalid MCP server name"),
            });
        }
        if !names.insert(&server.name) {
            return Err(Error::HostConfiguration {
                expected: "unique MCP server names",
                received: String::from("a duplicate MCP server name"),
            });
        }
        match &server.transport {
            McpTransport::Stdio { command, args, env } => {
                if !Path::new(command).is_absolute()
                    || !mango_external_agents::normalize::is_argv_value_with_max(
                        command,
                        mango_external_agents::normalize::MAX_PATH_LENGTH,
                    )
                {
                    return Err(Error::HostConfiguration {
                        expected: "an absolute MCP stdio command path",
                        received: String::from("a relative MCP stdio command"),
                    });
                }
                if args.iter().any(|argument| !is_mcp_stdio_argument(argument)) {
                    return Err(Error::HostConfiguration {
                        expected: "non-empty MCP stdio arguments of at most 128 code points without control characters",
                        received: String::from("an invalid MCP stdio argument"),
                    });
                }
                if env.iter().any(|(name, value)| {
                    let mut bytes = name.bytes();
                    !matches!(bytes.next(), Some(b'A'..=b'Z' | b'a'..=b'z' | b'_'))
                        || !bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
                        || value.chars().any(char::is_control)
                }) {
                    return Err(Error::HostConfiguration {
                        expected: "portable MCP stdio environment names and values without control characters",
                        received: String::from("an invalid MCP stdio environment entry"),
                    });
                }
            }
            McpTransport::Http { url, .. } if !http_endpoint::is_http_url(url) => {
                return Err(Error::HostConfiguration {
                    expected: "an absolute http or https MCP URL without user information, a fragment, whitespace or control characters",
                    received: String::from("an invalid HTTP MCP URL"),
                });
            }
            McpTransport::Http { headers, .. } => {
                if headers.iter().any(|(name, value)| {
                    !http_endpoint::is_http_field_name(name)
                        || !http_endpoint::is_http_field_value(value)
                }) {
                    return Err(Error::HostConfiguration {
                        expected: "valid HTTP MCP header names and values without line breaks",
                        received: String::from("an invalid HTTP MCP header"),
                    });
                }
            }
            _ => {
                return Err(Error::HostConfiguration {
                    expected: "a stable ACP MCP transport",
                    received: String::from("an unsupported MCP transport"),
                });
            }
        }
    }
    Ok(())
}

#[async_trait::async_trait]
impl Harness for AcpHarness {
    fn descriptor(&self) -> &HarnessDescriptor {
        &self.descriptor
    }

    fn permission_matrix(&self) -> PermissionMatrix {
        matrix(&self.profile.modes)
    }

    async fn probe(&self, host: &HostContext) -> Result<Discovery> {
        let argv = self.profile.resolved_version_argv(&self.executable);
        if argv.is_empty() {
            return Ok(Discovery::not_installed());
        }
        let version = match run_version(host, &self.descriptor, argv).await {
            Ok(version) => version,
            // The library does not search `PATH`, so a launcher that says "no such program" is
            // how it learns the agent is not installed. Any other launch failure, such as a file
            // without the execute bit, means the agent is present: it goes to the host. A child
            // that still needs cleanup is the host's to reconcile, and the predicate is false for
            // it, so it is never swallowed.
            Err(error) if error.is_program_not_found() => {
                return Ok(Discovery::not_installed());
            }
            Err(error) => return Err(error),
        };

        Ok(Discovery {
            executable: self.executable.get().cloned(),
            version: version.clone(),
            gate: gate(version.as_deref(), self.profile.minimum_version.as_deref()),
            // ACP has no signed-in surface; see this module's own documentation.
            auth: AuthState::Unknown,
            // What this *build* supports is only knowable from `initialize`, which a probe does not
            // run. The ceiling is what the harness could reach; `open_session` reports what the
            // agent actually advertised on the session's own capabilities.
            capabilities: DiscoveredCapabilities::new(ceiling()),
            permission_matrix: self.permission_matrix(),
            models: Vec::new(),
            // The catalog is negotiated by `session/new` or `session/load`; discovery does not open
            // a conversation merely to populate a picker.
            configuration_catalog: ConfigurationCatalog::empty(),
        })
    }

    async fn open_session(
        &self,
        host: &HostContext,
        request: OpenSession,
    ) -> Result<Box<dyn Session>> {
        host.absolute_cwd()
            .map_err(|error| error.with_dispatch(mango_external_agents::Dispatch::NotSubmitted))?;
        self.validate_open_session(host, &request)
            .map_err(|error| error.with_dispatch(mango_external_agents::Dispatch::NotSubmitted))?;
        validate_mcp_servers(&request.mcp_servers)
            .map_err(|error| error.with_dispatch(mango_external_agents::Dispatch::NotSubmitted))?;
        refuse_unsupported_reset(&request.configuration)
            .map_err(|error| error.with_dispatch(mango_external_agents::Dispatch::NotSubmitted))?;
        let configuration = request.configuration.requested();
        let matrix = self.permission_matrix();
        let routing = configuration
            .routing
            .unwrap_or(mango_external_agents::ApprovalRouting::User);
        if configuration
            .level
            .is_some_and(|level| !matrix.supports(level, routing))
        {
            // Refused, never downgraded. Silently running a read-only request under "ask every time"
            // would grant more freedom than anybody chose, which is the one direction a permission
            // mistake must not go.
            return Err(Error::HostConfiguration {
                expected: "a (level, routing) pair this profile supports",
                // The pair, never the profile. A custom profile's id is host-authored text and
                // may name a tenant; the host already knows which profile it handed this harness.
                received: format!("{:?}/{:?}", configuration.level, configuration.routing),
            }
            .with_dispatch(mango_external_agents::Dispatch::NotSubmitted));
        }

        let effective_transport = self
            .descriptor()
            .resolve_transport(request.transport)
            .map_err(|error| error.with_dispatch(mango_external_agents::Dispatch::NotSubmitted))?;

        let executable = if request.executable.get().is_some() {
            &request.executable
        } else {
            &self.executable
        };
        // A host that has already shut down gets no child: nothing would own it, and the watcher
        // that reaps on the token is only spawned once the session exists.
        if host.cancel().is_cancelled() {
            return Err(Error::Cancelled {
                reason: mango_external_agents::CancelReason::Shutdown,
            }
            .with_dispatch(mango_external_agents::Dispatch::NotSubmitted));
        }
        // A floor the profile pinned is applied before the agent exists: starting a build the
        // profile refuses is already running it against the user's own configuration.
        // Returned as the bare `VersionGate`, as the Codex and Claude harnesses return theirs.
        self.refuse_below_floor_before_spawn(host, executable, request.discovery.as_ref())
            .await?;
        let spec = AcpSpec::ChildPipes(StdioSpec::new(self.profile.resolved_argv(executable)));
        let launched =
            transport::connect(host, &spec, self.descriptor.vendor_environment_keys).await?;

        // Built ahead of the handshake, with a placeholder native id: `session_state` is handed to
        // the connection layer so a session fact the reducer surfaces mid-handshake — the command
        // catalog, in practice only mid-turn — can be published the moment it arrives rather than
        // waiting for `open_session` to return. `set_native_session_id` and the capability/resume
        // facts below correct it once the agent has actually answered.
        let session_id = request.session_id.clone();
        let opening_snapshot = SessionSnapshot::opening(
            SessionIds {
                session_id: session_id.clone(),
                native_session_id: String::new(),
            },
            self.descriptor.identity.clone(),
            TransportSelection::new(request.transport, effective_transport),
            host.now(),
        )
        .with_configuration(
            ConfigurationState::unknown()
                .with_requested(configuration.clone())
                .with_accepted(accepted_axes(&configuration)),
        )
        .with_catalog(ConfigurationCatalog::empty());
        let session_state = mango_external_agents::SessionState::new(
            std::sync::Arc::clone(host.clock()),
            opening_snapshot,
        );

        let connection_state = Arc::new(SessionState::new(
            session_id,
            host,
            accepted_axes(&configuration),
            session_state.clone(),
        ));
        // No await separates the launch from the connection that owns its child, so there is no
        // point at which a dropped `open_session` could leave the child unowned.
        let connection = Arc::new(client::drive(launched, Arc::clone(&connection_state)));
        // Opening has no session yet to own cleanup. Keep the live connection in a scope so a
        // caller dropping `open_session` while initialize, new, load, or configuration is pending
        // still closes the connection and reaps the child.
        let mut connection = client::ConnectionShutdownGuard::new(connection);

        // Every failure from here on ends the child. A `Err` returned with the connection still up
        // would leave an agent running with nothing driving it: the process would outlive the call
        // that started it by however long the drop took to reach it.
        //
        // The host's token ends the handshake too: an agent that never answers `initialize` would
        // otherwise hold the caller for the full request timeout after the host asked to stop.
        let handshake = async {
            tokio::select! {
                biased;
                () = host.cancel().cancelled() => Err(Error::Cancelled {
                    reason: mango_external_agents::CancelReason::Shutdown,
                }),
                opened = self.handshake_and_open(
                    connection.connection(),
                    &connection_state,
                    host,
                    &request,
                ) => opened,
            }
        };
        let opened = match handshake.await {
            Ok(opened) => opened,
            Err(error) => {
                // The reason the host's cleanup hook sees is the host's own token when that is
                // what ended the open.
                let reason = if host.cancel().is_cancelled() {
                    mango_external_agents::CancelReason::Shutdown
                } else {
                    mango_external_agents::CancelReason::Requested
                };
                connection.shutdown(reason).await?;
                return Err(error);
            }
        };
        let (handshake, opened) = opened;
        connection_state.bind_native_session(opened.session_id.clone());
        if let Some(error) = connection_state.opening_overflow() {
            connection
                .shutdown(mango_external_agents::CancelReason::Requested)
                .await?;
            return Err(error);
        }
        let connection = connection.release();

        session_state.set_native_session_id(opened.session_id.to_string());
        let session_capabilities = mango_external_agents::SessionCapabilities::new(
            Self::capabilities_from(&handshake.capabilities),
        );
        // Narrowed only against a discovery this request actually vouches for: a probe result the
        // harness never saw is not something it can honestly narrow against. See
        // `DiscoveryReceipt::discovery` on `OpenSession::discovery`.
        let session_capabilities = match request.discovery.as_ref() {
            Some(receipt) => session_capabilities.narrowed_to(&receipt.discovery.capabilities),
            None => session_capabilities,
        };
        session_state.update(|snapshot| {
            snapshot.capabilities = session_capabilities;
            if opened.resumed {
                snapshot.resumed = true;
            }
            if let Some(reason) = &opened.fallback_reason {
                snapshot.fallback_reason = Some(reason.clone());
            }
        });

        // Cheap clones taken before the session takes ownership; the watcher they feed is spawned
        // only once every refusal below is behind us.
        let connection_ended = connection.ended().clone();
        let watched_connection = Arc::downgrade(&connection);
        let child_reaper = connection.child_reaper();
        let closing_state = session_state.clone();
        // Weak for the same reason the connection is: this watcher must not keep alive what it
        // waits to see end.
        let turn_state = Arc::downgrade(&connection_state);
        let settle_limit = crate::deadlines::turn_release_bound(host.limits());
        let host_cancel = host.cancel().clone();

        let catalog = opened
            .config_options
            .as_deref()
            .map(catalog_from_options)
            .unwrap_or_else(ConfigurationCatalog::empty);
        connection_state.publish_lifecycle_catalog(opened.catalog_revision, catalog);

        let session = AcpSession::new(
            Arc::clone(&self.profile),
            host.clone(),
            connection_state,
            session_state,
            Arc::clone(&connection),
            opened.session_id,
            handshake.capabilities,
            opened.modes.clone(),
        );
        let close = session.close_state();

        // The host's token ends the setup requests too: an agent that leaves `session/set_mode` or
        // `session/set_config_option` unanswered would otherwise keep the child until the request
        // timeout, because the watcher below is not running yet.
        let setup = tokio::select! {
            biased;
            () = host.cancel().cancelled() => None,
            setup = self.configure_opened_session(
                &session,
                &configuration,
                opened.modes.as_ref(),
                &request,
            ) => Some(setup),
        };
        match setup {
            None => {
                session
                    .close(mango_external_agents::CloseReason::Shutdown)
                    .await?;
                return Err(Error::Cancelled {
                    reason: mango_external_agents::CancelReason::Shutdown,
                });
            }
            Some(Err(error)) => return Err(error),
            Some(Ok(())) => {}
        }

        // An agent can die without anyone calling `close`: it exits, or its transport fails.
        // Nothing on that path touched the lifecycle or the child, so the handle went on reporting
        // `Ready` while every request failed against a dead connection. Spawned rather than folded
        // into `close`, because the whole point is the path `close` never runs.
        //
        // One signal covers every end: the agent closing its output, a failed link, a queue budget
        // passed, and the handle itself going away.
        //
        // The task holds that signal and the child's shared reaper rather than the handle, so it
        // cannot outlive what it is watching: a session dropped without a close drops the handle,
        // which fires the signal, and this wakes and ends. A `ChildReaper` holds no connection, so
        // keeping one here cannot keep the connection alive.
        //
        // An explicit close has its own task which owns terminal settlement and status publication.
        // This watcher is only the no-close path where a peer disappeared on its own.
        tokio::spawn(async move {
            let host_cancelled = tokio::select! {
                () = connection_ended.cancelled() => false,
                // The host's shutdown signal winds down a session nobody asked to close, like a
                // peer that vanished. The connection stays weak here, so this arm cannot keep a
                // dropped session's child alive.
                () = host_cancel.cancelled() => true,
            };
            if close.is_started() {
                return;
            }
            // Admission closes before any await: a turn started now would run on a dead
            // connection and could still be writing its terminal after `Closed`.
            if let Some(state) = turn_state.upgrade() {
                state.close_turn_admission();
                // Every wake reason, so configuration stops being accepted on a session that has
                // ended; `close` still owns the shared close result.
                state.mark_peer_ended();
                // A host shutdown is the reason the turn ends, and its parked questions are
                // withdrawn the way `close` withdraws them. A vanished peer is not a host request,
                // so that path keeps its own reporting.
                if host_cancelled {
                    // Behind the start gate, as `close` and a native cancel are, so it never
                    // lands between a prompt's admission and its wire request.
                    let _starting = state.lock_turn_start();
                    state.begin_cancellation(mango_external_agents::CancelReason::Shutdown);
                }
            }
            // `Closing` first, and `Closed` only after the owned connection cleanup succeeds:
            // a connection that ended does not prove the agent process is gone.
            closing_state.set_status(mango_external_agents::SessionStatus::Closing);
            let cleanup = if let Some(connection) = watched_connection.upgrade() {
                connection.begin_shutdown(mango_external_agents::CancelReason::Shutdown);
                connection.wait_shutdown().await
            } else {
                // Dropping the last session handle is what woke this watcher, so no
                // `ConnectionHandle` remains to own the host process control. The watcher then
                // becomes the last owner and applies the same bounded cleanup.
                child_reaper
                    .reap(mango_external_agents::CancelReason::Shutdown)
                    .await
            };
            if cleanup.is_err() {
                return;
            }
            // `Closed` promises nothing more will happen, so the turn's terminal comes first. The
            // prompt task, or a close that took the turn over, writes it after the same cleanup
            // this watcher just joined, and only then releases the slot.
            if let Some(state) = turn_state.upgrade() {
                let settled = tokio::time::timeout(settle_limit, state.wait_for_no_turn()).await;
                drop(state);
                if settled.is_err() {
                    return;
                }
            }
            // A close that began while cleanup ran owns the status: it publishes `Closed` after
            // settling its turn, so publishing here as well would race it.
            if close.is_started() {
                return;
            }
            closing_state.set_status(mango_external_agents::SessionStatus::Closed);
        });
        Ok(Box::new(session))
    }

    async fn list_native_sessions(
        &self,
        host: &HostContext,
        query: SessionQuery,
    ) -> Result<SessionPage> {
        host.absolute_cwd()?;
        validate_listing_workspace(host, &query)?;
        self.refuse_below_floor_before_spawn(host, &self.executable, None)
            .await?;
        let spec =
            AcpSpec::ChildPipes(StdioSpec::new(self.profile.resolved_argv(&self.executable)));
        let launched =
            transport::connect(host, &spec, self.descriptor.vendor_environment_keys).await?;
        let session_id = SessionId::new("acp-listing");
        let opening = SessionSnapshot::opening(
            SessionIds {
                session_id: session_id.clone(),
                native_session_id: String::new(),
            },
            self.descriptor.identity.clone(),
            TransportSelection::new(Some(TransportKind::Acp), TransportKind::Acp),
            host.now(),
        )
        .with_configuration(ConfigurationState::unknown())
        .with_catalog(ConfigurationCatalog::empty());
        let snapshot = mango_external_agents::SessionState::new(Arc::clone(host.clock()), opening);
        let state = Arc::new(SessionState::new(
            session_id,
            host,
            Configuration::unknown(),
            snapshot,
        ));
        let connection = Arc::new(client::drive(launched, state));
        let mut connection = client::ConnectionShutdownGuard::new(connection);
        let page = async {
            let handshake = self.initialize(connection.connection(), host).await?;
            crate::session::list_sessions(
                connection.connection(),
                &self.profile,
                host,
                &handshake.capabilities,
                query,
            )
            .await
        }
        .await;
        let cleanup = connection
            .shutdown(mango_external_agents::CancelReason::Requested)
            .await;
        match cleanup {
            Err(cleanup) => Err(cleanup),
            Ok(()) => page,
        }
    }
}

/// What the handshake established.
struct Handshake {
    capabilities: AgentCapabilities,
}

/// What opening or resuming produced.
struct Opened {
    session_id: AcpSessionId,
    resumed: bool,
    fallback_reason: Option<String>,
    modes: Option<SessionModeState>,
    config_options: Option<Vec<agent_client_protocol_schema::v1::SessionConfigOption>>,
    catalog_revision: u64,
}

impl AcpHarness {
    /// Applies the profile's `minimum_version`, and the host's cancellation, before any agent
    /// process is started.
    ///
    /// Nothing is probed for a profile that pins no floor, which is every built-in one. Otherwise
    /// the version is the host's receipt when it vouches for the executable being launched (see
    /// [`vouched_version`]) and one run of the profile's version argv when it does not. A version
    /// that cannot be read or compared is `Unknown` and proceeds; an executable that cannot be
    /// launched is left for the agent launch that follows to report. ACP has no handshake check to
    /// fall back on, so this is the only gate.
    ///
    /// The cancel token is read after the probe, so a shutdown that arrived while a silent binary
    /// held the probe open does not go on to start the agent.
    ///
    /// # Errors
    ///
    /// [`Error::Cancelled`] when the host was shut down, and [`Error::VersionGate`] when the
    /// version is readable and below the floor.
    async fn refuse_below_floor_before_spawn(
        &self,
        host: &HostContext,
        executable: &ExecutablePath,
        receipt: Option<&DiscoveryReceipt>,
    ) -> Result<()> {
        let Some(minimum) = self.profile.minimum_version.as_deref() else {
            return Ok(());
        };
        let version = match vouched_version(receipt, executable) {
            Some(version) => Some(version),
            None => {
                let argv = self.profile.resolved_version_argv(executable);
                if argv.is_empty() {
                    return Ok(());
                }
                match run_version(host, &self.descriptor, argv).await {
                    Ok(version) => version,
                    // Missing or not startable alike: the agent launch that follows reports the
                    // launcher's own error, so the floor is not enforced on a probe that never ran.
                    Err(error)
                        if error.cleanup_control().is_none()
                            && matches!(
                                error.cause(),
                                Error::Launch { .. } | Error::ProgramNotFound { .. }
                            ) =>
                    {
                        return Ok(());
                    }
                    Err(error) => return Err(error),
                }
            }
        };
        if host.cancel().is_cancelled() {
            return Err(Error::Cancelled {
                reason: mango_external_agents::CancelReason::Shutdown,
            }
            .with_dispatch(mango_external_agents::Dispatch::NotSubmitted));
        }
        match gate(version.as_deref(), Some(minimum)) {
            GateVerdict::VersionTooOld { found, minimum } => {
                Err(Error::VersionGate { found, minimum })
            }
            _ => Ok(()),
        }
    }

    /// The handshake and the session, as one fallible step the caller can tear down after.
    async fn handshake_and_open(
        &self,
        connection: &Arc<client::ConnectionHandle>,
        connection_state: &client::SessionState,
        host: &HostContext,
        request: &OpenSession,
    ) -> Result<(Handshake, Opened)> {
        let handshake = self.initialize(connection, host).await?;
        // The working directory is the host's authorised one and nothing wider: the library has no
        // other directory it is allowed to name to an agent.
        let opened = self
            .open(
                connection,
                connection_state,
                request,
                &handshake,
                host.cwd().to_path_buf(),
            )
            .await?;
        Ok((handshake, opened))
    }

    /// Applies the profile-owned mode and the requested catalog settings to a freshly opened session.
    ///
    /// Every refusal closes the session first, so the child never outlives a failed open.
    async fn configure_opened_session(
        &self,
        session: &AcpSession,
        configuration: &Configuration,
        modes: Option<&SessionModeState>,
        request: &OpenSession,
    ) -> Result<()> {
        // Set only when the profile knows the agent's own id for the level *and* the agent
        // advertised it. A mode this agent never offered is a refusal rather than a request it would
        // reject mid-session.
        if let Err(error) = self.apply_mode(session, configuration, modes).await {
            // Closing the session rather than the connection alone: a session that exists on the
            // agent's side and is about to be dropped on ours is a session to end, and `close` is
            // what withdraws its pending questions and ends the child.
            session
                .close(mango_external_agents::CloseReason::Requested)
                .await?;
            return Err(error);
        }

        // `apply_mode` already established the profile-owned permission pair. Sending it through
        // the option path again performs a second `session/set_mode` for no new state, so only
        // negotiate catalog-backed settings here.
        let mut options = request.configuration.clone();
        options.level = mango_external_agents::ConfigurationChange::Keep;
        options.routing = mango_external_agents::ConfigurationChange::Keep;
        if !options.is_empty() {
            let outcome = match session.configure_session(options).await {
                Ok(outcome) => outcome,
                Err(error) => {
                    session
                        .close(mango_external_agents::CloseReason::Requested)
                        .await?;
                    return Err(error);
                }
            };
            if !outcome.is_complete() {
                session
                    .close(mango_external_agents::CloseReason::Requested)
                    .await?;
                return Err(Error::HostConfiguration {
                    expected: "every requested ACP session configuration option to be supported",
                    received: String::from("a configuration option the agent did not accept"),
                });
            }
        }
        Ok(())
    }

    /// Tells the agent which of its own modes to run in, when the profile knows one.
    async fn apply_mode(
        &self,
        session: &AcpSession,
        configuration: &Configuration,
        modes: Option<&SessionModeState>,
    ) -> Result<()> {
        let Some(mode) = self.mode_for(configuration, modes)? else {
            return Ok(());
        };
        session.set_mode(&mode).await
    }

    async fn initialize(
        &self,
        connection: &Arc<client::ConnectionHandle>,
        host: &HostContext,
    ) -> Result<Handshake> {
        let client = host.client_info();
        let response = self
            .request(
                connection,
                InitializeRequest::new(ProtocolVersion::V1)
                    .client_capabilities(Self::client_capabilities())
                    // The host's own name, never the library's: an agent reading its logs should see
                    // which product launched it.
                    .client_info(Implementation::new(
                        client.name.clone(),
                        client.version.clone(),
                    )),
            )
            .await?;

        if response.protocol_version != ProtocolVersion::V1 {
            // A version this harness does not speak is refused before a session exists. Negotiating
            // down would mean sending v1 messages to an agent that answered something else.
            return Err(Error::Protocol {
                expected: format!("protocol version {}", ProtocolVersion::V1.as_u16()),
                received: response.protocol_version.as_u16().to_string(),
            });
        }
        Ok(Handshake {
            capabilities: response.agent_capabilities,
        })
    }

    async fn open(
        &self,
        connection: &Arc<client::ConnectionHandle>,
        connection_state: &client::SessionState,
        request: &OpenSession,
        handshake: &Handshake,
        cwd: std::path::PathBuf,
    ) -> Result<Opened> {
        let mcp_servers = map_mcp_servers(&request.mcp_servers, &handshake.capabilities)?;
        let Some(resume) = &request.resume else {
            return self
                .new_session(connection, connection_state, cwd, mcp_servers)
                .await;
        };

        if !handshake.capabilities.load_session {
            if resume.mode == ResumeMode::Fallback {
                let mut opened = self
                    .new_session(connection, connection_state, cwd, mcp_servers)
                    .await?;
                opened.fallback_reason = Some(String::from(
                    "the ACP agent did not advertise loadSession for the requested resume",
                ));
                return Ok(opened);
            }
            return Err(Error::not_supported(
                mango_external_agents::Capability::Resume,
            ));
        }

        // Bound before the request, so a replay naming any other session is refused while this one
        // loads; a fallback below abandons it before opening a fresh one.
        connection_state.bind_native_session(AcpSessionId::new(resume.native_session_id.clone()));
        let (catalog_revision, sent) = connection_state.with_catalog_revision(|revision| {
            let sent = client::submit(
                connection,
                LoadSessionRequest::new(
                    AcpSessionId::new(resume.native_session_id.clone()),
                    cwd.clone(),
                )
                .mcp_servers(mcp_servers.clone()),
            );
            (revision, sent)
        });
        let loaded = client::await_sent(connection, &self.profile, sent?).await;
        match loaded {
            Ok(loaded) => Ok(Opened {
                session_id: AcpSessionId::new(resume.native_session_id.clone()),
                resumed: true,
                fallback_reason: None,
                modes: loaded.modes,
                config_options: loaded.config_options,
                catalog_revision,
            }),
            Err(error) if resume.mode == ResumeMode::Strict => Err(error),
            // Fallback: a fresh conversation, and the host is told why rather than left to notice
            // that its history disappeared.
            Err(error) if resume_failure_is_conclusive(&error) => {
                let reason = resume_fallback_reason(
                    agent_client_protocol_schema::v1::AGENT_METHOD_NAMES.session_load,
                    &error,
                );
                connection_state.abandon_native_session();
                let mut opened = self
                    .new_session(connection, connection_state, cwd, mcp_servers)
                    .await?;
                opened.fallback_reason = Some(reason);
                Ok(opened)
            }
            Err(error) => Err(error),
        }
    }

    async fn new_session(
        &self,
        connection: &Arc<client::ConnectionHandle>,
        connection_state: &client::SessionState,
        cwd: std::path::PathBuf,
        mcp_servers: Vec<AcpMcpServer>,
    ) -> Result<Opened> {
        let (catalog_revision, sent) = connection_state.with_catalog_revision(|revision| {
            let sent = client::submit(
                connection,
                NewSessionRequest::new(cwd).mcp_servers(mcp_servers),
            );
            (revision, sent)
        });
        let response = client::await_sent(connection, &self.profile, sent?).await?;
        Ok(Opened {
            session_id: response.session_id,
            resumed: false,
            fallback_reason: None,
            modes: response.modes,
            config_options: response.config_options,
            catalog_revision,
        })
    }

    /// Sends one handshake request under the host's deadline.
    async fn request<Request>(
        &self,
        connection: &Arc<client::ConnectionHandle>,
        request: Request,
    ) -> Result<Request::Response>
    where
        Request: client::AgentRequest,
    {
        client::send(connection, &self.profile, request).await
    }

    /// The agent's own mode id for this configuration, when one has to be sent.
    ///
    /// # Errors
    ///
    /// [`Error::Protocol`] when the profile names a mode the agent did not advertise: sending it
    /// would be refused mid-session, and the level a host asked for would silently not apply.
    fn mode_for(
        &self,
        configuration: &Configuration,
        modes: Option<&SessionModeState>,
    ) -> Result<Option<String>> {
        let Some(wanted) = configuration
            .level
            .and_then(|level| self.profile.modes.for_level(level))
        else {
            return Ok(None);
        };
        let advertised = modes.is_some_and(|state| {
            state
                .available_modes
                .iter()
                .any(|mode| mode.id.to_string() == wanted)
        });
        if !advertised {
            return Err(Error::Protocol {
                // The relationship, never the id: a mode id is this profile's own string, which
                // `AcpProfile::custom` lets a host write, and `Error::Protocol` renders `expected`
                // verbatim. The host holds the mode table it supplied and the level it asked for.
                expected: String::from(
                    "an agent advertising the mode this profile maps the requested level to",
                ),
                received: format!(
                    "{:?}",
                    modes.map(|state| state
                        .available_modes
                        .iter()
                        .map(|mode| mode.id.to_string())
                        .collect::<Vec<_>>())
                ),
            });
        }
        Ok(Some(String::from(wanted)))
    }
}

/// ACP reserves `-32000` for authentication. This harness recognizes `-32002` only as the
/// established stale-session reply used by the pinned agent profiles; every transport, timeout,
/// authentication, malformed response, and retryable vendor failure remains a failed resume.
fn resume_failure_is_conclusive(error: &Error) -> bool {
    matches!(
        error.cause(),
        Error::Vendor(vendor)
            if vendor.request_id.as_deref() == Some(agent_client_protocol_schema::v1::AGENT_METHOD_NAMES.session_load)
                && vendor.vendor_code.as_deref() == Some("-32002")
    )
}

/// The most output a version probe reads before it stops looking for a version.
///
/// A real `--version` prints one line; 64 KiB leaves room for a banner far longer than any agent
/// prints. Past it the probe reports no version rather than reading for the whole request timeout.
const VERSION_PROBE_MAX_BYTES: usize = 64 * 1024;

/// The version a host's receipt vouches for, when it vouches for the executable that will launch.
///
/// A receipt is the host's word about one exact executable, so it is believed only when the
/// receipt names a resolved path, the launch uses that same resolved path, and the receipt carries
/// a version. The core has already checked the receipt's freshness and its host-measured
/// fingerprints. A receipt without a path (a `PATH` lookup, which can resolve to a different file
/// within the receipt's window), for another path, or without a version vouches for nothing here
/// and the caller probes.
fn vouched_version(
    receipt: Option<&DiscoveryReceipt>,
    executable: &ExecutablePath,
) -> Option<String> {
    let receipt = receipt?;
    let launched = executable.get()?;
    if receipt.discovery.executable.as_ref() != Some(launched) {
        return None;
    }
    receipt.discovery.version.clone()
}

/// Runs the profile's version argv and returns the version it printed, if it printed one within
/// [`VERSION_PROBE_MAX_BYTES`].
///
/// The child is owned by a [`ProcessCleanupGuard`] from the moment it exists: it is stopped and
/// reaped on every way out, including this future being dropped, and a stop that fails comes back
/// as [`Error::CleanupRequired`] carrying the host's process control. The whole probe is bounded by
/// the host's `request_timeout` plus that stop.
async fn run_version(
    host: &HostContext,
    descriptor: &HarnessDescriptor,
    argv: Vec<String>,
) -> Result<Option<String>> {
    let process = host
        .launcher()
        .spawn(LaunchSpec {
            argv,
            cwd: host.cwd().to_path_buf(),
            env: host.child_environment(descriptor.vendor_environment_keys),
            // A version probe writes nothing: a child with a stdin nobody closes is a child that
            // may wait for input instead of printing a version and exiting.
            stdin: false,
            hide_window: true,
        })
        .await?;
    let cleanup = ProcessCleanupGuard::new(
        process.control,
        *host.limits(),
        mango_external_agents::CancelReason::Shutdown,
    );

    let mut lines = LineStream::new(process.stdout, probe_line_limits(host.limits().line));
    // Bounded by the host's own request timeout: an agent that prints nothing and does not exit must
    // not hold a discovery open.
    let read = tokio::time::timeout(
        host.limits().request_timeout,
        first_version(&mut lines, VERSION_PROBE_MAX_BYTES),
    )
    .await;

    // The child is ended either way: a probe that left one running would leak a process per probe.
    cleanup.finish().await?;
    match read {
        Ok(result) => result,
        Err(_) => Ok(None),
    }
}

/// The host's line limits, with one line held to the probe's cap.
///
/// The byte count in [`first_version`] only sees complete lines. Capping a line here stops an agent
/// that never prints a newline from being buffered up to the host's own (larger) line limit.
fn probe_line_limits(limits: LineLimits) -> LineLimits {
    LineLimits {
        max_line_bytes: limits.max_line_bytes.min(VERSION_PROBE_MAX_BYTES),
        ..limits
    }
}

/// The first version found in `lines`, or `None` when the stream ends, passes `max_bytes`
/// (terminators counted) or overruns the stream's line limit without one.
///
/// Each line is parsed once. [`version::parse`] takes the first version-shaped token of whitespace
/// separated text and a line break is whitespace, so the first line that holds one yields the same
/// answer as parsing everything read so far, at a cost linear in the output.
async fn first_version(lines: &mut LineStream, max_bytes: usize) -> Result<Option<String>> {
    let mut read = 0_usize;
    loop {
        let line = match lines.next_line().await {
            Ok(Some(line)) => line,
            Ok(None) => return Ok(None),
            // A line past the stream's limit is more output than the probe reads, which is the
            // same answer as passing `max_bytes`.
            Err(Error::LimitExceeded { .. }) => return Ok(None),
            Err(error) => return Err(error),
        };
        // Parsed before the cap is checked: a line that starts inside the first `max_bytes` and
        // ends past them is read whole (a line is itself held to the cap by `probe_line_limits`).
        if let Some(found) = version::parse(&line) {
            return Ok(Some(found));
        }
        read = read.saturating_add(line.len() + 1);
        if read > max_bytes {
            return Ok(None);
        }
    }
}

/// Whether a reported version clears the floor a profile pinned.
fn gate(version: Option<&str>, minimum: Option<&str>) -> GateVerdict {
    let Some(version) = version else {
        // It started and printed something unreadable. Not a refusal: an agent that changed the
        // shape of `--version` is not an agent that stopped working, and a host may still try.
        return GateVerdict::Unknown;
    };
    let Some(minimum) = minimum else {
        return GateVerdict::Usable;
    };
    match version::compare(version, minimum) {
        Comparison::AtLeast => GateVerdict::Usable,
        Comparison::Below => GateVerdict::VersionTooOld {
            found: version.to_owned(),
            minimum: minimum.to_owned(),
        },
        Comparison::Unknown => GateVerdict::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::{
        AcpHarness, VERSION_PROBE_MAX_BYTES, ceiling, first_version, gate, is_mcp_stdio_argument,
        probe_line_limits,
    };
    use mango_external_agents::{
        ByteSource, Capabilities, CapabilityCeiling, GateVerdict, Harness, LineLimits, LineStream,
        Result,
    };

    /// An agent that writes chunks forever and never prints a newline.
    struct UnterminatedOutput {
        chunks_served: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    #[async_trait::async_trait]
    impl ByteSource for UnterminatedOutput {
        async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>> {
            self.chunks_served
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(Some(vec![b'x'; 8 * 1024]))
        }
    }

    /// Antigravity CLI 1.5.25 answers `initialize` with snake_case copies of two members
    /// (`load_session`, `session_capabilities`) beside the camelCase ones, plus `auth` and a
    /// vendor `_meta`. The pinned schema crate has to ignore the copies rather than refuse the
    /// handshake, and the camelCase members have to be the ones read.
    #[test]
    fn an_initialize_with_snake_case_duplicates_reads_the_camel_case_members() {
        // The `result` of a live `agy acp` handshake on 2026-12-06, verbatim but for `authMethods`
        // shortened to one entry (the list is not read here).
        let result = serde_json::json!({
            "protocolVersion": 1,
            "agentCapabilities": {
                "loadSession": true,
                "load_session": true,
                "promptCapabilities": {"image": true, "audio": false, "embeddedContext": true},
                "sessionCapabilities": {
                    "resume": {}, "close": {}, "load": {}, "list": {},
                    "additionalDirectories": {}, "fork": {}
                },
                "session_capabilities": {
                    "resume": {}, "close": {}, "load": {}, "list": {},
                    "additionalDirectories": {}, "fork": {}
                },
                "auth": {"logout": {}},
                "_meta": {"antigravity": {"tier": true, "systemPrompt": {"append": true}, "autoReview": true}}
            },
            "agentInfo": {"name": "Antigravity ACP Server", "version": "1.5.25"},
            "authMethods": [
                {"id": "oauth-personal", "name": "Log in with Google", "description": "Log in with your Google account"}
            ]
        });
        let response: agent_client_protocol_schema::v1::InitializeResponse =
            serde_json::from_value(result).unwrap_or_else(|error| {
                panic!("expected an InitializeResponse | received a refusal: {error}")
            });
        let capabilities = AcpHarness::capabilities_from(&response.agent_capabilities);
        assert!(
            capabilities.resume && capabilities.images && capabilities.session_listing,
            "expected resume, images and session listing from the camelCase members | received {capabilities:?}"
        );
    }

    /// MCP arguments are the server's own argv, so its flags are legitimate there.
    #[test]
    fn an_mcp_argument_may_start_with_a_dash() {
        for argument in [
            "--stdio",
            "-y",
            "--port=1",
            "-",
            "--",
            "plain",
            "@scope/pkg",
        ] {
            assert!(
                is_mcp_stdio_argument(argument),
                "expected MCP argument {argument:?} accepted | received refused"
            );
        }
    }

    /// Only the leading dash is relaxed; every other refusal of the argv rule still applies.
    #[test]
    fn an_mcp_argument_keeps_the_length_and_character_rules() {
        let over_by_one = format!("-{}", "a".repeat(128));
        let exactly_full = format!("-{}", "a".repeat(127));
        let refused = [
            String::new(),
            String::from("--std\u{0}io"),
            String::from("--bad\nline"),
            String::from("-\u{202e}rtl"),
            String::from("--\u{1b}[31m"),
            over_by_one,
        ];
        for argument in &refused {
            assert!(
                !is_mcp_stdio_argument(argument),
                "expected MCP argument {argument:?} refused | received accepted"
            );
        }
        assert!(
            is_mcp_stdio_argument(&exactly_full),
            "expected a 128 code point dash-led MCP argument accepted | received refused"
        );
    }

    /// The relaxation is local to MCP: the values that enter a vendor's argv still cannot look
    /// like an option.
    #[test]
    fn the_core_argv_rule_still_refuses_a_leading_dash() {
        for value in ["--x", "-y", "--stdio"] {
            assert!(
                !mango_external_agents::normalize::is_argv_value(value),
                "expected core argv value {value:?} refused | received accepted"
            );
        }
    }

    #[test]
    fn the_probe_holds_one_line_to_its_cap_without_loosening_the_hosts_limits() {
        let limits = probe_line_limits(LineLimits::default());
        assert_eq!(limits.max_line_bytes, VERSION_PROBE_MAX_BYTES);
        assert_eq!(
            limits.max_buffered_bytes,
            LineLimits::default().max_buffered_bytes
        );
        let tight = LineLimits {
            max_line_bytes: 100,
            max_buffered_bytes: 200,
        };
        assert_eq!(probe_line_limits(tight), tight);
    }

    /// An agent that writes these chunks, in order, then ends its output.
    struct ScriptedOutput {
        chunks: std::collections::VecDeque<Vec<u8>>,
    }

    #[async_trait::async_trait]
    impl ByteSource for ScriptedOutput {
        async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>> {
            Ok(self.chunks.pop_front())
        }
    }

    #[tokio::test]
    async fn a_version_that_starts_a_line_crossing_the_cap_is_still_read() {
        let filler = "banner line\n".repeat((VERSION_PROBE_MAX_BYTES - 1_000) / 12);
        let crossing = format!("cursor-agent 2026.09.10 {}\n", "y".repeat(2_000));
        let source = ScriptedOutput {
            chunks: [filler.into_bytes(), crossing.into_bytes()].into(),
        };
        let mut lines = LineStream::new(Box::new(source), probe_line_limits(LineLimits::default()));
        let found = first_version(&mut lines, VERSION_PROBE_MAX_BYTES).await;
        assert!(
            matches!(&found, Ok(Some(version)) if version == "2026.09.10"),
            "expected Ok(Some(\"2026.09.10\")) from a version inside the first {VERSION_PROBE_MAX_BYTES} bytes | received {found:?}"
        );
    }

    #[tokio::test]
    async fn an_unterminated_line_stops_the_probe_at_its_cap_with_no_version() {
        let served = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let source = UnterminatedOutput {
            chunks_served: served.clone(),
        };
        let mut lines = LineStream::new(Box::new(source), probe_line_limits(LineLimits::default()));
        let found = first_version(&mut lines, VERSION_PROBE_MAX_BYTES).await;
        let chunks = served.load(std::sync::atomic::Ordering::SeqCst);
        assert!(
            matches!(found, Ok(None)),
            "expected Ok(None) for output that never ends a line | received {found:?}"
        );
        assert!(
            chunks * 8 * 1024 <= VERSION_PROBE_MAX_BYTES + 8 * 1024,
            "expected at most {VERSION_PROBE_MAX_BYTES} bytes plus one chunk read | received {} bytes",
            chunks * 8 * 1024
        );
    }

    #[test]
    fn a_harness_is_named_by_its_profile() {
        let harness = AcpHarness::builtin("cursor").expect("expected the cursor profile");
        assert_eq!(harness.descriptor().id().as_str(), "acp:cursor");
        assert_eq!(harness.descriptor().transports.len(), 1);
    }

    #[test]
    fn one_harness_per_builtin_profile_is_ready_to_register() {
        let harnesses = AcpHarness::builtins();
        assert_eq!(harnesses.len(), crate::profile::builtin_profiles().len());
        mango_external_agents::HarnessRegistry::new(harnesses)
            .expect("expected distinct kinds, received a duplicate");
    }

    /// The capabilities ACP v1 has no surface for. A ceiling that claimed them would make every
    /// discovery a promise the dialect cannot keep.
    #[test]
    fn the_ceiling_claims_nothing_acp_v1_has_no_surface_for() {
        let ceiling = ceiling();
        assert!(!ceiling.steering, "session/prompt is one request per turn");
        assert!(!ceiling.model_catalog, "session/new takes no model");
        assert!(!ceiling.native_review);
        assert!(!ceiling.account_usage);
        assert!(
            ceiling.mcp_passthrough,
            "ACP v1 carries MCP servers on session setup"
        );
        assert!(
            !ceiling.questions,
            "no vendor surface asks a question distinct from a permission"
        );
        assert!(
            ceiling.session_configuration,
            "ACP v1 sets live session config options"
        );
        assert!(
            ceiling.configuration_catalog,
            "ACP v1 returns a live option catalog"
        );
        assert!(ceiling.within(&Capabilities::all()));
        assert!(
            CapabilityCeiling::new(ceiling)
                .capabilities()
                .within(&Capabilities::all())
        );
    }

    /// Nobody has pinned a floor for any built-in profile, so a version that cannot be read must not
    /// gate an agent that might work.
    #[test]
    fn an_unreadable_version_is_unknown_rather_than_a_refusal() {
        assert_eq!(gate(None, None), GateVerdict::Unknown);
        assert_eq!(gate(None, Some("1.0.0")), GateVerdict::Unknown);
        assert_eq!(gate(Some("nightly"), Some("1.0.0")), GateVerdict::Unknown);
    }

    #[test]
    fn a_version_is_gated_only_against_a_floor_the_profile_pinned() {
        assert_eq!(gate(Some("0.1.0"), None), GateVerdict::Usable);
        assert_eq!(gate(Some("2.0.0"), Some("1.0.0")), GateVerdict::Usable);
        assert_eq!(
            gate(Some("0.9.0"), Some("1.0.0")),
            GateVerdict::VersionTooOld {
                found: String::from("0.9.0"),
                minimum: String::from("1.0.0"),
            }
        );
    }

    /// The host owns files and terminals. An agent that could ask this client to write one would be
    /// asking the library to act on the host's filesystem on a third party's instruction.
    #[test]
    fn the_client_declines_every_filesystem_and_terminal_capability() {
        let capabilities = AcpHarness::client_capabilities();
        assert!(!capabilities.fs.read_text_file);
        assert!(!capabilities.fs.write_text_file);
        assert!(!capabilities.terminal);
    }

    /// Advertising elicitation is a promise to render an arbitrary JSON-schema form and to return
    /// whatever fields it names, including one named `password`. This library renders no forms and
    /// collects no secrets, so the capability stays unadvertised — and an agent reads that as the
    /// refusal it is. Pinned here because the decision is invisible in the wire frame: the field is
    /// simply absent, and a future `ClientCapabilities::default()` that started advertising it would
    /// turn a refusal into a promise with no other test noticing.
    #[test]
    fn the_client_advertises_no_elicitation_surface_of_any_mode() {
        let capabilities = AcpHarness::client_capabilities();
        assert!(
            capabilities.elicitation.is_none(),
            "expected no elicitation capability, received {:?}",
            capabilities.elicitation
        );
        let advertised =
            serde_json::to_value(&capabilities).expect("expected serialisable capabilities");
        assert!(
            advertised.get("elicitation").is_none_or(Value::is_null),
            "expected the wire frame to carry no elicitation member, received {advertised}"
        );
    }

    fn receipt(
        executable: Option<&str>,
        version: Option<&str>,
    ) -> mango_external_agents::DiscoveryReceipt {
        mango_external_agents::DiscoveryReceipt::new(
            mango_external_agents::HarnessId::new("acp:fake").expect("expected a harness id"),
            mango_external_agents::Discovery {
                executable: executable.map(std::path::PathBuf::from),
                version: version.map(str::to_owned),
                ..mango_external_agents::Discovery::not_installed()
            },
            std::time::SystemTime::now(),
        )
    }

    #[test]
    fn a_receipt_vouches_only_for_the_resolved_path_it_probed() {
        let launched = mango_external_agents::ExecutablePath::resolved("/opt/fake/bin/fake");
        let cases = [
            (Some("/opt/fake/bin/fake"), Some("2.1.0"), Some("2.1.0")),
            (Some("/opt/fake/bin/fake"), None, None),
            (Some("/usr/bin/fake"), Some("2.1.0"), None),
            (None, Some("2.1.0"), None),
        ];
        for (path, version, expected) in cases {
            let received = super::vouched_version(Some(&receipt(path, version)), &launched);
            assert_eq!(
                received.as_deref(),
                expected,
                "expected {expected:?} for a receipt of {path:?} at {version:?} | received {received:?}"
            );
        }
    }

    #[test]
    fn a_launch_by_program_name_is_never_vouched_for() {
        let received = super::vouched_version(
            Some(&receipt(Some("/opt/fake/bin/fake"), Some("2.1.0"))),
            &mango_external_agents::ExecutablePath::default(),
        );
        assert_eq!(
            received, None,
            "expected no vouched version for a PATH lookup | received {received:?}"
        );
        assert_eq!(
            super::vouched_version(None, &mango_external_agents::ExecutablePath::resolved("/x")),
            None
        );
    }
}
