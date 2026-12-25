//! Isolated capability and permission policy model.
//!
//! This module is a pure simulation. It does not touch real files, websites,
//! secrets, the shell or the network. It proves default-deny behaviour and
//! approval rules before any real file command is enabled.
//!
//! Strengthened invariants for the read-first proof:
//! - Approval binds to frozen checked program bytes and the host configuration.
//! - Scoped grants bind to the approved folder's object identity and mount,
//!   and are revalidated after the prompt and before each action.
//! - Symbolic links, junctions, reparse points, mount crossings and multiply
//!   linked files fail closed. Ordinary in-root files remain readable.
//! - Cancellation, end of prompt input and unattended runs all deny.
//!
//! Trusted host configuration and approvals are separate from script actions.
//! A script can request grants, but it cannot approve them, widen them, pass
//! them to another run, or make an approval last beyond its run.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

/// SHA-256 identity of frozen checked program bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProgramId {
    len: usize,
    sha256: [u8; 32],
}

impl ProgramId {
    /// Length of the frozen program in bytes.
    pub fn len(self) -> usize {
        self.len
    }

    /// True when the frozen program has no bytes.
    pub fn is_empty(self) -> bool {
        self.len == 0
    }

    /// Raw SHA-256 digest of the frozen program bytes.
    pub fn sha256(self) -> [u8; 32] {
        self.sha256
    }

    /// Lowercase hexadecimal SHA-256 digest for prompts and logs.
    pub fn hex(self) -> String {
        let mut text = String::with_capacity(64);
        for byte in self.sha256 {
            use std::fmt::Write as _;
            let _ = write!(text, "{byte:02x}");
        }
        text
    }
}

/// Checked program bytes that cannot be changed during a run.
///
/// The host checks the program text, then freezes the exact bytes. Approval is
/// bound to this value. Editing the source file or replacing it by name later
/// cannot change the bytes already approved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrozenProgram {
    bytes: Vec<u8>,
    id: ProgramId,
}

impl FrozenProgram {
    /// Freezes the exact bytes that the host checker accepted.
    pub fn freeze(checked_bytes: Vec<u8>) -> Self {
        let id = ProgramId {
            len: checked_bytes.len(),
            sha256: sha256(&checked_bytes),
        };
        Self {
            bytes: checked_bytes,
            id,
        }
    }

    /// Identity shown on the approval screen and bound to the run.
    pub fn id(&self) -> ProgramId {
        self.id
    }

    /// The immutable checked bytes for this run.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    fn compress(state: &mut [u32; 8], block: &[u8]) {
        let mut w = [0u32; 64];
        for (index, word) in w.iter_mut().take(16).enumerate() {
            *word = u32::from_be_bytes([
                block[index * 4],
                block[index * 4 + 1],
                block[index * 4 + 2],
                block[index * 4 + 3],
            ]);
        }
        for index in 16..64 {
            let s0 = w[index - 15].rotate_right(7)
                ^ w[index - 15].rotate_right(18)
                ^ (w[index - 15] >> 3);
            let s1 = w[index - 2].rotate_right(17)
                ^ w[index - 2].rotate_right(19)
                ^ (w[index - 2] >> 10);
            w[index] = w[index - 16]
                .wrapping_add(s0)
                .wrapping_add(w[index - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for index in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[index])
                .wrapping_add(w[index]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }
    let (chunks, rest) = data.as_chunks::<64>();
    for chunk in chunks {
        compress(&mut state, chunk);
    }
    let mut block = [0u8; 64];
    block[..rest.len()].copy_from_slice(rest);
    block[rest.len()] = 0x80;
    if rest.len() >= 56 {
        compress(&mut state, &block);
        block = [0u8; 64];
    }
    let bit_len = (data.len() as u64).wrapping_mul(8);
    block[56..].copy_from_slice(&bit_len.to_be_bytes());
    compress(&mut state, &block);
    let mut out = [0u8; 32];
    for (index, word) in state.iter().enumerate() {
        out[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// One approved file operation. Each verb grants only its own action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Operation {
    Read,
    Create,
    Change,
    Move,
    Delete,
}

impl Operation {
    /// Plain-English action words for messages.
    pub fn verb(self) -> &'static str {
        match self {
            Self::Read => "reading files",
            Self::Create => "creating files",
            Self::Change => "changing files",
            Self::Move => "moving files",
            Self::Delete => "deleting files",
        }
    }
}

/// Platform rules that affect real path resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    MacOs,
    Linux,
}

impl Platform {
    fn fold(self, component: &str) -> String {
        match self {
            Self::Windows | Self::MacOs => component.to_lowercase(),
            Self::Linux => component.to_string(),
        }
    }

    fn same(self, left: &str, right: &str) -> bool {
        self.fold(left) == self.fold(right)
    }
}

/// Trusted host locations. A script folder name maps under `home` unless the
/// host overrides its first part with an explicitly chosen root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostConfig {
    pub platform: Platform,
    pub home: Vec<String>,
    pub overrides: BTreeMap<String, Vec<String>>,
}

impl HostConfig {
    /// Builds a host configuration from exact path parts.
    pub fn new(platform: Platform, home: &[&str], overrides: &[(&str, &[&str])]) -> Self {
        Self {
            platform,
            home: home.iter().map(|part| (*part).to_string()).collect(),
            overrides: overrides
                .iter()
                .map(|(name, path)| {
                    (
                        (*name).to_string(),
                        path.iter().map(|part| (*part).to_string()).collect(),
                    )
                })
                .collect(),
        }
    }

