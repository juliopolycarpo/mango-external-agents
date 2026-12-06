//! One profile per ACP agent: its argv, its floor, its documented login command, its quirks.
//!
//! Every agent here speaks the same protocol, so the harness is one implementation. What differs
//! is everything *around* the protocol — how the agent is spelled on a command line, what
//! `--version` prints, which document a host's disclosure has to link, and which mode ids (if any)
//! its `session/new` advertises. That is what a profile carries, and it is data rather than code so
//! adding an agent is a table entry rather than a new harness.
//!
//! The set is open on purpose: [`AcpProfile::custom`] takes a host's own argv, and an ACP agent
//! nobody has heard of yet speaks the same v1 wire as the ones with a built-in entry.
//!
//! # Verified and unverified
//!
//! [`AcpProfile::is_verified`] says whether the entry was driven against the agent actually
//! running on a machine, and [`AcpProfile::evidence`] says what backs that answer: which build was
//! checked, on what day, how, and where the evidence is in this repository. A claim whose evidence
//! was a source comment is a claim nobody can check, so the comment is the record.
//!
//! It is a list because one profile can hold more than one kind of evidence — a live run and a
//! committed handshake are different facts about the same agent, and neither replaces the other.
//! Three levels, and the difference between the last two is the whole reason this is a record
//! rather than a flag:
//!
//! - **Verified** — [`VerificationMethod::LiveSession`]: `tests/smoke.rs` drove the installed
//!   agent and a session opened, answered and closed. `cursor`, `grok` and `antigravity` are the three.
//! - **Captured** — [`VerificationMethod::CommittedCapture`]: a capture committed under
//!   `fixtures/` proves the handshake this profile's argv produces and nothing past it. `opencode`,
//!   `codex-acp` and `claude-agent-acp` carry this alone, and none is verified: their captures opened
//!   no session.
//! - **Neither** — no evidence at all. A documented entry nobody has run. It is offered, a host
//!   can say so in its own interface, and nothing here pretends otherwise.

use std::sync::Arc;

use mango_external_agents::permission::{
    ApprovalRouting, ConfigurationVerdict, PermissionLevel, PermissionMatrix, UnsupportedReason,
};
use mango_external_agents::{ProfileId, VendorInfo};

/// The agent's own mode ids for the three permission levels, when a profile knows them.
///
/// ACP v1's one documented lever for "what may this agent do" is `session/set_mode` over the mode
/// ids the agent itself advertised in `session/new`. The ids are the agent's, not the protocol's,
/// so they live per profile and every one of them is `None` until a capture proves otherwise.
///
/// What an absent id means is different per level, and the difference is the whole reason this is
/// three fields rather than a flag — see [`matrix`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SessionModeIds {
    /// The mode where the agent may read and answer and nothing else.
    pub read_only: Option<&'static str>,
    /// The mode where it acts but asks first.
    pub default: Option<&'static str>,
    /// The mode where it acts without asking.
    pub full_access: Option<&'static str>,
}

impl SessionModeIds {
    /// No mode ids known for this agent.
    pub const UNKNOWN: Self = Self {
        read_only: None,
        default: None,
        full_access: None,
    };

    /// The agent's own id for `level`, when this profile knows one.
    #[must_use]
    pub const fn for_level(&self, level: PermissionLevel) -> Option<&'static str> {
        match level {
            PermissionLevel::ReadOnly => self.read_only,
            PermissionLevel::Default => self.default,
            PermissionLevel::FullAccess => self.full_access,
        }
    }
}

/// How a profile's entry was checked against the agent it describes.
///
/// The two are not degrees of the same check. A live session is the agent doing the thing this
/// library asks of it; a committed capture is its handshake, recorded, and says nothing about what
/// happens after `initialize`. Only the first earns [`AcpProfile::is_verified`].
///
/// Closed against a third kind, of which there are already candidates: a captured *turn* rather
/// than a handshake, a vendor's own documented statement, a third-party attestation. A host does
/// not have to match on this at all — [`AcpProfile::is_verified`] is the boolean — so closing it
/// costs nothing now and cannot be done at all once the crate is published.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum VerificationMethod {
    /// `tests/smoke.rs` drove the installed agent: a session opened, answered and closed.
    LiveSession,
    /// A capture committed under `fixtures/`, which proves the handshake and nothing past it.
    CommittedCapture,
}

/// What backs a profile's claim about the agent it describes.
///
/// The fields are the questions somebody re-checking an entry has to answer anyway: against which
/// build, on which day, how, and where they can read the result. A source comment answered them
/// for a reader and for nobody else — no test could assert on it, and it drifted silently when the
/// profile beside it changed.
///
/// # Example
///
/// ```
/// use mango_agent_acp::VerificationMethod;
///
/// let cursor = mango_agent_acp::builtin_profile("cursor").expect("a built-in profile");
/// let live = cursor.evidence.first().expect("cursor was driven against its own agent");
/// assert_eq!(live.method, VerificationMethod::LiveSession);
/// assert_eq!(live.agent_version, "2026.09.10-fd3934a");
/// assert!(cursor.is_verified());
///
/// let opencode = mango_agent_acp::builtin_profile("opencode").expect("a built-in profile");
/// let captured = opencode.evidence.first().expect("opencode has a committed capture");
/// assert_eq!(captured.method, VerificationMethod::CommittedCapture);
/// assert!(!opencode.is_verified(), "a handshake is not a session");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct VerificationEvidence {
    /// The build that was checked, as the agent's own version surface prints it.
    pub agent_version: &'static str,
    /// The day the check ran, as `YYYY-MM-DD`.
    pub checked_on: &'static str,
    /// What the check was.
    pub method: VerificationMethod,
    /// Where the result is, as a path from the root of this repository.
    pub source: &'static str,
}

