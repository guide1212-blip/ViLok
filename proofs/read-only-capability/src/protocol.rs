use std::sync::Arc;

const MAX_PATH_BYTES: usize = 4096;
const MAX_COMPONENT_BYTES: usize = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RootIdentity {
    volume: u64,
    file: u128,
}

impl RootIdentity {
    pub const fn new(volume: u64, file: u128) -> Self {
        Self { volume, file }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    NoTrustedApproval,
    ProgramChanged,
    RootChanged,
    InvalidPath,
    OutsideScope,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PromptChoice {
    Allow,
    Deny,
    Cancelled,
    EndOfInput,
    Unattended,
}

pub struct FrozenProgram {
    bytes: Arc<[u8]>,
}

impl FrozenProgram {
    pub fn check_and_freeze<E>(
        bytes: Vec<u8>,
        check: impl FnOnce(&[u8]) -> Result<(), E>,
    ) -> Result<Self, E> {
        let bytes: Arc<[u8]> = Arc::from(bytes);
        check(&bytes)?;
        Ok(Self { bytes })
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    fn matches(&self, bytes: &[u8]) -> bool {
        self.bytes.as_ref() == bytes
    }
}

pub struct OneRunReadGrant {
    program: FrozenProgram,
    root: RootIdentity,
    scope: Vec<String>,
}

impl OneRunReadGrant {
    pub fn approve(
        program: FrozenProgram,
        approved_root: RootIdentity,
        current_root: RootIdentity,
        scope: &str,
        current_program_bytes: &[u8],
        choice: PromptChoice,
    ) -> Result<Self, Refusal> {
        if current_root != approved_root {
            return Err(Refusal::RootChanged);
        }
        if !program.matches(current_program_bytes) {
            return Err(Refusal::ProgramChanged);
        }
        if choice != PromptChoice::Allow {
            return Err(Refusal::NoTrustedApproval);
        }
        let scope = parse_relative(scope)?;
        Ok(Self {
            program,
            root: approved_root,
            scope,
        })
    }

    pub fn authorize_read(
        &self,
        root: RootIdentity,
        current_program_bytes: &[u8],
        path: &str,
    ) -> Result<(), Refusal> {
        if root != self.root {
            return Err(Refusal::RootChanged);
        }
        if !self.program.matches(current_program_bytes) {
            return Err(Refusal::ProgramChanged);
        }
        let path = parse_relative(path)?;
        if path.len() < self.scope.len() || !self.scope.iter().zip(path.iter()).all(|(a, b)| a == b)
        {
            return Err(Refusal::OutsideScope);
        }
        Ok(())
    }
}

fn parse_relative(path: &str) -> Result<Vec<String>, Refusal> {
    if path.is_empty()
        || path.len() > MAX_PATH_BYTES
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.contains('\\')
    {
        return Err(Refusal::InvalidPath);
    }
    let mut parts = Vec::new();
    for part in path.split('/') {
        if part.is_empty()
            || part.len() > MAX_COMPONENT_BYTES
            || part == "."
            || part == ".."
            || part.contains(':')
            || part.ends_with('.')
            || part.ends_with(' ')
            || part
                .chars()
                .any(|ch| ch.is_control() || is_uncertain_unicode(ch))
            || is_windows_device_name(part)
        {
            return Err(Refusal::InvalidPath);
        }
        parts.push(part.to_string());
    }
    Ok(parts)
}

fn is_windows_device_name(part: &str) -> bool {
    let base = part
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    matches!(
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
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    fn program(source: &[u8]) -> FrozenProgram {
        FrozenProgram::check_and_freeze(source.to_vec(), |checked| {
            assert_eq!(checked, source);
            Ok::<(), ()>(())
        })
        .unwrap()
    }

    #[test]
    fn checked_program_bytes_are_frozen_and_change_during_approval_is_refused() {
        let checked_bytes = b"show approved";
        let frozen = program(checked_bytes);
        let mut edited_source = checked_bytes.to_vec();
        edited_source.extend_from_slice(b" changed");
        assert_eq!(frozen.bytes(), checked_bytes);
        assert_eq!(
            OneRunReadGrant::approve(
                frozen,
                RootIdentity::new(1, 2),
                RootIdentity::new(1, 2),
                "docs",
                &edited_source,
                PromptChoice::Allow,
            )
            .err(),
            Some(Refusal::ProgramChanged)
        );
    }

    #[test]
    fn a_run_grant_is_scoped_to_exact_components_and_root_identity() {
        let source = b"checked source";
        let root = RootIdentity::new(7, 11);
        let grant = OneRunReadGrant::approve(
            program(source),
            root,
            root,
            "docs",
            source,
            PromptChoice::Allow,
        )
        .unwrap();
        assert_eq!(grant.authorize_read(root, source, "docs/guide.txt"), Ok(()));
        assert_eq!(
            grant.authorize_read(root, source, "docs-old/guide.txt"),
            Err(Refusal::OutsideScope)
        );
        assert_eq!(
            grant.authorize_read(RootIdentity::new(7, 12), source, "docs/guide.txt"),
            Err(Refusal::RootChanged)
        );
        assert_eq!(
            grant.authorize_read(root, b"changed source", "docs/guide.txt"),
            Err(Refusal::ProgramChanged)
        );
        assert_eq!(
            grant.authorize_read(root, source, "../secret.txt"),
            Err(Refusal::InvalidPath)
        );
        assert_eq!(
            OneRunReadGrant::approve(
                program(source),
                root,
                RootIdentity::new(7, 12),
                "docs",
                source,
                PromptChoice::Allow,
            )
            .err(),
            Some(Refusal::RootChanged)
        );
    }

    #[test]
    fn deny_cancel_eof_and_unattended_are_all_default_deny() {
        for choice in [
            PromptChoice::Deny,
            PromptChoice::Cancelled,
            PromptChoice::EndOfInput,
            PromptChoice::Unattended,
        ] {
            assert_eq!(
                OneRunReadGrant::approve(
                    program(b"checked source"),
                    RootIdentity::new(1, 1),
                    RootIdentity::new(1, 1),
                    "docs",
                    b"checked source",
                    choice,
                )
                .err(),
                Some(Refusal::NoTrustedApproval)
            );
        }
    }

    #[test]
    fn a_second_run_requires_a_fresh_trusted_approval() {
        let source = b"checked source";
        let root = RootIdentity::new(1, 1);
        let first = OneRunReadGrant::approve(
            program(source),
            root,
            root,
            "docs",
            source,
            PromptChoice::Allow,
        )
        .unwrap();
        assert_eq!(first.authorize_read(root, source, "docs/file.txt"), Ok(()));
        drop(first);

        assert_eq!(
            OneRunReadGrant::approve(
                program(source),
                root,
                root,
                "docs",
                source,
                PromptChoice::EndOfInput,
            )
            .err(),
            Some(Refusal::NoTrustedApproval)
        );
    }

    #[test]
    fn path_parser_rejects_absolute_parent_windows_and_unc_forms() {
        for path in [
            "/outside/file",
            "../outside/file",
            "docs/../outside",
            "C:/Windows/win.ini",
            "C:relative.txt",
            "//server/share/file",
            "\\\\?\\C:\\device",
            "docs/file:stream",
            "docs/NUL",
            "docs/COM1.txt",
            "docs/name.",
            "docs/name ",
            &"x".repeat(MAX_PATH_BYTES + 1),
            &format!("docs/{}", "x".repeat(MAX_COMPONENT_BYTES + 1)),
            "docs/Cafe\u{0301}.txt",
            "docs/name\u{202E}txt",
        ] {
            assert_eq!(parse_relative(path), Err(Refusal::InvalidPath), "{path:?}");
        }
    }
}