    /// Rejects host roots that could widen scope through unsafe spelling.
    pub fn validate(&self) -> Result<(), PermissionError> {
        if self.home.is_empty() {
            return Err(PermissionError::InvalidPath(
                "The approved home root is empty.",
            ));
        }
        validate_root(&self.home, self.platform)?;
        let mut override_names = BTreeSet::new();
        for (name, path) in &self.overrides {
            let parts = parse_relative(name, self.platform)?;
            if parts.len() != 1 {
                return Err(PermissionError::InvalidPath(
                    "An override name must be one folder name.",
                ));
            }
            if !override_names.insert(self.platform.fold(&parts[0])) {
                return Err(PermissionError::InvalidPath(
                    "Override names must not differ only by case.",
                ));
            }
            if path.is_empty() {
                return Err(PermissionError::InvalidPath(
                    "An approved root path is empty.",
                ));
            }
            validate_root(path, self.platform)?;
        }
        Ok(())
    }
}

fn is_drive_part(part: &str) -> bool {
    let bytes = part.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn validate_root(parts: &[String], platform: Platform) -> Result<(), PermissionError> {
    for (index, part) in parts.iter().enumerate() {
        if part.is_empty()
            || part == "."
            || part == ".."
            || part.len() > 255
            || part.contains(['/', '\\'])
            || part.chars().any(char::is_control)
            || part.chars().any(is_uncertain_unicode)
        {
            return Err(PermissionError::InvalidPath(
                "The host root path uses an unsafe name.",
            ));
        }
        if part.contains(':') {
            if platform == Platform::Windows && index == 0 && is_drive_part(part) {
                continue;
            }
            return Err(PermissionError::InvalidPath(
                "Drive letters, device paths and alternate data streams are not allowed.",
            ));
        }
        if platform == Platform::Windows {
            validate_windows_part(part)?;
        }
    }
    Ok(())
}

/// A refusal or failure. Messages never include answer text or secrets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PermissionError {
    InvalidPath(&'static str),
    UnsupportedBroadGrant,
    RunDenied,
    RunCancelled,
    RunInputEnded,
    BroadNotConfirmed,
    ProgramChanged,
    HostChanged,
    RootChanged,
    NotFound,
    AlreadyExists,
    WrongKind,
    NotAllowed { line: usize, operation: Operation },
    DeniedByUser { line: usize },
    ActionCancelled { line: usize },
    ActionInputEnded { line: usize },
    FolderChanged { line: usize },
    ChangedDuringApproval { line: usize },
    UnsafeTarget(&'static str),
    UncertainObject(&'static str),
}

impl fmt::Display for PermissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPath(reason) => {
                write!(
                    f,
                    "This file path is not safe to use: {reason} Nothing was changed."
                )
            }
            Self::UnsupportedBroadGrant => {
                f.write_str("Only reading files can use 'everywhere'. Nothing ran.")
            }
            Self::RunDenied => f.write_str("You declined file access. No steps ran."),
            Self::RunCancelled => {
                f.write_str("The approval prompt was cancelled. No steps ran.")
            }
            Self::RunInputEnded => {
                f.write_str("The approval prompt closed before an answer. No steps ran.")
            }
            Self::BroadNotConfirmed => {
                f.write_str("Broad file access needs the person to type yes. No steps ran.")
            }
            Self::ProgramChanged => f.write_str(
                "The program changed after approval. Run it again to review the new file. No steps ran.",
            ),
            Self::HostChanged => f.write_str(
                "The approved locations changed after approval. Start a new run. No steps ran.",
            ),
            Self::RootChanged => {
                f.write_str("An approved folder changed while waiting for approval. No steps ran.")
            }
            Self::NotFound => f.write_str("This file does not exist. Nothing was changed."),
            Self::AlreadyExists => f.write_str(
                "This file already exists. Creating a file cannot replace it. Nothing was changed.",
            ),
            Self::WrongKind => f.write_str("This path is not a regular file. Nothing was changed."),
            Self::NotAllowed { line, operation } => write!(
                f,
                "Line {line}: This file is outside the approved folders for {}. Nothing was changed.",
                operation.verb()
            ),
            Self::DeniedByUser { line } => {
                write!(
                    f,
                    "Line {line}: You declined this step. Nothing was changed."
                )
            }
            Self::ActionCancelled { line } => write!(
                f,
                "Line {line}: The approval prompt was cancelled. Nothing was changed."
            ),
            Self::ActionInputEnded { line } => write!(
                f,
                "Line {line}: The approval prompt closed before an answer. Nothing was changed."
            ),
            Self::FolderChanged { line } => write!(
                f,
                "Line {line}: An approved folder changed. Nothing was changed."
            ),
            Self::ChangedDuringApproval { line } => write!(
                f,
                "Line {line}: The folder changed while waiting for approval. Nothing was changed."
            ),
            Self::UnsafeTarget(reason) => {
                write!(
                    f,
                    "This link or target is not safe to follow: {reason} Nothing was changed."
                )
            }
            Self::UncertainObject(reason) => {
                write!(
                    f,
                    "This file or folder is not safe to use: {reason} Nothing was changed."
                )
            }
        }
    }
}

/// Script declarations. They are requests; they grant nothing without a
/// trusted host approval.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Declaration {
    In {
        operation: Operation,
        folder: String,
    },
    Move {
        from: String,
        to: String,
    },
    Everywhere,
}

/// A resolved permission request shown on the first approval screen.
#[derive(Clone, Debug)]
pub struct PermissionRequest {
    config: HostConfig,
    program: ProgramId,
    grants: Vec<Grant>,
    broad_read: bool,
}

impl PermissionRequest {
    /// Resolves declarations against trusted host roots. Any unsafe name
    /// rejects the whole request before approval.
    pub fn from_declarations(
        config: &HostConfig,
        program: &FrozenProgram,
        declarations: &[Declaration],
    ) -> Result<Self, PermissionError> {
        config.validate()?;
        let mut grants = Vec::new();
        let mut broad_read = false;
        for declaration in declarations {
            match declaration {
                Declaration::In { operation, folder } => {
                    if *operation == Operation::Move {
                        return Err(PermissionError::InvalidPath(
                            "Use a move declaration with a source and a destination.",
                        ));
                    }
                    let from = resolve_scope(config, folder)?;
                    grants.push(Grant {
                        operation: *operation,
                        from,
                        to: None,
                    });
                }
                Declaration::Move { from, to } => {
                    grants.push(Grant {
                        operation: Operation::Move,
                        from: resolve_scope(config, from)?,
                        to: Some(resolve_scope(config, to)?),
                    });
                }
                Declaration::Everywhere => {
                    broad_read = true;
                    grants.push(Grant {
                        operation: Operation::Read,
                        from: Scope::Everywhere,
                        to: None,
                    });
                }
            }
        }
        Ok(Self {
            config: config.clone(),
            program: program.id(),
            grants,
            broad_read,
        })
    }

    /// Identity of the frozen program this request belongs to.
    pub fn program_id(&self) -> ProgramId {
        self.program
    }

    /// True when the program asked for no file grants.
    pub fn is_empty(&self) -> bool {
        self.grants.is_empty() && !self.broad_read
    }

    /// True when the host must get an explicit typed confirmation.
    pub fn needs_broad_confirmation(&self) -> bool {
        self.broad_read
    }