impl VerificationEvidence {
    /// One recorded check, for a host registering a profile of its own.
    ///
    /// The constructor exists because the struct is closed: a later field — who ran it, which
    /// protocol version was negotiated — must not stop a host's own profile compiling. Every
    /// argument is `&'static str` because a record is written in source beside the profile it
    /// backs, never assembled at runtime from something a vendor said.
    ///
    /// # Example
    ///
    /// ```
    /// use mango_agent_acp::{VerificationEvidence, VerificationMethod};
    ///
    /// let checked = VerificationEvidence::new(
    ///     "1.4.2",
    ///     "2026-09-19",
    ///     VerificationMethod::LiveSession,
    ///     "tests/my_agent_smoke.rs",
    /// );
    /// assert_eq!(checked.method, VerificationMethod::LiveSession);
    /// ```
    #[must_use]
    pub const fn new(
        agent_version: &'static str,
        checked_on: &'static str,
        method: VerificationMethod,
        source: &'static str,
    ) -> Self {
        Self {
            agent_version,
            checked_on,
            method,
            source,
        }
    }
}

/// Everything about one ACP agent that is not the protocol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcpProfile {
    /// How this profile is named, which is also half of its [`HarnessId`](mango_external_agents::HarnessId).
    pub id: ProfileId,
    /// A name for a person, for a picker row.
    pub display_name: String,
    /// Who owns the CLI, and the documents a host's disclosure links.
    pub vendor: VendorInfo,
    /// The argv that starts the agent in ACP mode. `argv[0]` is replaced by
    /// [`OpenSession::executable`](mango_external_agents::OpenSession) when the host resolved one.
    pub argv: Vec<String>,
    /// The argv that prints a version, for the probe.
    pub version_argv: Vec<String>,
    /// The oldest build this profile drives, when one is pinned.
    ///
    /// `None` means no floor is claimed: an agent whose release history nobody has checked is
    /// better driven with an unknown gate than refused by a number somebody invented.
    pub minimum_version: Option<String>,
    /// The agent's own login command, verbatim, for a host to show a person.
    ///
    /// Text, never something the library runs. An agent with no login command of its own carries
    /// [`None`] and the host says what it can.
    pub login_hint: Option<String>,
    /// Where this agent's ACP mode is documented.
    pub docs_url: &'static str,
    /// The agent's own mode ids, when a capture proved them.
    pub modes: SessionModeIds,
    /// Vendor-documented environment variables that survive the allowlist.
    pub vendor_environment_keys: &'static [&'static str],
    /// Every check anybody ran against the agent actually running, in the order they were added.
    ///
    /// Empty is a documented entry nobody has driven. Read the boolean through
    /// [`is_verified`](AcpProfile::is_verified): evidence is not the same claim as verification,
    /// because a committed handshake capture is evidence and is not a session.
    pub evidence: Vec<VerificationEvidence>,
}

impl AcpProfile {
    /// A profile for an agent the built-in table does not know.
    ///
    /// The host supplies the argv, because the library will not guess one, and the
    /// [`VendorInfo`] — a host driving somebody else's agent is the party that has to name whose
    /// terms its users are under, and the library has no way to find out.
    ///
    /// # Example
    ///
    /// ```
    /// use mango_agent_acp::AcpProfile;
    /// use mango_external_agents::VendorInfo;
    ///
    /// const VENDOR: VendorInfo = VendorInfo {
    ///     company: "Example Inc",
    ///     terms_url: "https://example.com/terms",
    ///     privacy_url: "https://example.com/privacy",
    ///     skills_are_slash_commands: false,
    /// };
    ///
    /// let profile = AcpProfile::custom("in-house", ["my-agent", "--acp"], VENDOR);
    /// assert_eq!(profile.id.as_str(), "in-house");
    /// assert!(!profile.is_verified());
    /// assert!(profile.evidence.is_empty());
    /// ```
    pub fn custom<I, S>(id: impl Into<String>, argv: I, vendor: VendorInfo) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let argv: Vec<String> = argv.into_iter().map(Into::into).collect();
        let version_argv = argv
            .first()
            .map(|program| vec![program.clone(), String::from("--version")])
            .unwrap_or_default();
        let id = id.into();
        Self {
            display_name: id.clone(),
            // `ProfileId::new` validates lowercase ASCII, digits and `-_.:`, which every built-in
            // id in this file already satisfies; a host-supplied `custom` id that does not is a
            // configuration mistake worth panicking on at startup rather than carrying a profile
            // this crate cannot ever register.
            id: ProfileId::new(&id)
                .unwrap_or_else(|error| panic!("expected a valid profile id: {error}")),
            vendor,
            argv,
            version_argv,
            minimum_version: None,
            login_hint: None,
            docs_url: ACP_PROTOCOL_DOCS,
            modes: SessionModeIds::UNKNOWN,
            vendor_environment_keys: &[],
            evidence: Vec::new(),
        }
    }

    /// Probes with this argv instead of `<program> --version`.
    #[must_use]
    pub fn with_version_argv<I, S>(mut self, argv: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.version_argv = argv.into_iter().map(Into::into).collect();
        self
    }

    /// Refuses builds older than this.
    #[must_use]
    pub fn with_minimum_version(mut self, minimum: impl Into<String>) -> Self {
        self.minimum_version = Some(minimum.into());
        self
    }

    /// Carries the agent's own login command as text for a host to display.
    #[must_use]
    pub fn with_login_hint(mut self, hint: impl Into<String>) -> Self {
        self.login_hint = Some(hint.into());
        self
    }

    /// Records the agent's own mode ids, once a capture has proved them.
    #[must_use]
    pub fn with_modes(mut self, modes: SessionModeIds) -> Self {
        self.modes = modes;
        self
    }

    /// Lets these vendor-documented environment variables through the allowlist.
    ///
    /// Named by the profile from the agent's own documentation, never from a host request: this is
    /// not a seam for a host to pass a secret of its own into a third party's process. Each key
    /// this crate ships is cited in `docs/harness-acp.md`.
    #[must_use]
    pub fn with_vendor_environment_keys(mut self, keys: &'static [&'static str]) -> Self {
        self.vendor_environment_keys = keys;
        self
    }

    /// Adds one check that was run against the agent this entry describes.
    ///
    /// Whether that check amounts to verification is [`VerificationMethod`]'s answer, not this
    /// method's: a host supplying its own profile records what it actually did, and a committed
    /// handshake stays a committed handshake. Called once per check, because an agent that was
    /// both driven live and captured has two facts recorded against it rather than one.
    #[must_use]
    pub fn with_verification(mut self, evidence: VerificationEvidence) -> Self {
        self.evidence.push(evidence);
        self
    }

    /// Whether this entry was driven against the agent actually running.
    ///
    /// True only for [`VerificationMethod::LiveSession`] — a session that opened, answered and
    /// closed. A profile with a committed capture and nothing else answers `false`, because the
    /// capture proves a handshake and a host's interface would be reporting a turn nobody drove.
    ///
    /// # Example
    ///
    /// ```
    /// let grok = mango_agent_acp::builtin_profile("grok").expect("a built-in profile");
    /// assert!(grok.is_verified());
    ///
    /// let gemini = mango_agent_acp::builtin_profile("gemini").expect("a built-in profile");
    /// assert!(!gemini.is_verified());
    /// ```
    #[must_use]
    pub fn is_verified(&self) -> bool {
        self.evidence
            .iter()
            .any(|evidence| evidence.method == VerificationMethod::LiveSession)
    }

    /// The text a host shows somebody who has to sign in.
    ///
    /// The agent's own command when it has one, and its documentation when it does not. A URL rather
    /// than an invented command: an agent whose sign-in happens inside an interactive session has no
    /// command to print, and printing a plausible one would send a person to a prompt that does not
    /// exist.
    ///
    /// # Example
    ///
    /// ```
    /// let opencode = mango_agent_acp::builtin_profile("opencode").expect("a built-in profile");
    /// assert_eq!(opencode.login_text(), "opencode auth login");
    ///
    /// let gemini = mango_agent_acp::builtin_profile("gemini").expect("a built-in profile");
    /// assert!(gemini.login_text().starts_with("see https://"));
    /// ```
    #[must_use]
    pub fn login_text(&self) -> String {
        self.login_hint
            .clone()
            .unwrap_or_else(|| format!("see {}", self.docs_url))
    }

    /// The program the probe and the session launch, with a host-resolved path winning.
    #[must_use]
    pub fn program(&self, executable: &mango_external_agents::ExecutablePath) -> String {
        executable.or(self.argv.first().cloned().unwrap_or_default())
    }

    /// This profile's argv with `argv[0]` replaced by a host-resolved path, when there is one.
    #[must_use]
    pub fn resolved_argv(&self, executable: &mango_external_agents::ExecutablePath) -> Vec<String> {
        replace_program(&self.argv, executable)
    }

    /// This profile's version argv with `argv[0]` replaced the same way.
    #[must_use]
    pub fn resolved_version_argv(
        &self,
        executable: &mango_external_agents::ExecutablePath,
    ) -> Vec<String> {
        replace_program(&self.version_argv, executable)
    }
}

