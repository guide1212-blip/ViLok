//! Read-only capability proof of concept.
//!
//! This module is isolated from the ViLok interpreter. It has no parser,
//! command or WebAssembly connection, and exposes only reading. It runs against
//! the simulated file system and never opens a real path.

use super::{
    ActionKind, Authorized, Declaration, FrozenProgram, HostConfig, Operation, Outcome,
    PermissionError, PermissionRequest, ProgramId, RunSession, ScriptAction, SimFs,
    TrustedApproval,
};

/// A read-only request. It can only name folders to read; no write verbs exist.
#[derive(Clone, Debug)]
pub struct ReadOnlyRequest {
    request: PermissionRequest,
    preview: Vec<String>,
}

impl ReadOnlyRequest {
    /// Builds a read-only request from declared folder names.
    ///
    /// The broad "everywhere" option is deliberately not exposed in this
    /// read-first proof. Only scoped read grants can be requested.
    pub fn from_folders(
        config: &HostConfig,
        program: &FrozenProgram,
        folders: &[String],
    ) -> Result<Self, PermissionError> {
        let declarations: Vec<Declaration> = folders
            .iter()
            .map(|folder| Declaration::In {
                operation: Operation::Read,
                folder: folder.clone(),
            })
            .collect();
        let request = PermissionRequest::from_declarations(config, program, &declarations)?;
        let preview = request.summary();
        Ok(Self { request, preview })
    }

    /// Plain-English lines for the approval screen.
    pub fn preview(&self) -> &[String] {
        &self.preview
    }

    /// Identity of the frozen checked program.
    pub fn program_id(&self) -> ProgramId {
        self.request.program_id()
    }

    /// The underlying policy request. Kept private to callers so the read-only
    /// surface cannot gain write operations through it.
    fn policy_request(&self) -> &PermissionRequest {
        &self.request
    }
}

/// A read-only run. It owns one-run read grants and exposes no other action.
pub struct ReadOnlySession<'a> {
    inner: RunSession<'a>,
}

impl<'a> ReadOnlySession<'a> {
    /// Shows the first approval screen and binds approved folder identities.
    pub fn start(
        config: &HostConfig,
        fs: &SimFs,
        program: &FrozenProgram,
        request: &ReadOnlyRequest,
        approval: &'a mut dyn TrustedApproval,
    ) -> Result<Self, PermissionError> {
        let inner = RunSession::start(config, fs, program, request.policy_request(), approval)?;
        Ok(Self { inner })
    }

    /// Number of read grants active for this run.
    pub fn active_grants(&self) -> usize {
        self.inner.active_grants()
    }

    /// Identity of the frozen program bound to this run.
    pub fn program_id(&self) -> ProgramId {
        self.inner.program_id()
    }

    /// The exact immutable checked program bytes for this run.
    pub fn program_bytes(&self) -> &[u8] {
        self.inner.program_bytes()
    }

    /// Checks one read without applying it yet. Used by deterministic race tests.
    pub fn authorize_read(
        &mut self,
        fs: &SimFs,
        line: usize,
        path: &str,
    ) -> Result<Authorized, PermissionError> {
        let action = read_action(line, path);
        self.inner.authorize(fs, &action)
    }

    /// Reads one regular file inside the approved scope. There is no write,
    /// create, move, delete, list, network or shell operation here.
    pub fn read(
        &mut self,
        fs: &mut SimFs,
        line: usize,
        path: &str,
    ) -> Result<Vec<u8>, PermissionError> {
        let action = read_action(line, path);
        match self.inner.perform(fs, &action)? {
            Outcome::Read(bytes) => Ok(bytes),
            _ => Err(PermissionError::WrongKind),
        }
    }
}

fn read_action(line: usize, path: &str) -> ScriptAction {
    ScriptAction {
        line,
        kind: ActionKind::Read {
            path: path.to_string(),
        },
    }
}

#[cfg(test)]
mod tests;