    /// Plain-English lines for the approval screen.
    pub fn summary(&self) -> Vec<String> {
        self.grants
            .iter()
            .map(|grant| match (&grant.operation, &grant.from, &grant.to) {
                (Operation::Read, Scope::Everywhere, _) => "Read files everywhere".to_string(),
                (Operation::Move, _, Some(to)) => {
                    format!("Move files from {} to {}", grant.from.label(), to.label())
                }
                (operation, _, _) => match operation {
                    Operation::Read => format!("Read files in {}", grant.from.label()),
                    Operation::Create => format!("Create files in {}", grant.from.label()),
                    Operation::Change => format!("Change files in {}", grant.from.label()),
                    Operation::Delete => {
                        format!("DELETE files in {} (can't be undone)", grant.from.label())
                    }
                    Operation::Move => format!("Move files in {}", grant.from.label()),
                },
            })
            .collect()
    }
}

/// A host approval result for the first screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunVote {
    Allow { acknowledge_broad: bool },
    Deny,
    Cancelled,
    InputEnded,
}

/// A host approval result for one risky step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionVote {
    AllowOnce,
    AllowSameScopeForRun,
    Deny,
    Cancelled,
    InputEnded,
}

/// A trusted prompt shown before a risky step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionPrompt {
    pub line: usize,
    pub operation: Operation,
    pub from: String,
    pub to: Option<String>,
    pub overwrites_existing: bool,
    pub summary: String,
}

/// Trusted host approvals. Program input never reaches these methods.
pub trait TrustedApproval {
    fn approve_run(&mut self, request: &PermissionRequest) -> RunVote;
    fn approve_action(&mut self, prompt: &ActionPrompt) -> ActionVote;
}

/// An unattended host refuses every request.
pub struct Unattended;

impl TrustedApproval for Unattended {
    fn approve_run(&mut self, _: &PermissionRequest) -> RunVote {
        RunVote::Deny
    }

    fn approve_action(&mut self, _: &ActionPrompt) -> ActionVote {
        ActionVote::Deny
    }
}

/// One script action to authorize in the simulated model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptAction {
    pub line: usize,
    pub kind: ActionKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Read { path: String },
    Create { path: String, content: Vec<u8> },
    Change { path: String, content: Vec<u8> },
    Move { from: String, to: String },
    Delete { path: String },
}

/// Simulated side effect result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Read(Vec<u8>),
    Created,
    Changed,
    Moved,
    Deleted,
}

/// A run's permissions. Grants and batch answers expire when this value drops.
pub struct RunSession<'a> {
    config: HostConfig,
    platform: Platform,
    program: FrozenProgram,
    grants: Vec<BoundGrant>,
    batch: BTreeSet<BatchKey>,
    approval: &'a mut dyn TrustedApproval,
}

impl<'a> RunSession<'a> {
    /// Shows the first approval screen before any step runs.
    ///
    /// The request must belong to this host configuration and the exact frozen
    /// program bytes. Approved folders are bound to their object identity
    /// before the prompt and rechecked after it.
    pub fn start(
        config: &HostConfig,
        fs: &SimFs,
        program: &FrozenProgram,
        request: &PermissionRequest,
        approval: &'a mut dyn TrustedApproval,
    ) -> Result<Self, PermissionError> {
        if fs.platform != config.platform {
            return Err(PermissionError::UnsafeTarget(
                "The file system model and host policy use different platform rules.",
            ));
        }
        config.validate()?;
        if request.config != *config {
            return Err(PermissionError::HostChanged);
        }
        if request.program != program.id() {
            return Err(PermissionError::ProgramChanged);
        }
        let mut grants = Vec::with_capacity(request.grants.len());
        for grant in &request.grants {
            grants.push(bind_grant(fs, grant)?);
        }
        match approval.approve_run(request) {
            RunVote::Deny => return Err(PermissionError::RunDenied),
            RunVote::Cancelled => return Err(PermissionError::RunCancelled),
            RunVote::InputEnded => return Err(PermissionError::RunInputEnded),
            RunVote::Allow { acknowledge_broad } => {
                if request.broad_read && !acknowledge_broad {
                    return Err(PermissionError::BroadNotConfirmed);
                }
            }
        }
        for grant in &grants {
            revalidate_grant(fs, grant, None)?;
        }
        Ok(Self {
            config: config.clone(),
            platform: config.platform,
            program: program.clone(),
            grants,
            batch: BTreeSet::new(),
            approval,
        })
    }

    /// Number of grants active for this run.
    pub fn active_grants(&self) -> usize {
        self.grants.len()
    }

    /// Identity of the frozen program bound to this run.
    pub fn program_id(&self) -> ProgramId {
        self.program.id()
    }

    /// The exact immutable checked program bytes for this run.
    pub fn program_bytes(&self) -> &[u8] {
        self.program.bytes()
    }

    /// Checks a step and gets any trusted per-action approval. Nothing changes
    /// until the returned authorization is applied.
    pub fn authorize(
        &mut self,
        fs: &SimFs,
        action: &ScriptAction,
    ) -> Result<Authorized, PermissionError> {
        if fs.platform != self.platform {
            return Err(PermissionError::UnsafeTarget(
                "The file system model and host policy use different platform rules.",
            ));
        }
        let line = action.line;
        match &action.kind {
            ActionKind::Read { path } => {
                let requested = self.location(path)?;
                let snapshot = plan_existing_file(fs, &requested)?;
                self.require(fs, Operation::Read, &snapshot, None, line)?;
                Ok(Authorized {
                    platform: self.platform,
                    line,
                    plan: Plan::Read {
                        requested,
                        snapshot,
                    },
                })
            }
            ActionKind::Create { path, content } => {
                let requested = self.location(path)?;
                let snapshot = plan_absent_file(fs, &requested)?;
                self.require(fs, Operation::Create, &snapshot, None, line)?;
                Ok(Authorized {
                    platform: self.platform,
                    line,
                    plan: Plan::Create {
                        requested,
                        snapshot,
                        content: content.clone(),
                    },
                })
            }
            ActionKind::Change { path, content } => {
                let requested = self.location(path)?;
                let snapshot = plan_existing_file(fs, &requested)?;
                self.require(fs, Operation::Change, &snapshot, None, line)?;
                let display = snapshot.canonical.join("/");
                let prompt = ActionPrompt {
                    line,
                    operation: Operation::Change,
                    from: display.clone(),
                    to: None,
                    overwrites_existing: true,
                    summary: format!(
                        "Line {line} wants to replace {display} with new contents. The original will be lost."
                    ),
                };
                let key = BatchKey::Overwrite {
                    folder: self.folder_key(&snapshot),
                };
                self.confirm(prompt, key, line)?;
                Ok(Authorized {
                    platform: self.platform,
                    line,
                    plan: Plan::Change {
                        requested,
                        snapshot,
                        content: content.clone(),
                    },
                })
            }
            ActionKind::Delete { path } => {
                let requested = self.location(path)?;
                let snapshot = plan_existing_file(fs, &requested)?;
                self.require(fs, Operation::Delete, &snapshot, None, line)?;
                let display = snapshot.canonical.join("/");
                let prompt = ActionPrompt {
                    line,
                    operation: Operation::Delete,
                    from: display.clone(),
                    to: None,
                    overwrites_existing: false,
                    summary: format!(
                        "Line {line} wants to delete {display}. It won't go to the bin. It can't be undone."
                    ),
                };
                let key = BatchKey::Delete {
                    folder: self.folder_key(&snapshot),
                };
                self.confirm(prompt, key, line)?;
                Ok(Authorized {
                    platform: self.platform,
                    line,
                    plan: Plan::Delete {
                        requested,
                        snapshot,
                    },
                })
            }
            ActionKind::Move { from, to } => {
                let from_requested = self.location(from)?;
                let to_requested = self.location(to)?;
                let source = plan_existing_file(fs, &from_requested)?;
                let destination = plan_destination(fs, &to_requested)?;
                self.require(fs, Operation::Move, &source, Some(&destination), line)?;
                if destination.exists {
                    // A move grant cannot replace a file. It also needs Change.
                    self.require(fs, Operation::Change, &destination, None, line)?;
                    let from_display = source.canonical.join("/");
                    let to_display = destination.canonical.join("/");
                    let prompt = ActionPrompt {
                        line,
                        operation: Operation::Move,
                        from: from_display.clone(),
                        to: Some(to_display.clone()),
                        overwrites_existing: true,
                        summary: format!(
                            "Line {line} wants to move {from_display} over {to_display}. The destination file will be replaced."
                        ),
                    };
                    let key = BatchKey::MoveOverwrite {
                        from_folder: self.folder_key(&source),
                        to_folder: self.folder_key(&destination),
                    };
                    self.confirm(prompt, key, line)?;
                }
                Ok(Authorized {
                    platform: self.platform,
                    line,
                    plan: Plan::Move {
                        from: from_requested,
                        to: to_requested,
                        source,
                        destination,
                    },
                })
            }
        }
    }