fn replace_program(
    argv: &[String],
    executable: &mango_external_agents::ExecutablePath,
) -> Vec<String> {
    let mut argv = argv.to_vec();
    if let Some(program) = argv.first_mut() {
        *program = executable.or(program.clone());
    }
    argv
}

/// Which (level, routing) pairs an ACP agent under these mode ids can run.
///
/// Routing never varies: who answers an approval is the host's own arrangement — a
/// [`PermissionBroker`](mango_external_agents::PermissionBroker) or the
/// [`ApprovalRequested`](mango_external_agents::EventKind) event — and the agent cannot tell the
/// difference. Level does, and the three cases are not symmetric:
///
/// * **`Default`** is what plain ACP already is. The agent asks before anything that needs
///   permission and somebody answers; no mode is required, and a profile that knows a mode id for
///   it names it so `session/set_mode` can make it explicit.
/// * **`ReadOnly`** needs no mode either, because refusing every request the agent raises grants
///   nothing. It is the only level the library can reach by answering, and answering "no" on a
///   host's standing instruction is not the library deciding anything.
/// * **`FullAccess`** is unreachable without a mode id. Getting there by answering would mean the
///   library allowing on the agent's behalf, which is the one thing it must never do — so an agent
///   with no documented full-access mode reports [`UnsupportedReason::NotOfferedByVendor`] rather
///   than a cell that quietly turns into "ask every time".
///
/// # Example
///
/// ```
/// use mango_agent_acp::profile::{SessionModeIds, matrix};
/// use mango_external_agents::{ApprovalRouting, PermissionLevel};
///
/// let plain = matrix(&SessionModeIds::UNKNOWN);
/// assert!(plain.supports(PermissionLevel::ReadOnly, ApprovalRouting::User));
/// assert!(plain.supports(PermissionLevel::Default, ApprovalRouting::AutoReview));
/// assert!(!plain.supports(PermissionLevel::FullAccess, ApprovalRouting::User));
///
/// let with_yolo = matrix(&SessionModeIds { full_access: Some("bypassPermissions"), ..SessionModeIds::UNKNOWN });
/// assert!(with_yolo.supports(PermissionLevel::FullAccess, ApprovalRouting::User));
/// ```
#[must_use]
pub fn matrix(modes: &SessionModeIds) -> PermissionMatrix {
    PermissionMatrix::build(|level, routing| {
        // Named and dropped rather than ignored with `_`: the reader's first question here is
        // whether routing was forgotten, and it was not — see this function's own docs.
        let (ApprovalRouting::User | ApprovalRouting::AutoReview) = routing;
        let vendor_id = modes.for_level(level).map(str::to_owned);
        match level {
            PermissionLevel::ReadOnly | PermissionLevel::Default => {
                ConfigurationVerdict::Supported { vendor_id }
            }
            PermissionLevel::FullAccess => match vendor_id {
                Some(vendor_id) => ConfigurationVerdict::Supported {
                    vendor_id: Some(vendor_id),
                },
                None => ConfigurationVerdict::Unsupported {
                    reason: UnsupportedReason::NotOfferedByVendor,
                    vendor_id: None,
                },
            },
        }
    })
}

