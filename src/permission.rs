//! Isolated capability and permission policy model.
//!
//! This module is a pure simulation. It does not touch real files, websites,
//! secrets, the shell or the network. It proves default-deny behaviour and
//! approval rules before any real file command is enabled.
//!
//! Trusted host configuration and approvals are separate from script actions.
//! A script can request grants, but it cannot approve them, widen them, pass
//! them to another run, or make an approval last beyond its run.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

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
            Self::Windows => component.to_lowercase(),
            Self::MacOs | Self::Linux => component.to_string(),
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
}

/// A refusal or failure. Messages never include answer text or secrets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PermissionError {
    InvalidPath(&'static str),
    UnsupportedBroadGrant,
    RunDenied,
    BroadNotConfirmed,
    NotFound,
    AlreadyExists,
    WrongKind,
    NotAllowed { line: usize, operation: Operation },
    DeniedByUser { line: usize },
    ChangedDuringApproval { line: usize },
    UnsafeTarget(&'static str),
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
            Self::BroadNotConfirmed => {
                f.write_str("Broad file access needs the person to type yes. No steps ran.")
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
    grants: Vec<Grant>,
    broad_read: bool,
}

impl PermissionRequest {
    /// Resolves declarations against trusted host roots. Any unsafe name
    /// rejects the whole request before approval.
    pub fn from_declarations(
        config: &HostConfig,
        declarations: &[Declaration],
    ) -> Result<Self, PermissionError> {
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
        Ok(Self { grants, broad_read })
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
}

/// A host approval result for one risky step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionVote {
    AllowOnce,
    AllowSameScopeForRun,
    Deny,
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
    grants: Vec<Grant>,
    batch: BTreeSet<BatchKey>,
    approval: &'a mut dyn TrustedApproval,
}

impl<'a> RunSession<'a> {
    /// Shows the first approval screen before any step runs.
    pub fn start(
        config: &HostConfig,
        request: &PermissionRequest,
        approval: &'a mut dyn TrustedApproval,
    ) -> Result<Self, PermissionError> {
        match approval.approve_run(request) {
            RunVote::Deny => return Err(PermissionError::RunDenied),
            RunVote::Allow { acknowledge_broad } => {
                if request.broad_read && !acknowledge_broad {
                    return Err(PermissionError::BroadNotConfirmed);
                }
            }
        }
        Ok(Self {
            config: config.clone(),
            platform: config.platform,
            grants: request.grants.clone(),
            batch: BTreeSet::new(),
            approval,
        })
    }

    /// Number of grants active for this run.
    pub fn active_grants(&self) -> usize {
        self.grants.len()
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
                self.require(Operation::Read, &snapshot.canonical, None, line)?;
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
                self.require(Operation::Create, &snapshot.canonical, None, line)?;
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
                self.require(Operation::Change, &snapshot.canonical, None, line)?;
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
                    folder: self.folder_key(&snapshot.canonical),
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
                self.require(Operation::Delete, &snapshot.canonical, None, line)?;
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
                    folder: self.folder_key(&snapshot.canonical),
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
                self.require_move(&source.canonical, &destination.canonical, line)?;
                if destination.exists {
                    // A move grant cannot replace a file. It also needs Change.
                    self.require(Operation::Change, &destination.canonical, None, line)?;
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
                        from_folder: self.folder_key(&source.canonical),
                        to_folder: self.folder_key(&destination.canonical),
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
        operation: Operation,
        target: &[String],
        to_target: Option<&[String]>,
        line: usize,
    ) -> Result<(), PermissionError> {
        if self
            .grants
            .iter()
            .any(|grant| grant.allows(self.platform, operation, target, to_target))
        {
            Ok(())
        } else {
            Err(PermissionError::NotAllowed { line, operation })
        }
    }

    fn require_move(
        &self,
        from: &[String],
        to: &[String],
        line: usize,
    ) -> Result<(), PermissionError> {
        if self.grants.iter().any(|grant| {
            grant.operation == Operation::Move
                && grant.from.allows(self.platform, from)
                && grant
                    .to
                    .as_ref()
                    .is_some_and(|scope| scope.allows(self.platform, to))
        }) {
            Ok(())
        } else {
            Err(PermissionError::NotAllowed {
                line,
                operation: Operation::Move,
            })
        }
    }

    fn folder_key(&self, canonical_file: &[String]) -> Vec<String> {
        let end = canonical_file.len().saturating_sub(1);
        canonical_file[..end]
            .iter()
            .map(|part| self.platform.fold(part))
            .collect()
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
                fs.nodes.remove(&fs.key(&now.canonical));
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
                let content = fs
                    .file_contents(&source.canonical)
                    .ok_or(PermissionError::WrongKind)?
                    .to_vec();
                if fs.key(&source.canonical) != fs.key(&destination.canonical) {
                    fs.nodes.remove(&fs.key(&source.canonical));
                    if destination.exists {
                        fs.nodes.remove(&fs.key(&destination.canonical));
                    }
                    fs.insert_file(&destination.canonical, content);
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

impl Grant {
    fn allows(
        &self,
        platform: Platform,
        operation: Operation,
        from_target: &[String],
        to_target: Option<&[String]>,
    ) -> bool {
        if self.operation != operation {
            return false;
        }
        match operation {
            Operation::Move => {
                let Some(to_scope) = &self.to else {
                    return false;
                };
                let Some(to_target) = to_target else {
                    return false;
                };
                self.from.allows(platform, from_target) && to_scope.allows(platform, to_target)
            }
            _ => to_target.is_none() && self.from.allows(platform, from_target),
        }
    }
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

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum BatchKey {
    Delete {
        folder: Vec<String>,
    },
    Overwrite {
        folder: Vec<String>,
    },
    MoveOverwrite {
        from_folder: Vec<String>,
        to_folder: Vec<String>,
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
            if part.ends_with('.') || part.ends_with(' ') {
                return Err(PermissionError::InvalidPath(
                    "Windows ignores dots and spaces at the end of names.",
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
        }
        parts.push(part.to_string());
    }
    Ok(parts)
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
    nodes: BTreeMap<Vec<String>, SimNode>,
}

#[derive(Clone, Debug)]
struct SimNode {
    path: Vec<String>,
    id: u64,
    link_count: u64,
    kind: NodeKind,
}

#[derive(Clone, Debug)]
enum NodeKind {
    Dir,
    File(Vec<u8>),
    Symlink,
    Junction,
    Mount,
    Special,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Resolved {
    canonical: Vec<String>,
    trail: Vec<(Vec<String>, u64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TargetSnapshot {
    canonical: Vec<String>,
    trail: Vec<(Vec<String>, u64)>,
    exists: bool,
    link_count: Option<u64>,
}

impl SimFs {
    /// Creates an empty simulated file system for one platform.
    pub fn new(platform: Platform) -> Self {
        Self {
            platform,
            next_id: 0,
            nodes: BTreeMap::new(),
        }
    }

    /// Adds a directory and its parents.
    pub fn add_dir(&mut self, path: &[&str]) {
        for depth in 1..=path.len() {
            let parts: Vec<String> = path[..depth].iter().map(|s| (*s).to_string()).collect();
            let key = self.key(&parts);
            if !self.nodes.contains_key(&key) {
                self.next_id += 1;
                let id = self.next_id;
                self.nodes.insert(
                    key,
                    SimNode {
                        path: parts,
                        id,
                        link_count: 1,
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
    pub fn add_link(&mut self, from: &[&str], _target: &[&str], _absolute: bool) {
        self.add_non_file_node(from, NodeKind::Symlink);
    }

    fn add_non_file_node(&mut self, from: &[&str], kind: NodeKind) {
        if from.len() > 1 {
            self.add_dir(&from[..from.len() - 1]);
        }
        let parts: Vec<String> = from.iter().map(|s| (*s).to_string()).collect();
        self.next_id += 1;
        let id = self.next_id;
        self.nodes.insert(
            self.key(&parts),
            SimNode {
                path: parts,
                id,
                link_count: 1,
                kind,
            },
        );
    }

    /// Adds a Windows-style junction simulated as an absolute link.
    pub fn add_junction(&mut self, from: &[&str], _target: &[&str]) {
        self.add_non_file_node(from, NodeKind::Junction);
    }

    /// Adds a mount point that must not be crossed by a scoped operation.
    pub fn add_mount(&mut self, path: &[&str]) {
        self.add_non_file_node(path, NodeKind::Mount);
    }

    /// Adds a non-regular filesystem object such as a device or FIFO.
    pub fn add_special(&mut self, path: &[&str]) {
        self.add_non_file_node(path, NodeKind::Special);
    }

    /// Adds a second name for an existing regular file.
    pub fn add_hard_link(&mut self, path: &[&str], target: &[&str]) -> bool {
        let alias: Vec<String> = path.iter().map(|part| (*part).to_string()).collect();
        let target: Vec<String> = target.iter().map(|part| (*part).to_string()).collect();
        let alias_key = self.key(&alias);
        if self.nodes.contains_key(&alias_key) {
            return false;
        }
        let target_key = self.key(&target);
        let Some((id, old_link_count, content)) =
            self.nodes
                .get(&target_key)
                .and_then(|node| match &node.kind {
                    NodeKind::File(content) => Some((node.id, node.link_count, content.clone())),
                    _ => None,
                })
        else {
            return false;
        };
        let Some(link_count) = old_link_count.checked_add(1) else {
            return false;
        };
        if path.len() > 1 {
            self.add_dir(&path[..path.len() - 1]);
        }
        for node in self.nodes.values_mut().filter(|node| node.id == id) {
            node.link_count = link_count;
        }
        self.nodes.insert(
            alias_key,
            SimNode {
                path: alias,
                id,
                link_count,
                kind: NodeKind::File(content),
            },
        );
        true
    }

    /// Simulates an external process replacing a folder with a link.
    pub fn replace_with_link(&mut self, folder: &[&str], target: &[&str], absolute: bool) {
        let parts: Vec<String> = folder.iter().map(|s| (*s).to_string()).collect();
        let prefix = self.key(&parts);
        self.nodes.retain(|key, _| !key.starts_with(&prefix));
        self.add_link(folder, target, absolute);
    }

    /// Simulates an external process replacing a directory with a new one.
    pub fn replace_dir(&mut self, path: &[&str]) {
        let parts: Vec<String> = path.iter().map(|part| (*part).to_string()).collect();
        let prefix = self.key(&parts);
        self.nodes.retain(|key, _| !key.starts_with(&prefix));
        self.add_dir(path);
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
            NodeKind::File(bytes) => Some(bytes),
            _ => None,
        }
    }

    fn insert_file(&mut self, canonical: &[String], content: Vec<u8>) {
        self.next_id += 1;
        let id = self.next_id;
        self.nodes.insert(
            self.key(canonical),
            SimNode {
                path: canonical.to_vec(),
                id,
                link_count: 1,
                kind: NodeKind::File(content),
            },
        );
    }

    fn resolve(&self, requested: &[String]) -> Result<Resolved, PermissionError> {
        let mut current: Vec<String> = Vec::new();
        let mut trail: Vec<(Vec<String>, u64)> = Vec::new();
        for component in requested {
            if component.is_empty()
                || component == "."
                || component == ".."
                || component.contains('/')
                || component.contains('\\')
                || component.contains(':')
                || component.chars().any(char::is_control)
            {
                return Err(PermissionError::UnsafeTarget(
                    "The link target uses an unsafe name.",
                ));
            }
            let mut candidate = current.clone();
            candidate.push(component.clone());
            let Some(node) = self.lookup(&candidate) else {
                return Err(PermissionError::NotFound);
            };
            match &node.kind {
                NodeKind::Symlink | NodeKind::Junction => {
                    return Err(PermissionError::UnsafeTarget(
                        "Symbolic links and reparse points are not supported.",
                    ));
                }
                NodeKind::Mount => {
                    return Err(PermissionError::UnsafeTarget(
                        "Crossing a mounted filesystem is not supported.",
                    ));
                }
                NodeKind::Special => {
                    return Err(PermissionError::UnsafeTarget(
                        "Only regular files and directories are supported.",
                    ));
                }
                NodeKind::Dir | NodeKind::File(_) => {
                    let canonical_part = node.path.last().cloned().unwrap_or_default();
                    current.push(canonical_part);
                    trail.push((current.clone(), node.id));
                }
            }
        }
        Ok(Resolved {
            canonical: current,
            trail,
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

fn plan_existing_file(fs: &SimFs, requested: &[String]) -> Result<TargetSnapshot, PermissionError> {
    let resolved = fs.resolve_kind(requested)?;
    match fs.lookup(&resolved.canonical) {
        Some(SimNode {
            kind: NodeKind::File(_),
            link_count: 1,
            ..
        }) => Ok(TargetSnapshot {
            canonical: resolved.canonical,
            trail: resolved.trail,
            exists: true,
            link_count: Some(1),
        }),
        Some(SimNode {
            kind: NodeKind::File(_),
            ..
        }) => Err(PermissionError::UnsafeTarget(
            "Files with hard-link aliases are not supported.",
        )),
        _ => Err(PermissionError::WrongKind),
    }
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
        link_count: None,
    })
}

fn plan_destination(fs: &SimFs, requested: &[String]) -> Result<TargetSnapshot, PermissionError> {
    match fs.resolve(requested) {
        Ok(resolved) => match fs.lookup(&resolved.canonical) {
            Some(SimNode {
                kind: NodeKind::File(_),
                link_count: 1,
                ..
            }) => Ok(TargetSnapshot {
                canonical: resolved.canonical,
                trail: resolved.trail,
                exists: true,
                link_count: Some(1),
            }),
            Some(SimNode {
                kind: NodeKind::File(_),
                ..
            }) => Err(PermissionError::UnsafeTarget(
                "Files with hard-link aliases are not supported.",
            )),
            _ => Err(PermissionError::WrongKind),
        },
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
                link_count: None,
            })
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests;