    /// Authorizes and applies one step to the simulated file system.
    pub fn perform(
        &mut self,
        fs: &mut SimFs,
        action: &ScriptAction,
    ) -> Result<Outcome, PermissionError> {
        let authorized = self.authorize(fs, action)?;
        authorized.apply(fs)
    }

    fn location(&self, raw: &str) -> Result<Vec<String>, PermissionError> {
        let parts = parse_relative(raw, self.platform)?;
        Ok(map_location(&self.config, &parts))
    }

    fn require(
        &self,
        fs: &SimFs,
        operation: Operation,
        target: &TargetSnapshot,
        to_target: Option<&TargetSnapshot>,
        line: usize,
    ) -> Result<(), PermissionError> {
        for grant in &self.grants {
            if grant.allows(fs, self.platform, operation, target, to_target, line)? {
                return Ok(());
            }
        }
        Err(PermissionError::NotAllowed { line, operation })
    }

    fn folder_key(&self, snapshot: &TargetSnapshot) -> FolderKey {
        let end = snapshot.canonical.len().saturating_sub(1);
        let path = snapshot.canonical[..end]
            .iter()
            .map(|part| self.platform.fold(part))
            .collect();
        let parent = if end == 0 {
            (0, 0)
        } else {
            snapshot
                .trail
                .get(end - 1)
                .map(|entry| (entry.node, entry.mount))
                .unwrap_or((0, 0))
        };
        (path, parent.0, parent.1)
    }

    fn confirm(
        &mut self,
        prompt: ActionPrompt,
        key: BatchKey,
        line: usize,
    ) -> Result<(), PermissionError> {
        if self.batch.contains(&key) {
            return Ok(());
        }
        match self.approval.approve_action(&prompt) {
            ActionVote::Deny => Err(PermissionError::DeniedByUser { line }),
            ActionVote::Cancelled => Err(PermissionError::ActionCancelled { line }),
            ActionVote::InputEnded => Err(PermissionError::ActionInputEnded { line }),
            ActionVote::AllowOnce => Ok(()),
            ActionVote::AllowSameScopeForRun => {
                self.batch.insert(key);
                Ok(())
            }
        }
    }
}

/// A checked plan. Applying it rechecks every resolved target first.
pub struct Authorized {
    platform: Platform,
    line: usize,
    plan: Plan,
}

enum Plan {
    Read {
        requested: Vec<String>,
        snapshot: TargetSnapshot,
    },
    Create {
        requested: Vec<String>,
        snapshot: TargetSnapshot,
        content: Vec<u8>,
    },
    Change {
        requested: Vec<String>,
        snapshot: TargetSnapshot,
        content: Vec<u8>,
    },
    Delete {
        requested: Vec<String>,
        snapshot: TargetSnapshot,
    },
    Move {
        from: Vec<String>,
        to: Vec<String>,
        source: TargetSnapshot,
        destination: TargetSnapshot,
    },
}

impl Authorized {
    /// Rechecks resolved targets and then applies the simulated change.
    ///
    /// If a folder was swapped or a target changed after authorization, this
    /// refuses and leaves every file unchanged.
    pub fn apply(self, fs: &mut SimFs) -> Result<Outcome, PermissionError> {
        if fs.platform != self.platform {
            return Err(PermissionError::UnsafeTarget(
                "The file system model and host policy use different platform rules.",
            ));
        }
        let line = self.line;
        match self.plan {
            Plan::Read {
                requested,
                snapshot,
            } => {
                let now = plan_existing_file(fs, &requested)
                    .map_err(|_| PermissionError::ChangedDuringApproval { line })?;
                if now != snapshot {
                    return Err(PermissionError::ChangedDuringApproval { line });
                }
                let bytes = fs
                    .file_contents(&now.canonical)
                    .ok_or(PermissionError::WrongKind)?;
                Ok(Outcome::Read(bytes.to_vec()))
            }
            Plan::Create {
                requested,
                snapshot,
                content,
            } => {
                let now = plan_absent_file(fs, &requested)
                    .map_err(|_| PermissionError::ChangedDuringApproval { line })?;
                if now != snapshot || now.exists {
                    return Err(PermissionError::ChangedDuringApproval { line });
                }
                fs.insert_file(&now.canonical, content);
                Ok(Outcome::Created)
            }
            Plan::Change {
                requested,
                snapshot,
                content,
            } => {
                let now = plan_existing_file(fs, &requested)
                    .map_err(|_| PermissionError::ChangedDuringApproval { line })?;
                if now != snapshot {
                    return Err(PermissionError::ChangedDuringApproval { line });
                }
                fs.insert_file(&now.canonical, content);
                Ok(Outcome::Changed)
            }
            Plan::Delete {
                requested,
                snapshot,
            } => {
                let now = plan_existing_file(fs, &requested)
                    .map_err(|_| PermissionError::ChangedDuringApproval { line })?;
                if now != snapshot {
                    return Err(PermissionError::ChangedDuringApproval { line });
                }
                fs.remove_entry(&now.canonical);
                Ok(Outcome::Deleted)
            }
            Plan::Move {
                from,
                to,
                source,
                destination,
            } => {
                let now_source = plan_existing_file(fs, &from)
                    .map_err(|_| PermissionError::ChangedDuringApproval { line })?;
                let now_destination = plan_destination(fs, &to)
                    .map_err(|_| PermissionError::ChangedDuringApproval { line })?;
                if now_source != source || now_destination != destination {
                    return Err(PermissionError::ChangedDuringApproval { line });
                }
                if fs.key(&source.canonical) != fs.key(&destination.canonical) {
                    fs.move_entry(
                        &source.canonical,
                        &destination.canonical,
                        destination.exists,
                    );
                }
                Ok(Outcome::Moved)
            }
        }
    }
}