/// The protocol's own documentation, for a profile with nothing more specific.
pub const ACP_PROTOCOL_DOCS: &str = "https://agentclientprotocol.com/protocol/overview";

/// The test that earns a profile [`VerificationMethod::LiveSession`], from the repository root.
const SMOKE_TEST: &str = "crates/mango-agent-acp/tests/smoke.rs";

/// Every profile this crate ships, in a stable order.
///
/// # Example
///
/// ```
/// let ids: Vec<String> = mango_agent_acp::builtin_profiles()
///     .iter()
///     .map(|profile| profile.id.to_string())
///     .collect();
/// assert!(ids.contains(&String::from("cursor")));
/// assert!(ids.contains(&String::from("opencode")));
/// ```
#[must_use]
pub fn builtin_profiles() -> Vec<Arc<AcpProfile>> {
    vec![
        Arc::new(cursor()),
        Arc::new(grok()),
        Arc::new(opencode()),
        Arc::new(gemini()),
        Arc::new(copilot()),
        Arc::new(goose()),
        Arc::new(codex_acp()),
        Arc::new(claude_agent_acp()),
        Arc::new(antigravity()),
    ]
}

/// One built-in profile by id.
#[must_use]
pub fn builtin_profile(id: &str) -> Option<Arc<AcpProfile>> {
    builtin_profiles()
        .into_iter()
        .find(|profile| profile.id.as_str() == id)
}