#[derive(Clone, Debug)]
struct Grant {
    operation: Operation,
    from: Scope,
    to: Option<Scope>,
}

#[derive(Clone, Debug)]
struct BoundGrant {
    operation: Operation,
    from: BoundScope,
    to: Option<BoundScope>,
}

#[derive(Clone, Debug)]
struct BoundScope {
    scope: Scope,
    node: u64,
    mount: u64,
}

impl BoundGrant {
    fn allows(
        &self,
        fs: &SimFs,
        platform: Platform,
        operation: Operation,
        from_target: &TargetSnapshot,
        to_target: Option<&TargetSnapshot>,
        line: usize,
    ) -> Result<bool, PermissionError> {
        if self.operation != operation {
            return Ok(false);
        }
        match operation {
            Operation::Move => {
                let Some(to_scope) = &self.to else {
                    return Ok(false);
                };
                let Some(to_target) = to_target else {
                    return Ok(false);
                };
                if !self.from.scope.allows(platform, &from_target.canonical)
                    || !to_scope.scope.allows(platform, &to_target.canonical)
                {
                    return Ok(false);
                }
                revalidate_scope(fs, &self.from, Some(line))?;
                revalidate_scope(fs, to_scope, Some(line))?;
                check_mount(&self.from, from_target, line)?;
                check_mount(to_scope, to_target, line)?;
                let source_mount = from_target.trail.last().map(|entry| entry.mount);
                let destination_mount = to_target.trail.last().map(|entry| entry.mount);
                if source_mount.is_none() || source_mount != destination_mount {
                    return Err(PermissionError::UnsafeTarget(
                        "A move cannot cross a mount or volume boundary.",
                    ));
                }
                Ok(true)
            }
            _ => {
                if to_target.is_some() || !self.from.scope.allows(platform, &from_target.canonical)
                {
                    return Ok(false);
                }
                revalidate_scope(fs, &self.from, Some(line))?;
                check_mount(&self.from, from_target, line)?;
                Ok(true)
            }
        }
    }
}

fn bind_grant(fs: &SimFs, grant: &Grant) -> Result<BoundGrant, PermissionError> {
    let from = bind_scope(fs, &grant.from)?;
    let to = match &grant.to {
        Some(scope) => Some(bind_scope(fs, scope)?),
        None => None,
    };
    Ok(BoundGrant {
        operation: grant.operation,
        from,
        to,
    })
}

fn bind_scope(fs: &SimFs, scope: &Scope) -> Result<BoundScope, PermissionError> {
    match scope {
        Scope::Everywhere => Ok(BoundScope {
            scope: scope.clone(),
            node: 0,
            mount: 0,
        }),
        Scope::Folder { path, .. } => {
            let resolved = fs.resolve_dir(path)?;
            if resolved.links > 0 {
                return Err(PermissionError::UnsafeTarget(
                    "The approved folder is reached through a link or reparse point.",
                ));
            }
            let root = resolved.trail.last().ok_or(PermissionError::NotFound)?;
            Ok(BoundScope {
                scope: scope.clone(),
                node: root.node,
                mount: root.mount,
            })
        }
    }
}

fn revalidate_grant(
    fs: &SimFs,
    grant: &BoundGrant,
    line: Option<usize>,
) -> Result<(), PermissionError> {
    revalidate_scope(fs, &grant.from, line)?;
    if let Some(to) = &grant.to {
        revalidate_scope(fs, to, line)?;
    }
    Ok(())
}

fn revalidate_scope(
    fs: &SimFs,
    bound: &BoundScope,
    line: Option<usize>,
) -> Result<(), PermissionError> {
    match &bound.scope {
        Scope::Everywhere => Ok(()),
        Scope::Folder { path, .. } => {
            let changed = || match line {
                Some(line) => PermissionError::FolderChanged { line },
                None => PermissionError::RootChanged,
            };
            let resolved = fs.resolve_dir(path).map_err(|_| changed())?;
            if resolved.links > 0 {
                return Err(changed());
            }
            let root = resolved.trail.last().ok_or_else(changed)?;
            if root.node != bound.node || root.mount != bound.mount {
                return Err(changed());
            }
            Ok(())
        }
    }
}

fn check_mount(
    bound: &BoundScope,
    target: &TargetSnapshot,
    line: usize,
) -> Result<(), PermissionError> {
    let Scope::Folder { path, .. } = &bound.scope else {
        return Ok(());
    };
    if target.trail.len() < path.len() {
        return Err(PermissionError::UnsafeTarget(
            "The target is inside a different folder.",
        ));
    }
    let start = path.len() - 1;
    for (offset, entry) in target.trail[start..].iter().enumerate() {
        if entry.mount != bound.mount {
            return Err(PermissionError::UnsafeTarget(
                "The target crosses a mount or volume boundary.",
            ));
        }
        if offset == 0 && entry.node != bound.node {
            return Err(PermissionError::FolderChanged { line });
        }
    }
    Ok(())
}

#[derive(Clone, Debug)]
enum Scope {
    Folder { path: Vec<String>, label: String },
    Everywhere,
}

impl Scope {
    fn allows(&self, platform: Platform, target: &[String]) -> bool {
        match self {
            Self::Everywhere => true,
            Self::Folder { path, .. } => {
                target.len() >= path.len()
                    && path
                        .iter()
                        .zip(target)
                        .all(|(expected, actual)| platform.same(expected, actual))
            }
        }
    }