fn profile(
    id: &'static str,
    display_name: &'static str,
    vendor: VendorInfo,
    argv: &[&'static str],
    docs_url: &'static str,
) -> AcpProfile {
    AcpProfile {
        display_name: String::from(display_name),
        docs_url,
        ..AcpProfile::custom(id, argv.iter().copied(), vendor)
    }
}

/// Cursor's CLI in ACP mode.
///
/// Cursor's installer supplies `cursor-agent` alongside `agent`. Use the distinct alias because
/// Grok also installs `agent`; that shared name depends on installation order.
/// Source: <https://cursor.com/install>.
fn cursor() -> AcpProfile {
    profile(
        "cursor",
        "Cursor CLI",
        VendorInfo {
            company: "Anysphere",
            terms_url: "https://cursor.com/terms-of-service",
            privacy_url: "https://cursor.com/privacy",
            skills_are_slash_commands: true,
        },
        &["cursor-agent", "acp"],
        "https://cursor.com/docs/cli/acp",
    )
    .with_login_hint("cursor-agent login")
    // Documented at <https://cursor.com/docs/cli/reference/configuration>: `CURSOR_CONFIG_DIR`
    // is "custom directory path". `CURSOR_API_KEY` and `CURSOR_AUTH_TOKEN` are not forwarded.
    .with_vendor_environment_keys(&["CURSOR_CONFIG_DIR"])
    // A session opened, answered pong and closed. No permission-mode mapping is claimed.
    .with_verification(VerificationEvidence {
        agent_version: "2026.09.10-fd3934a",
        checked_on: "2026-09-13",
        method: VerificationMethod::LiveSession,
        source: SMOKE_TEST,
    })
    // The live run above was re-run on this day and the handshake it produced committed beside
    // it, so the capability set this profile is driven under is a file rather than a memory.
    // `reproducible: false` in its manifest: `cursor-agent` has no pinned installer here, so CI
    // cannot reproduce this capture and it is read as a maintainer's record of one build.
    .with_verification(VerificationEvidence {
        agent_version: "2026.09.10-fd3934a",
        checked_on: "2026-09-19",
        method: VerificationMethod::CommittedCapture,
        source: "fixtures/acp/cursor/contract",
    })
}

/// Grok Build's documented ACP v1 command, with background updates disabled.
///
/// The distinct `grok` executable avoids the `agent` alias shared with Cursor. The harness uses
/// the installed CLI's existing login and never sends ACP `authenticate` or forwards an API key.
fn grok() -> AcpProfile {
    profile(
        "grok",
        "Grok Build",
        VendorInfo {
            company: "SpaceXAI",
            terms_url: "https://x.ai/legal/terms-of-service",
            privacy_url: "https://x.ai/legal/privacy-policy",
            skills_are_slash_commands: true,
        },
        &["grok", "--no-auto-update", "agent", "stdio"],
        "https://docs.x.ai/build/cli/headless-scripting",
    )
    // The derived `grok --version` would drop the flag and let a probe start a background
    // self-update: downloading a binary is not something a discovery sweep may do on its own
    // initiative, and the session argv disables it for exactly that reason.
    .with_version_argv(["grok", "--no-auto-update", "--version"])
    .with_login_hint("grok login")
    // `GROK_HOME` is the "home for config, auth, sessions, skills, plugins, and logs", from
    // <https://docs.x.ai/build/settings/reference>. `XAI_API_KEY` and `GROK_AUTH_PROVIDER_COMMAND`
    // are not forwarded.
    .with_vendor_environment_keys(&["GROK_HOME"])
    // The run used the existing local login and sent no ACP `authenticate` request. No
    // permission-mode mapping is claimed.
    .with_verification(VerificationEvidence {
        agent_version: "1.0.30",
        checked_on: "2026-09-13",
        method: VerificationMethod::LiveSession,
        source: SMOKE_TEST,
    })
    // Re-run on this day and its handshake committed, on the same terms as Cursor's above:
    // no pinned installer, so the capture is a maintainer's record rather than a reproducible
    // contract. `capturedFrom` keeps the whole `--version` line, banner included.
    .with_verification(VerificationEvidence {
        agent_version: "1.0.30",
        checked_on: "2026-09-19",
        method: VerificationMethod::CommittedCapture,
        source: "fixtures/acp/grok/contract",
    })
}

/// OpenCode in ACP mode.
fn opencode() -> AcpProfile {
    profile(
        "opencode",
        "OpenCode",
        VendorInfo {
            company: "Anomaly Innovations",
            terms_url: "https://opencode.ai/legal/terms-of-service",
            privacy_url: "https://opencode.ai/legal/privacy-policy",
            skills_are_slash_commands: true,
        },
        &["opencode", "acp"],
        "https://opencode.ai/docs/acp/",
    )
    .with_login_hint("opencode auth login")
    // <https://opencode.ai/docs/config/>: "Specify a custom config directory using the
    // `OPENCODE_CONFIG_DIR` environment variable." `OPENCODE_CONFIG_CONTENT` and the
    // `OPENCODE_SERVER_*` credentials are not forwarded.
    .with_vendor_environment_keys(&["OPENCODE_CONFIG_DIR"])
    // Captured, not verified. `mea capture --harness acp --profile opencode` sent `initialize`
    // and stopped there — the manifest beside it records `sessionOpened: false` — so this argv is
    // proved to reach an ACP handshake and nothing is claimed about a turn.
    // Refreshed through mea capture on this date; this remains handshake-only evidence.
    .with_verification(VerificationEvidence {
        agent_version: "1.19.6",
        checked_on: "2026-11-28",
        method: VerificationMethod::CommittedCapture,
        source: "fixtures/acp/opencode/contract",
    })
}

/// Gemini CLI in ACP mode.
///
/// `--acp` is the current flag; `--experimental-acp` is its deprecated predecessor, still accepted.
/// The CLI has no login subcommand — signing in happens inside an interactive `gemini` session — so
/// this profile carries no login hint and the harness falls back to the documentation link.
fn gemini() -> AcpProfile {
    profile(
        "gemini",
        "Gemini CLI",
        VendorInfo {
            company: "Google",
            terms_url: "https://policies.google.com/terms",
            privacy_url: "https://policies.google.com/privacy",
            skills_are_slash_commands: false,
        },
        &["gemini", "--acp"],
        "https://github.com/google-gemini/gemini-cli/blob/main/docs/cli/acp-mode.md",
    )
    // `GEMINI_CLI_HOME` "specifies the root directory for Gemini CLI's user-level configuration
    // and storage", from the CLI's configuration reference
    // <https://github.com/google-gemini/gemini-cli/blob/main/docs/reference/configuration.md>.
    // `GEMINI_API_KEY` and `GOOGLE_APPLICATION_CREDENTIALS` are not forwarded.
    .with_vendor_environment_keys(&["GEMINI_CLI_HOME"])
}

/// Antigravity CLI in ACP mode.
///
/// Google documents exactly one launch, `agy` with the single argument `acp`, at
/// <https://antigravity.google/docs/ide/extensions/acp>, and its terms (clause 6,
/// <https://antigravity.google/terms>, read 2026-12-06) name wrapping the unmodified CLI "via agent
/// client protocol" as a permitted interface. No flag is added: the undocumented ones the binary
/// accepts (`--cloud_code_endpoint`, `--override_user_agent_name`, `--gemini-dir`, `--worker`)
/// would be the runtime modified, and `--dangerously-skip-permissions` would grant on the
/// library's behalf.
///
/// `session/new` advertises mode ids (`default`, `accept-edits`, `auto`, `plan`), but the ACP guide
/// documents none of them and none means "acts without asking", so no mode is mapped and
/// `FullAccess` stays refused. Credentials live in the OS keyring; the sign-in state stays
/// `Unknown` until `session/new` answers `-32000`, and the remedy is the documented
/// `agy acp --login`. No relocation variable is documented, so no environment key is forwarded:
/// `GEMINI_API_KEY`, `GOOGLE_CLOUD_PROJECT`, `GOOGLE_CLOUD_LOCATION` and `AGY_ADC_AUTH` never reach
/// the process.
fn antigravity() -> AcpProfile {
    profile(
        "antigravity",
        "Antigravity CLI",
        VendorInfo {
            company: "Google",
            terms_url: "https://antigravity.google/terms",
            privacy_url: "https://policies.google.com/privacy",
            // A live session's `available_commands_update` listed the user's skills beside the
            // built-in commands (1.5.25, 2026-12-06).
            skills_are_slash_commands: true,
        },
        &["agy", "acp"],
        "https://antigravity.google/docs/ide/extensions/acp",
    )
    .with_login_hint("agy acp --login")
    // A session opened on the maintainer's own sign-in, answered pong and closed. No ACP
    // `authenticate` was sent and no permission-mode mapping is claimed.
    .with_verification(VerificationEvidence {
        agent_version: "1.5.25",
        checked_on: "2026-12-06",
        method: VerificationMethod::LiveSession,
        source: SMOKE_TEST,
    })
    // The handshake of the same build, `initialize` only. The pinned lane installs this build
    // from the vendor's GitHub release and records it again on every pull request.
    .with_verification(VerificationEvidence {
        agent_version: "1.5.25",
        checked_on: "2026-12-06",
        method: VerificationMethod::CommittedCapture,
        source: "fixtures/acp/antigravity/contract",
    })
}

/// GitHub Copilot CLI in ACP mode.
///
/// stdio is the default carrier; `--acp --port N` selects TCP instead, which this harness does not
/// drive.
fn copilot() -> AcpProfile {
    profile(
        "copilot",
        "GitHub Copilot CLI",
        VendorInfo {
            company: "GitHub",
            terms_url: "https://docs.github.com/site-policy/github-terms/github-terms-of-service",
            privacy_url:
                "https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement",
            skills_are_slash_commands: false,
        },
        &["copilot", "--acp"],
        "https://docs.github.com/copilot/reference/copilot-cli-reference/acp-server",
    )
    .with_login_hint("copilot login")
    // <https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference>:
    // "You can change the location of this directory by setting the `COPILOT_HOME` environment
    // variable to a different path." `COPILOT_GITHUB_TOKEN`, `GH_TOKEN` and `GITHUB_TOKEN` are not
    // forwarded.
    .with_vendor_environment_keys(&["COPILOT_HOME"])
}

/// Goose in ACP mode.
///
/// `terms_url` links to the Apache-2.0 software license, not subscription terms. No separate
/// applicable Goose terms page was found on 2026-10-22; the project removed ACCEPTABLE_USAGE.md
/// in commit 42bc7b9a7388aa0836329ee572da43cd5378f018. This preserves the existing URL-shaped
/// metadata without inventing terms or implying permission from the user's model provider.
fn goose() -> AcpProfile {
    profile(
        "goose",
        "Goose",
        VendorInfo {
            company: "Block",
            terms_url: "https://github.com/block/goose/blob/main/LICENSE",
            privacy_url: "https://block.xyz/legal/privacy-notice",
            skills_are_slash_commands: false,
        },
        &["goose", "acp", "--with-builtin", "developer"],
        "https://github.com/block/goose/blob/main/documentation/docs/gdk/acp/index.md",
    )
    .with_login_hint("goose configure")
    // `GOOSE_PATH_ROOT` overrides "the root directory for all goose data, config, and state
    // files", from
    // <https://github.com/block/goose/blob/main/documentation/docs/guides/environment-variables.md>.
    // Provider keys such as `GOOSE_PROVIDER__API_KEY` are not forwarded.
    .with_vendor_environment_keys(&["GOOSE_PATH_ROOT"])
}

/// The ACP adapter that fronts OpenAI Codex.
///
/// The argv is the installed binary, not `npx -y @agentclientprotocol/codex-acp`. The package's own
/// README documents the `npx` form for a person to run, and the library does not invoke a package
/// fetcher on its own initiative — "no downloaded binaries" is an invariant, not a default. A host
/// that wants the `npx` form supplies it through [`AcpProfile::custom`].
fn codex_acp() -> AcpProfile {
    profile(
        "codex-acp",
        "Codex (ACP adapter)",
        VendorInfo {
            company: "OpenAI",
            terms_url: "https://openai.com/policies/terms-of-use/",
            privacy_url: "https://openai.com/policies/privacy-policy/",
            skills_are_slash_commands: false,
        },
        &["codex-acp"],
        "https://github.com/agentclientprotocol/codex-acp",
    )
    .with_login_hint("codex login")
    // `NO_BROWSER` is the adapter's own documented way to stop it opening a sign-in page. The
    // library never opens a browser; letting the variable through is how a host says the adapter
    // must not either.
    //
    // `CODEX_HOME` is where the Codex App Server the adapter starts keeps its state and sign-in:
    // "Codex stores its local state under `CODEX_HOME` (defaults to `~/.codex`)", from
    // <https://learn.chatgpt.com/docs/config-file/config-advanced>. Without it the adapter reads
    // the default-location account. `CODEX_API_KEY`, `OPENAI_API_KEY` and `CODEX_CONFIG` are not
    // forwarded.
    .with_vendor_environment_keys(&["NO_BROWSER", "CODEX_HOME"])
    .with_verification(VerificationEvidence {
        agent_version: "@agentclientprotocol/codex-acp 2.6.0",
        checked_on: "2026-11-18",
        method: VerificationMethod::CommittedCapture,
        source: "fixtures/acp/codex-acp/contract",
    })
}

/// The ACP adapter that fronts Claude Code.
///
/// Launched as the installed binary for the same reason as [`codex_acp`]. The package moved twice —
/// `@zed-industries/claude-code-acp`, then `@zed-industries/claude-agent-acp`, now
/// `@agentclientprotocol/claude-agent-acp` — and the binary moved with it, so this profile is
/// `claude-agent-acp` rather than the older spelling.
fn claude_agent_acp() -> AcpProfile {
    profile(
        "claude-agent-acp",
        "Claude Code (ACP adapter)",
        VendorInfo {
            company: "Anthropic",
            terms_url: "https://www.anthropic.com/legal/consumer-terms",
            privacy_url: "https://www.anthropic.com/legal/privacy",
            skills_are_slash_commands: true,
        },
        &["claude-agent-acp"],
        "https://github.com/agentclientprotocol/claude-agent-acp",
    )
    .with_login_hint("claude auth login")
    // The adapter drives Claude Code through the Claude Agent SDK, so the user's configuration
    // directory is Claude Code's: "Override the configuration directory (default: `~/.claude`)",
    // from <https://code.claude.com/docs/en/env-vars>. `ANTHROPIC_API_KEY`,
    // `ANTHROPIC_AUTH_TOKEN` and `CLAUDE_CODE_OAUTH_TOKEN` are not forwarded.
    .with_vendor_environment_keys(&["CLAUDE_CONFIG_DIR"])
    .with_verification(VerificationEvidence {
        agent_version: "0.107.0",
        checked_on: "2026-11-18",
        method: VerificationMethod::CommittedCapture,
        source: "fixtures/acp/claude-agent-acp/contract",
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn invalid_custom_profile_panics_without_replaying_input() {
        let error = std::panic::catch_unwind(|| {
            super::AcpProfile::custom("profile-payload-secret=", ["my-agent", "--acp"], VENDOR)
        })
        .expect_err("expected invalid profile refusal");
        let message = error
            .downcast_ref::<String>()
            .expect("expected a formatted panic");
        assert!(message.contains("expected a valid profile id"));
        assert!(
            !message.contains("profile-payload-secret"),
            "panic leaked a host profile: {message}"
        );
    }

    use super::{
        AcpProfile, SMOKE_TEST, SessionModeIds, VerificationMethod, builtin_profile,
        builtin_profiles, matrix,
    };
    use mango_external_agents::permission::{ApprovalRouting, PermissionLevel, UnsupportedReason};
    use mango_external_agents::{ExecutablePath, VendorInfo};

    const VENDOR: VendorInfo = VendorInfo {
        company: "Example Inc",
        terms_url: "https://example.com/terms",
        privacy_url: "https://example.com/privacy",
        skills_are_slash_commands: false,
    };

    #[test]
    fn every_builtin_profile_names_a_program_and_a_document() {
        for profile in builtin_profiles() {
            assert!(
                !profile.argv.is_empty(),
                "expected an argv, received none for {}",
                profile.id
            );
            assert!(
                profile.docs_url.starts_with("https://"),
                "expected an https document, received {:?} for {}",
                profile.docs_url,
                profile.id
            );
            assert!(
                profile.vendor.terms_url.starts_with("https://")
                    && profile.vendor.privacy_url.starts_with("https://")
                    && !profile.vendor.company.is_empty(),
                "expected a named vendor with two https documents, received {:?} for {}",
                profile.vendor,
                profile.id
            );
        }
    }

    /// Holds core's safe-program list to the profiles this crate actually launches.
    ///
    /// A launch failure names its cause and `redact::program_name`, so a profile core does not
    /// know reads as `custom executable` and the operator can see what stopped the launch but not
    /// which agent it was. Adding a profile without adding its program fails here rather than
    /// degrading silently in a log.
    #[test]
    fn every_builtin_profile_is_named_rather_than_redacted_in_a_diagnostic() {
        for profile in builtin_profiles() {
            let program = profile
                .argv
                .first()
                .expect("a built-in profile has an argv");
            assert_eq!(
                mango_external_agents::redact::program_name(program),
                *program,
                "expected {} to name itself in a diagnostic, received a redacted stand-in",
                profile.id
            );
        }
    }

    #[test]
    fn profile_ids_are_distinct() {
        let mut ids: Vec<String> = builtin_profiles()
            .iter()
            .map(|profile| profile.id.to_string())
            .collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "expected distinct ids, received {ids:?}");
    }

    /// A profile claims verification only after `tests/smoke.rs` has been run against the agent
    /// itself. Anything else would put a check in a host's interface that nobody performed, so this
    /// test is the list — and it is what has to be updated when the next profile is driven for real.
    ///
    /// The two lists are deliberately different lengths. `opencode` has a committed handshake and
    /// no live run, so it is captured and **not** verified; `cursor`, `grok` and `antigravity` have both. A
    /// capture proves the argv reaches an ACP handshake and nothing more, which is exactly why
    /// promoting a profile on the strength of one would be the unevidenced claim this pair of
    /// assertions exists to prevent.
    #[test]
    fn only_profiles_checked_against_a_real_agent_claim_to_be_verified() {
        let claimed: Vec<String> = builtin_profiles()
            .iter()
            .filter(|profile| profile.is_verified())
            .map(|profile| profile.id.to_string())
            .collect();
        assert_eq!(
            claimed,
            vec![
                String::from("cursor"),
                String::from("grok"),
                String::from("antigravity"),
            ],
            "expected only the profiles run against their own agent, received {claimed:?}"
        );

        let captured: Vec<String> = builtin_profiles()
            .iter()
            .filter(|profile| {
                profile
                    .evidence
                    .iter()
                    .any(|evidence| evidence.method == VerificationMethod::CommittedCapture)
            })
            .map(|profile| profile.id.to_string())
            .collect();
        assert_eq!(
            captured,
            vec![
                String::from("cursor"),
                String::from("grok"),
                String::from("opencode"),
                String::from("codex-acp"),
                String::from("claude-agent-acp"),
                String::from("antigravity"),
            ],
            "expected only the profiles with a committed handshake, received {captured:?}"
        );
    }

    /// The rule the claim has to satisfy: a profile that says it was checked carries the record of
    /// that check, and a record names a build, a day and a file somebody can open. An argv and a
    /// source comment are not verified support — a comment is what this replaced, precisely because
    /// no test could read one.
    #[test]
    fn a_profile_that_claims_a_check_carries_the_record_of_it() {
        for profile in builtin_profiles() {
            assert_eq!(
                profile.is_verified(),
                profile
                    .evidence
                    .iter()
                    .any(|evidence| evidence.method == VerificationMethod::LiveSession),
                "expected verification to follow the evidence, received {:?} for {}",
                profile.evidence,
                profile.id
            );
            for evidence in &profile.evidence {
                assert!(
                    !evidence.agent_version.is_empty(),
                    "expected the build that was checked, received none for {}",
                    profile.id
                );
                assert!(
                    is_iso_date(evidence.checked_on),
                    "expected a YYYY-MM-DD date, received {:?} for {}",
                    evidence.checked_on,
                    profile.id
                );
                let names_its_own_kind = match evidence.method {
                    VerificationMethod::LiveSession => evidence.source == SMOKE_TEST,
                    VerificationMethod::CommittedCapture => {
                        evidence.source.starts_with("fixtures/")
                            && evidence.source.ends_with("contract")
                    }
                };
                assert!(
                    names_its_own_kind,
                    "expected the evidence a {:?} check leaves behind, received {:?} for {}",
                    evidence.method, evidence.source, profile.id
                );
                let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
                    evidence
                        .source
                        .strip_prefix("crates/mango-agent-acp/")
                        .unwrap_or(evidence.source),
                );
                assert!(
                    path.exists(),
                    "expected the evidence at {}, received no such path for {}",
                    path.display(),
                    profile.id
                );
            }
        }
    }

    /// A maintainer capture's manifest names the build and the day it was taken; the record that
    /// cites it has to name the same ones. A recapture that moved the manifest without the record
    /// left `claude-agent-acp` and `codex-acp` claiming a day four days early.
    #[test]
    fn a_capture_record_names_the_build_and_day_its_manifest_records() {
        for profile in builtin_profiles() {
            for evidence in &profile.evidence {
                if evidence.method != VerificationMethod::CommittedCapture {
                    continue;
                }
                let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join(evidence.source)
                    .join("manifest.json");
                let text = std::fs::read_to_string(&manifest).unwrap_or_else(|error| {
                    panic!(
                        "expected a manifest at {} | received {error}",
                        manifest.display()
                    )
                });
                let manifest: serde_json::Value = serde_json::from_str(&text)
                    .unwrap_or_else(|error| panic!("expected manifest JSON | received {error}"));
                // A reproducible capture records neither: the pin says which build it is.
                if let Some(captured_at) = manifest["capturedAt"].as_str() {
                    assert_eq!(
                        evidence.checked_on, captured_at,
                        "expected {}'s capture record dated as its manifest | received {:?}",
                        profile.id, evidence.checked_on
                    );
                }
                if let Some(captured_from) = manifest["capturedFrom"].as_str() {
                    assert!(
                        captured_from.contains(evidence.agent_version),
                        "expected {}'s capture record to name the build in {captured_from:?} | received {:?}",
                        profile.id,
                        evidence.agent_version
                    );
                }
            }
        }
    }

    fn is_iso_date(text: &str) -> bool {
        let parts: Vec<&str> = text.split('-').collect();
        parts.len() == 3
            && [4, 2, 2].iter().zip(&parts).all(|(width, part)| {
                part.len() == *width && part.bytes().all(|b| b.is_ascii_digit())
            })
    }

    /// The npm shims are the two profiles where the obvious argv would have the library fetch a
    /// package. It launches the installed binary instead, and this is the test that says so.
    #[test]
    fn no_builtin_profile_launches_a_package_fetcher() {
        for profile in builtin_profiles() {
            for argv in [&profile.argv, &profile.version_argv] {
                assert!(
                    !argv
                        .iter()
                        .any(|word| matches!(word.as_str(), "npx" | "bunx" | "pnpx" | "uvx")),
                    "expected no package fetcher, received {argv:?} for {}",
                    profile.id
                );
            }
        }
    }

    /// A flag that stops the CLI updating itself has to be on the probe's argv too. `--version` is
    /// the one command a discovery sweep runs unprompted, so a profile that only disabled background
    /// updates for its session left the sweep downloading a binary on the library's initiative.
    #[test]
    fn a_flag_that_stops_a_self_update_is_on_the_probe_argv_as_well() {
        for profile in builtin_profiles() {
            let Some(flag) = profile
                .argv
                .iter()
                .find(|word| word.contains("auto-update") || word.contains("no-update"))
            else {
                continue;
            };
            assert!(
                profile.version_argv.contains(flag),
                "expected {flag:?} on the probe argv, received {:?} for {}",
                profile.version_argv,
                profile.id
            );
        }
    }

    /// Antigravity's terms permit the unmodified CLI behind ACP and nothing around it, so the
    /// profile is held to the one documented launch: no extra flag, no mode that grants, no
    /// variable that would carry an API key or relocate the sign-in.
    #[test]
    fn antigravity_launches_only_the_documented_command() {
        let profile = builtin_profile("antigravity").expect("expected the Antigravity profile");
        assert_eq!(
            profile.argv,
            vec!["agy", "acp"],
            "expected exactly `agy acp` | received {:?}",
            profile.argv
        );
        assert_eq!(profile.version_argv, vec!["agy", "--version"]);
        assert_eq!(profile.login_text(), "agy acp --login");
        assert_eq!(profile.modes, SessionModeIds::UNKNOWN);
        assert!(
            profile.vendor_environment_keys.is_empty(),
            "expected no forwarded variable | received {:?}",
            profile.vendor_environment_keys
        );
        assert_eq!(profile.vendor.company, "Google");
    }

    #[test]
    fn a_builtin_is_found_by_id_and_an_unknown_one_is_not() {
        assert!(builtin_profile("opencode").is_some());
        assert!(builtin_profile("not-an-agent").is_none());
    }

    #[test]
    fn a_custom_profile_probes_its_own_program_for_a_version() {
        let profile = AcpProfile::custom("in-house", ["my-agent", "--acp"], VENDOR);
        assert_eq!(profile.version_argv, vec!["my-agent", "--version"]);
        assert_eq!(profile.login_hint, None);
        assert!(profile.evidence.is_empty());
        assert!(!profile.is_verified());
    }

    /// `argv[0]` is what the launcher spawns, so a path the host resolved has to win in both the
    /// probe and the session — a profile that only replaced one of them would probe one binary and
    /// then drive another.
    #[test]
    fn a_host_resolved_executable_replaces_the_program_in_both_argvs() {
        let profile = AcpProfile::custom("in-house", ["my-agent", "--acp"], VENDOR);
        let resolved = ExecutablePath::resolved("/opt/agents/bin/my-agent");

        assert_eq!(
            profile.resolved_argv(&resolved),
            vec!["/opt/agents/bin/my-agent", "--acp"]
        );
        assert_eq!(
            profile.resolved_version_argv(&resolved),
            vec!["/opt/agents/bin/my-agent", "--version"]
        );
        assert_eq!(
            profile.resolved_argv(&ExecutablePath::default()),
            vec!["my-agent", "--acp"]
        );
    }

    #[test]
    fn full_access_is_refused_until_a_profile_knows_the_agents_own_mode_for_it() {
        let plain = matrix(&SessionModeIds::UNKNOWN);
        for routing in ApprovalRouting::ALL {
            let cell = plain
                .cell(PermissionLevel::FullAccess, routing)
                .expect("expected a full-access cell");
            assert!(!cell.supported, "received {cell:?}");
            assert_eq!(
                cell.unsupported_reason,
                Some(UnsupportedReason::NotOfferedByVendor),
                "received {cell:?}"
            );
        }
    }

    #[test]
    fn read_only_and_default_hold_on_every_agent_because_neither_needs_the_library_to_allow() {
        let plain = matrix(&SessionModeIds::UNKNOWN);
        for routing in ApprovalRouting::ALL {
            for level in [PermissionLevel::ReadOnly, PermissionLevel::Default] {
                assert!(
                    plain.supports(level, routing),
                    "expected {level:?}/{routing:?} to hold, received a refusal"
                );
            }
        }
    }

    #[test]
    fn a_known_mode_id_reaches_the_cell_that_will_send_it() {
        let modes = SessionModeIds {
            read_only: Some("plan"),
            default: Some("default"),
            full_access: Some("bypassPermissions"),
        };
        let matrix = matrix(&modes);
        for (level, expected) in [
            (PermissionLevel::ReadOnly, "plan"),
            (PermissionLevel::Default, "default"),
            (PermissionLevel::FullAccess, "bypassPermissions"),
        ] {
            let cell = matrix
                .cell(level, ApprovalRouting::User)
                .expect("expected a cell");
            assert!(cell.supported, "received {cell:?}");
            assert_eq!(
                cell.vendor_id.as_deref(),
                Some(expected),
                "received {cell:?}"
            );
        }
    }
}