    fn label(&self) -> String {
        match self {
            Self::Folder { label, .. } => label.clone(),
            Self::Everywhere => "everywhere".to_string(),
        }
    }
}

type FolderKey = (Vec<String>, u64, u64);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum BatchKey {
    Delete {
        folder: FolderKey,
    },
    Overwrite {
        folder: FolderKey,
    },
    MoveOverwrite {
        from_folder: FolderKey,
        to_folder: FolderKey,
    },
}

fn resolve_scope(config: &HostConfig, folder: &str) -> Result<Scope, PermissionError> {
    let parts = parse_relative(folder, config.platform)?;
    let path = map_location(config, &parts);
    Ok(Scope::Folder {
        path,
        label: folder.to_string(),
    })
}

fn map_location(config: &HostConfig, parts: &[String]) -> Vec<String> {
    if let Some((_, base)) = config
        .overrides
        .iter()
        .find(|(name, _)| config.platform.same(name, &parts[0]))
    {
        let mut path = base.clone();
        path.extend_from_slice(&parts[1..]);
        path
    } else {
        let mut path = config.home.clone();
        path.extend_from_slice(parts);
        path
    }
}

/// Rejects absolute paths, parent traversal, separators, drive and device
/// forms, alternate data streams and uncertain Unicode forms.
fn parse_relative(raw: &str, platform: Platform) -> Result<Vec<String>, PermissionError> {
    if raw.is_empty() || raw.len() > 4096 {
        return Err(PermissionError::InvalidPath(
            "The path is empty or longer than 4096 bytes.",
        ));
    }
    if raw.starts_with('/') || raw.starts_with('\\') {
        return Err(PermissionError::InvalidPath(
            "Use a folder name or a relative path, not an absolute, UNC or device path.",
        ));
    }
    if raw.contains('\\') {
        return Err(PermissionError::InvalidPath(
            "Use forward slashes, not backslashes.",
        ));
    }
    for ch in raw.chars() {
        if ch.is_control() {
            return Err(PermissionError::InvalidPath(
                "Remove control characters from the path.",
            ));
        }
        if ch == ':' {
            return Err(PermissionError::InvalidPath(
                "Drive letters, device paths and alternate data streams are not allowed.",
            ));
        }
        if is_uncertain_unicode(ch) {
            return Err(PermissionError::InvalidPath(
                "Use one exact Unicode form; combining marks and direction controls are refused.",
            ));
        }
    }
    let mut parts = Vec::new();
    for part in raw.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err(PermissionError::InvalidPath(
                "Parent folders, '.' and empty path parts are not allowed.",
            ));
        }
        if part.len() > 255 {
            return Err(PermissionError::InvalidPath(
                "A file or folder name is longer than 255 bytes.",
            ));
        }
        if platform == Platform::Windows {
            validate_windows_part(part)?;
        }
        parts.push(part.to_string());
    }
    Ok(parts)
}

fn validate_windows_part(part: &str) -> Result<(), PermissionError> {
    if part.ends_with('.') || part.ends_with(' ') {
        return Err(PermissionError::InvalidPath(
            "Windows ignores dots and spaces at the end of names.",
        ));
    }
    if part
        .chars()
        .any(|ch| matches!(ch, '<' | '>' | '"' | '|' | '?' | '*'))
    {
        return Err(PermissionError::InvalidPath(
            "Windows does not allow these characters in file names.",
        ));
    }
    let base = part
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    if matches!(
        base.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    ) {
        return Err(PermissionError::InvalidPath(
            "Windows device names are not allowed.",
        ));
    }
    Ok(())
}

fn is_uncertain_unicode(ch: char) -> bool {
    matches!(
        ch,
        '\u{0300}'..='\u{036F}'
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE20}'..='\u{FE2F}'
            | '\u{FEFF}'
    )
}

/// A simulated file system. It never opens a real path.
#[derive(Clone, Debug)]
pub struct SimFs {
    platform: Platform,
    next_id: u64,
    mount_next: u64,
    nodes: BTreeMap<Vec<String>, SimNode>,
    file_data: BTreeMap<u64, SimFile>,
}

#[derive(Clone, Debug)]
struct SimNode {
    path: Vec<String>,
    id: u64,
    mount: u64,
    kind: NodeKind,
}

#[derive(Clone, Debug)]
struct SimFile {
    bytes: Vec<u8>,
    version: u64,
}

#[derive(Clone, Debug)]
enum NodeKind {
    Dir,
    File { object: u64 },
    Link { target: LinkTarget },
}

#[derive(Clone, Debug)]
enum LinkTarget {
    Relative(Vec<String>),
    Absolute(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TrailEntry {
    path: Vec<String>,
    node: u64,
    mount: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Resolved {
    canonical: Vec<String>,
    trail: Vec<TrailEntry>,
    links: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TargetSnapshot {
    canonical: Vec<String>,
    trail: Vec<TrailEntry>,
    exists: bool,
    object: Option<u64>,
    version: Option<u64>,
}

impl SimFs {
    /// Creates an empty simulated file system for one platform.
    pub fn new(platform: Platform) -> Self {
        Self {
            platform,
            next_id: 0,
            mount_next: 0,
            nodes: BTreeMap::new(),
            file_data: BTreeMap::new(),
        }
    }

    fn next_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn parent_mount(&self, path: &[String]) -> u64 {
        if path.len() <= 1 {
            return 0;
        }
        self.nodes
            .get(&self.key(&path[..path.len() - 1]))
            .map(|node| node.mount)
            .unwrap_or(0)
    }

    /// Adds a directory and its parents.
    pub fn add_dir(&mut self, path: &[&str]) {
        for depth in 1..=path.len() {
            let parts: Vec<String> = path[..depth].iter().map(|s| (*s).to_string()).collect();
            let key = self.key(&parts);
            if !self.nodes.contains_key(&key) {
                let mount = self.parent_mount(&parts);
                let id = self.next_id();
                self.nodes.insert(
                    key,
                    SimNode {
                        path: parts,
                        id,
                        mount,
                        kind: NodeKind::Dir,
                    },
                );
            }
        }
    }

    /// Adds or replaces a file and creates its parent directories.
    pub fn add_file(&mut self, path: &[&str], content: &[u8]) {
        if path.len() > 1 {
            self.add_dir(&path[..path.len() - 1]);
        }
        let parts: Vec<String> = path.iter().map(|s| (*s).to_string()).collect();
        self.insert_file(&parts, content.to_vec());
    }

    /// Adds a link. Relative targets resolve from the link's folder.
    pub fn add_link(&mut self, from: &[&str], target: &[&str], absolute: bool) {
        if from.len() > 1 {
            self.add_dir(&from[..from.len() - 1]);
        }
        let parts: Vec<String> = from.iter().map(|s| (*s).to_string()).collect();
        let target_parts: Vec<String> = target.iter().map(|s| (*s).to_string()).collect();
        let target = if absolute {
            LinkTarget::Absolute(target_parts)
        } else {
            LinkTarget::Relative(target_parts)
        };
        let id = self.next_id();
        let mount = self.parent_mount(&parts);
        self.nodes.insert(
            self.key(&parts),
            SimNode {
                path: parts,
                id,
                mount,
                kind: NodeKind::Link { target },
            },
        );
    }

    /// Adds a Windows-style junction simulated as an absolute link.
    pub fn add_junction(&mut self, from: &[&str], target: &[&str]) {
        self.add_link(from, target, true);
    }

    /// Adds a hard link to an existing file. Both names share one file object.
    pub fn add_hard_link(&mut self, existing: &[&str], new_path: &[&str]) {
        let existing_parts: Vec<String> = existing.iter().map(|s| (*s).to_string()).collect();
        let resolved = self.resolve(&existing_parts).expect("hard link source");
        let object = match self.lookup(&resolved.canonical).map(|node| &node.kind) {
            Some(NodeKind::File { object }) => *object,
            _ => panic!("hard link source must be a regular file"),
        };
        if new_path.len() > 1 {
            self.add_dir(&new_path[..new_path.len() - 1]);
        }
        let parts: Vec<String> = new_path.iter().map(|s| (*s).to_string()).collect();
        let key = self.key(&parts);
        assert!(
            !self.nodes.contains_key(&key),
            "hard link destination exists"
        );
        let id = self.next_id();
        let mount = self.parent_mount(&parts);
        self.nodes.insert(
            key,
            SimNode {
                path: parts,
                id,
                mount,
                kind: NodeKind::File { object },
            },
        );
    }

    /// Marks an existing directory and its descendants as another mount.
    pub fn add_mount_point(&mut self, path: &[&str]) {
        let parts: Vec<String> = path.iter().map(|s| (*s).to_string()).collect();
        let prefix = self.key(&parts);
        self.mount_next += 1;
        let mount = self.mount_next;
        for (key, node) in self.nodes.iter_mut() {
            if key.starts_with(&prefix) {
                node.mount = mount;
            }
        }
    }

    /// Mount identifier at an exact simulated path for assertions.
    pub fn mount_id(&self, path: &[&str]) -> Option<u64> {
        let parts: Vec<String> = path.iter().map(|s| (*s).to_string()).collect();
        self.lookup(&parts).map(|node| node.mount)
    }

    /// Changes file bytes in place while keeping the same file identity.
    pub fn mutate_file(&mut self, path: &[&str], content: &[u8]) {
        let parts: Vec<String> = path.iter().map(|s| (*s).to_string()).collect();
        let resolved = self.resolve(&parts).expect("mutation target");
        let object = match self.lookup(&resolved.canonical).map(|node| &node.kind) {
            Some(NodeKind::File { object }) => *object,
            _ => panic!("mutation target must be a regular file"),
        };
        let data = self.file_data.get_mut(&object).expect("file data");
        data.bytes = content.to_vec();
        data.version += 1;
    }

    /// Simulates an external process replacing a folder with a link.
    pub fn replace_with_link(&mut self, folder: &[&str], target: &[&str], absolute: bool) {
        let parts: Vec<String> = folder.iter().map(|s| (*s).to_string()).collect();
        let prefix = self.key(&parts);
        self.nodes.retain(|key, _| !key.starts_with(&prefix));
        self.add_link(folder, target, absolute);
    }

    /// Replaces a folder subtree with a different empty directory object.
    pub fn replace_with_plain_dir(&mut self, folder: &[&str]) {
        let parts: Vec<String> = folder.iter().map(|s| (*s).to_string()).collect();
        let prefix = self.key(&parts);
        self.nodes.retain(|key, _| !key.starts_with(&prefix));
        self.add_dir(folder);
    }

    /// Reads a simulated file by exact path for assertions.
    pub fn contents(&self, path: &[&str]) -> Option<Vec<u8>> {
        let parts: Vec<String> = path.iter().map(|s| (*s).to_string()).collect();
        self.file_contents(&parts).map(|bytes| bytes.to_vec())
    }

    /// Reports whether any simulated node exists at a path.
    pub fn exists(&self, path: &[&str]) -> bool {
        let parts: Vec<String> = path.iter().map(|s| (*s).to_string()).collect();
        self.nodes.contains_key(&self.key(&parts))
    }

    fn key(&self, path: &[String]) -> Vec<String> {
        path.iter().map(|part| self.platform.fold(part)).collect()
    }

    fn lookup(&self, path: &[String]) -> Option<&SimNode> {
        self.nodes.get(&self.key(path))
    }

    fn file_contents(&self, path: &[String]) -> Option<&[u8]> {
        match &self.lookup(path)?.kind {
            NodeKind::File { object } => {
                self.file_data.get(object).map(|data| data.bytes.as_slice())
            }
            _ => None,
        }
    }

    fn file_version(&self, object: u64) -> Option<u64> {
        self.file_data.get(&object).map(|data| data.version)
    }

    fn link_count(&self, object: u64) -> usize {
        self.nodes
            .values()
            .filter(|node| matches!(&node.kind, NodeKind::File { object: id } if *id == object))
            .count()
    }

    fn insert_file(&mut self, canonical: &[String], content: Vec<u8>) {
        let object = self.next_id();
        self.file_data.insert(
            object,
            SimFile {
                bytes: content,
                version: 1,
            },
        );
        let id = self.next_id();
        let mount = self.parent_mount(canonical);
        self.nodes.insert(
            self.key(canonical),
            SimNode {
                path: canonical.to_vec(),
                id,
                mount,
                kind: NodeKind::File { object },
            },
        );
    }

    fn remove_entry(&mut self, canonical: &[String]) {
        self.nodes.remove(&self.key(canonical));
    }

    fn move_entry(&mut self, source: &[String], destination: &[String], overwrite: bool) {
        let source_key = self.key(source);
        let destination_key = self.key(destination);
        if source_key == destination_key {
            return;
        }
        let Some(mut node) = self.nodes.remove(&source_key) else {
            return;
        };
        if overwrite {
            self.nodes.remove(&destination_key);
        }
        node.path = destination.to_vec();
        node.mount = self.parent_mount(destination);
        self.nodes.insert(destination_key, node);
    }

    fn resolve(&self, requested: &[String]) -> Result<Resolved, PermissionError> {
        let mut current: Vec<String> = Vec::new();
        let mut trail: Vec<TrailEntry> = Vec::new();
        let mut queue: VecDeque<String> = requested.iter().cloned().collect();
        let mut hops = 0usize;
        let mut links = 0usize;
        while let Some(component) = queue.pop_front() {
            if component == "." {
                continue;
            }
            if component == ".." {
                if current.is_empty() {
                    return Err(PermissionError::UnsafeTarget(
                        "The link climbs above the top folder.",
                    ));
                }
                current.pop();
                trail.truncate(current.len());
                continue;
            }
            let drive_root = self.platform == Platform::Windows
                && current.is_empty()
                && is_drive_part(&component);
            if component.is_empty()
                || component.contains('/')
                || component.contains('\\')
                || (component.contains(':') && !drive_root)
                || component.chars().any(char::is_control)
            {
                return Err(PermissionError::UnsafeTarget(
                    "The link target uses an unsafe name.",
                ));
            }
            let mut candidate = current.clone();
            candidate.push(component);
            let Some(node) = self.lookup(&candidate) else {
                return Err(PermissionError::NotFound);
            };
            match &node.kind {
                NodeKind::Link { target } => {
                    hops += 1;
                    links += 1;
                    if hops > 8 {
                        return Err(PermissionError::UnsafeTarget(
                            "Too many links inside each other.",
                        ));
                    }
                    match target {
                        LinkTarget::Relative(parts) => {
                            let mut next: VecDeque<String> = parts.iter().cloned().collect();
                            next.extend(queue);
                            queue = next;
                        }
                        LinkTarget::Absolute(parts) => {
                            for part in parts {
                                if part.is_empty()
                                    || part == "."
                                    || part == ".."
                                    || part.contains(':')
                                    || part.contains('\\')
                                    || part.chars().any(char::is_control)
                                {
                                    return Err(PermissionError::UnsafeTarget(
                                        "The link points to a device, network or alternate-stream path.",
                                    ));
                                }
                            }
                            current.clear();
                            trail.clear();
                            let mut next: VecDeque<String> = parts.iter().cloned().collect();
                            next.extend(queue);
                            queue = next;
                        }
                    }
                }
                _ => {
                    let canonical_part = node.path.last().cloned().unwrap_or_default();
                    let entry_node = node.id;
                    let entry_mount = node.mount;
                    current.push(canonical_part);
                    trail.push(TrailEntry {
                        path: current.clone(),
                        node: entry_node,
                        mount: entry_mount,
                    });
                }
            }
        }
        Ok(Resolved {
            canonical: current,
            trail,
            links,
        })
    }

    fn resolve_kind(&self, requested: &[String]) -> Result<Resolved, PermissionError> {
        let resolved = self.resolve(requested)?;
        if self.lookup(&resolved.canonical).is_none() {
            return Err(PermissionError::NotFound);
        }
        Ok(resolved)
    }

    fn resolve_dir(&self, requested: &[String]) -> Result<Resolved, PermissionError> {
        let resolved = self.resolve_kind(requested)?;
        if resolved.links > 0 {
            return Err(PermissionError::UnsafeTarget(
                "Symbolic links, junctions and reparse points are rejected.",
            ));
        }
        match self.lookup(&resolved.canonical).map(|node| &node.kind) {
            Some(NodeKind::Dir) => Ok(resolved),
            _ => Err(PermissionError::WrongKind),
        }
    }
}

fn split_parent(requested: &[String]) -> Result<(&[String], &str), PermissionError> {
    let (name, parent) = requested
        .split_last()
        .ok_or(PermissionError::InvalidPath("The path has no file name."))?;
    Ok((parent, name.as_str()))
}

fn existing_file_snapshot(
    fs: &SimFs,
    resolved: Resolved,
) -> Result<TargetSnapshot, PermissionError> {
    if resolved.links > 0 {
        return Err(PermissionError::UnsafeTarget(
            "Symbolic links, junctions and reparse points are rejected.",
        ));
    }
    match fs.lookup(&resolved.canonical).map(|node| &node.kind) {
        Some(NodeKind::File { object }) => {
            if fs.link_count(*object) > 1 {
                return Err(PermissionError::UncertainObject(
                    "The file has more than one hard link. Multiply linked files are refused in the first implementation.",
                ));
            }
            Ok(TargetSnapshot {
                canonical: resolved.canonical,
                trail: resolved.trail,
                exists: true,
                object: Some(*object),
                version: fs.file_version(*object),
            })
        }
        _ => Err(PermissionError::WrongKind),
    }
}

fn plan_existing_file(fs: &SimFs, requested: &[String]) -> Result<TargetSnapshot, PermissionError> {
    let resolved = fs.resolve_kind(requested)?;
    existing_file_snapshot(fs, resolved)
}

fn plan_absent_file(fs: &SimFs, requested: &[String]) -> Result<TargetSnapshot, PermissionError> {
    let (parent_parts, name) = split_parent(requested)?;
    let parent = fs.resolve_dir(parent_parts)?;
    let mut candidate = parent.canonical.clone();
    candidate.push(name.to_string());
    if fs.lookup(&candidate).is_some() {
        return Err(PermissionError::AlreadyExists);
    }
    match fs.resolve(requested) {
        Ok(_) => return Err(PermissionError::AlreadyExists),
        Err(PermissionError::NotFound) => {}
        Err(error) => return Err(error),
    }
    Ok(TargetSnapshot {
        canonical: candidate,
        trail: parent.trail,
        exists: false,
        object: None,
        version: None,
    })
}

fn plan_destination(fs: &SimFs, requested: &[String]) -> Result<TargetSnapshot, PermissionError> {
    match fs.resolve(requested) {
        Ok(resolved) => {
            if resolved.links > 0 {
                return Err(PermissionError::UnsafeTarget(
                    "Symbolic links, junctions and reparse points are rejected.",
                ));
            }
            existing_file_snapshot(fs, resolved)
        }
        Err(PermissionError::NotFound) => {
            let (parent_parts, name) = split_parent(requested)?;
            let parent = fs.resolve_dir(parent_parts)?;
            let mut candidate = parent.canonical.clone();
            candidate.push(name.to_string());
            if fs.lookup(&candidate).is_some() {
                return Err(PermissionError::UnsafeTarget(
                    "The destination link cannot be resolved.",
                ));
            }
            Ok(TargetSnapshot {
                canonical: candidate,
                trail: parent.trail,
                exists: false,
                object: None,
                version: None,
            })
        }
        Err(error) => Err(error),
    }
}

pub mod read_only;

#[cfg(test)]
mod tests;
