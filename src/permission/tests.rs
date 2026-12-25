use super::*;

fn config(platform: Platform) -> HostConfig {
    HostConfig::new(platform, &["Users", "ada"], &[])
}

fn windows_config() -> HostConfig {
    HostConfig::new(
        Platform::Windows,
        &["Users", "ada"],
        &[("Pictures", &["Volumes", "D", "Pictures"])],
    )
}

struct DenyAll;

impl TrustedApproval for DenyAll {
    fn approve_run(&mut self, _: &PermissionRequest) -> RunVote {
        RunVote::Deny
    }

    fn approve_action(&mut self, _: &ActionPrompt) -> ActionVote {
        ActionVote::Deny
    }
}

struct ScriptedApproval {
    run: RunVote,
    actions: std::collections::VecDeque<ActionVote>,
    prompts: Vec<ActionPrompt>,
    run_requests: Vec<Vec<String>>,
}

impl ScriptedApproval {
    fn new(run: RunVote, actions: &[ActionVote]) -> Self {
        Self {
            run,
            actions: actions.iter().copied().collect(),
            prompts: Vec::new(),
            run_requests: Vec::new(),
        }
    }

    fn allow(actions: &[ActionVote]) -> Self {
        Self::new(
            RunVote::Allow {
                acknowledge_broad: false,
            },
            actions,
        )
    }
}

impl TrustedApproval for ScriptedApproval {
    fn approve_run(&mut self, request: &PermissionRequest) -> RunVote {
        self.run_requests.push(request.summary());
        self.run
    }

    fn approve_action(&mut self, prompt: &ActionPrompt) -> ActionVote {
        self.prompts.push(prompt.clone());
        self.actions.pop_front().unwrap_or(ActionVote::Deny)
    }
}

fn sample_fs(platform: Platform) -> SimFs {
    let mut fs = SimFs::new(platform);
    fs.add_file(&["Users", "ada", "Downloads", "a.txt"], b"alpha");
    fs.add_file(&["Users", "ada", "Downloads", "b.txt"], b"beta");
    fs.add_file(&["Users", "ada", "Downloads", "old", "c.txt"], b"gamma");
    fs.add_file(&["Users", "ada", "Pictures", "keep.txt"], b"keep");
    fs.add_file(&["Users", "ada", "Reports", "april.txt"], b"april");
    fs.add_file(&["Users", "ada", "Secrets", "key.txt"], b"secret");
    fs
}

fn read(path: &str) -> ScriptAction {
    ScriptAction {
        line: 1,
        kind: ActionKind::Read {
            path: path.to_string(),
        },
    }
}

fn create(path: &str, content: &str) -> ScriptAction {
    ScriptAction {
        line: 2,
        kind: ActionKind::Create {
            path: path.to_string(),
            content: content.as_bytes().to_vec(),
        },
    }
}

fn change(path: &str, content: &str) -> ScriptAction {
    ScriptAction {
        line: 3,
        kind: ActionKind::Change {
            path: path.to_string(),
            content: content.as_bytes().to_vec(),
        },
    }
}

fn delete(path: &str) -> ScriptAction {
    ScriptAction {
        line: 4,
        kind: ActionKind::Delete {
            path: path.to_string(),
        },
    }
}

fn move_file(from: &str, to: &str) -> ScriptAction {
    ScriptAction {
        line: 5,
        kind: ActionKind::Move {
            from: from.to_string(),
            to: to.to_string(),
        },
    }
}

fn sample_program() -> FrozenProgram {
    FrozenProgram::freeze(b"show \"ok\"\n".to_vec())
}

fn start<'a>(
    cfg: &HostConfig,
    fs: &SimFs,
    request: &PermissionRequest,
    approval: &'a mut dyn TrustedApproval,
) -> Result<RunSession<'a>, PermissionError> {
    RunSession::start(cfg, fs, &sample_program(), request, approval)
}

fn declarations(items: &[Declaration]) -> PermissionRequest {
    PermissionRequest::from_declarations(&config(Platform::Linux), &sample_program(), items)
        .unwrap()
}

fn linux_declaration(operation: Operation, folder: &str) -> Declaration {
    Declaration::In {
        operation,
        folder: folder.to_string(),
    }
}

#[test]
fn default_deny_without_grants_or_approval() {
    let cfg = config(Platform::Linux);
    let request = PermissionRequest::from_declarations(&cfg, &sample_program(), &[]).unwrap();
    let mut approval = ScriptedApproval::allow(&[]);
    let mut fs = sample_fs(Platform::Linux);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    let before = fs.contents(&["Users", "ada", "Downloads", "a.txt"]);
    assert!(matches!(
        session.perform(&mut fs, &read("Downloads/a.txt")),
        Err(PermissionError::NotAllowed {
            operation: Operation::Read,
            ..
        })
    ));
    assert!(matches!(
        session.perform(&mut fs, &create("Downloads/new.txt", "x")),
        Err(PermissionError::NotAllowed { .. })
    ));
    assert!(matches!(
        session.perform(&mut fs, &delete("Downloads/a.txt")),
        Err(PermissionError::NotAllowed { .. })
    ));
    assert_eq!(fs.contents(&["Users", "ada", "Downloads", "a.txt"]), before);
    assert!(!fs.exists(&["Users", "ada", "Downloads", "new.txt"]));
}

#[test]
fn unattended_refuses_the_run_instead_of_guessing() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Read, "Downloads")]);
    let fs = sample_fs(Platform::Linux);
    let mut approval = Unattended;
    assert_eq!(
        start(&cfg, &fs, &request, &mut approval).err(),
        Some(PermissionError::RunDenied)
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "a.txt"])
            .as_deref(),
        Some(&b"alpha"[..])
    );
}

#[test]
fn declining_the_first_screen_runs_nothing() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[
        linux_declaration(Operation::Read, "Downloads"),
        linux_declaration(Operation::Delete, "Downloads"),
    ]);
    let fs = sample_fs(Platform::Linux);
    let mut approval = DenyAll;
    assert_eq!(
        start(&cfg, &fs, &request, &mut approval).err(),
        Some(PermissionError::RunDenied)
    );
    assert_eq!(
        PermissionError::RunDenied.to_string(),
        "You declined file access. No steps ran."
    );
}

#[test]
fn approval_screen_lists_every_grant_in_plain_english() {
    let cfg = config(Platform::Linux);
    let request = PermissionRequest::from_declarations(
        &cfg,
        &sample_program(),
        &[
            linux_declaration(Operation::Read, "Downloads"),
            Declaration::Move {
                from: "Downloads".into(),
                to: "Pictures".into(),
            },
            linux_declaration(Operation::Delete, "Downloads/old"),
        ],
    )
    .unwrap();
    assert_eq!(
        request.summary(),
        vec![
            "Read files in Downloads".to_string(),
            "Move files from Downloads to Pictures".to_string(),
            "DELETE files in Downloads/old (can't be undone)".to_string(),
        ]
    );
}

#[test]
fn each_verb_grants_only_its_own_operation() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Read, "Downloads")]);
    let mut approval = ScriptedApproval::allow(&[]);
    let mut fs = sample_fs(Platform::Linux);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    assert_eq!(
        session.perform(&mut fs, &read("Downloads/a.txt")).unwrap(),
        Outcome::Read(b"alpha".to_vec())
    );
    assert!(matches!(
        session.perform(&mut fs, &create("Downloads/new.txt", "x")),
        Err(PermissionError::NotAllowed {
            operation: Operation::Create,
            ..
        })
    ));
    assert!(matches!(
        session.perform(&mut fs, &change("Downloads/a.txt", "x")),
        Err(PermissionError::NotAllowed {
            operation: Operation::Change,
            ..
        })
    ));
    assert!(matches!(
        session.perform(&mut fs, &delete("Downloads/a.txt")),
        Err(PermissionError::NotAllowed {
            operation: Operation::Delete,
            ..
        })
    ));
}

#[test]
fn create_cannot_overwrite_an_existing_file() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[
        linux_declaration(Operation::Create, "Downloads"),
        linux_declaration(Operation::Change, "Downloads"),
    ]);
    let mut approval = ScriptedApproval::allow(&[ActionVote::AllowOnce]);
    let mut fs = sample_fs(Platform::Linux);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    assert_eq!(
        session
            .perform(&mut fs, &create("Downloads/new.txt", "new"))
            .unwrap(),
        Outcome::Created
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "new.txt"])
            .as_deref(),
        Some(&b"new"[..])
    );
    assert_eq!(
        session
            .perform(&mut fs, &create("Downloads/a.txt", "replaced"))
            .unwrap_err(),
        PermissionError::AlreadyExists
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "a.txt"])
            .as_deref(),
        Some(&b"alpha"[..])
    );
    // The separate Change grant allows replacing, after a risky-step prompt.
    assert_eq!(
        session
            .perform(&mut fs, &change("Downloads/a.txt", "replaced"))
            .unwrap(),
        Outcome::Changed
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "a.txt"])
            .as_deref(),
        Some(&b"replaced"[..])
    );
    assert_eq!(approval.prompts.len(), 1);
    assert!(approval.prompts[0].overwrites_existing);
}

#[test]
fn move_requires_both_ends_and_a_separate_change_grant_for_overwrite() {
    let cfg = config(Platform::Linux);
    let request = PermissionRequest::from_declarations(
        &cfg,
        &sample_program(),
        &[Declaration::Move {
            from: "Downloads".into(),
            to: "Pictures".into(),
        }],
    )
    .unwrap();
    let mut approval = ScriptedApproval::allow(&[ActionVote::AllowOnce]);
    let mut fs = sample_fs(Platform::Linux);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();

    assert_eq!(
        session
            .perform(&mut fs, &move_file("Downloads/a.txt", "Pictures/a.txt"))
            .unwrap(),
        Outcome::Moved
    );
    assert!(!fs.exists(&["Users", "ada", "Downloads", "a.txt"]));
    assert_eq!(
        fs.contents(&["Users", "ada", "Pictures", "a.txt"])
            .as_deref(),
        Some(&b"alpha"[..])
    );

    // Destination outside the move grant.
    assert!(matches!(
        session.perform(&mut fs, &move_file("Downloads/b.txt", "Reports/b.txt")),
        Err(PermissionError::NotAllowed {
            operation: Operation::Move,
            ..
        })
    ));
    // Source outside the move grant.
    assert!(matches!(
        session.perform(
            &mut fs,
            &move_file("Reports/april.txt", "Pictures/april.txt")
        ),
        Err(PermissionError::NotAllowed {
            operation: Operation::Move,
            ..
        })
    ));
    // Moving over an existing file needs Change as well as Move.
    assert_eq!(
        session
            .perform(&mut fs, &move_file("Downloads/b.txt", "Pictures/keep.txt"))
            .unwrap_err(),
        PermissionError::NotAllowed {
            line: 5,
            operation: Operation::Change,
        }
    );
    assert!(fs.exists(&["Users", "ada", "Downloads", "b.txt"]));
    assert_eq!(
        fs.contents(&["Users", "ada", "Pictures", "keep.txt"])
            .as_deref(),
        Some(&b"keep"[..])
    );
    drop(session);
    assert!(approval.prompts.is_empty());
}

#[test]
fn move_overwrite_requires_prompt_and_refusal_keeps_both_files() {
    let cfg = config(Platform::Linux);
    let request = PermissionRequest::from_declarations(
        &cfg,
        &sample_program(),
        &[
            Declaration::Move {
                from: "Downloads".into(),
                to: "Pictures".into(),
            },
            linux_declaration(Operation::Change, "Pictures"),
        ],
    )
    .unwrap();
    let mut approval = ScriptedApproval::allow(&[ActionVote::Deny]);
    let mut fs = sample_fs(Platform::Linux);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    assert_eq!(
        session
            .perform(&mut fs, &move_file("Downloads/a.txt", "Pictures/keep.txt"))
            .unwrap_err(),
        PermissionError::DeniedByUser { line: 5 }
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "a.txt"])
            .as_deref(),
        Some(&b"alpha"[..])
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Pictures", "keep.txt"])
            .as_deref(),
        Some(&b"keep"[..])
    );
    assert_eq!(approval.prompts.len(), 1);
    assert!(approval.prompts[0].summary.contains("move"));
    assert_eq!(
        approval.prompts[0].to.as_deref(),
        Some("Users/ada/Pictures/keep.txt")
    );
}

#[test]
fn risky_steps_ask_each_time_unless_same_scope_batch_is_approved() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[
        linux_declaration(Operation::Delete, "Downloads"),
        linux_declaration(Operation::Change, "Downloads"),
    ]);
    let mut approval = ScriptedApproval::allow(&[
        ActionVote::AllowOnce,
        ActionVote::AllowSameScopeForRun,
        ActionVote::Deny,
        ActionVote::Deny,
    ]);
    let mut fs = sample_fs(Platform::Linux);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();

    assert_eq!(
        session
            .perform(&mut fs, &delete("Downloads/a.txt"))
            .unwrap(),
        Outcome::Deleted
    );

    assert_eq!(
        session
            .perform(&mut fs, &delete("Downloads/b.txt"))
            .unwrap(),
        Outcome::Deleted
    );

    // Yes-to-all covers only the same action in the same folder.
    assert_eq!(
        session
            .perform(&mut fs, &delete("Downloads/old/c.txt"))
            .unwrap_err(),
        PermissionError::DeniedByUser { line: 4 }
    );
    assert!(fs.exists(&["Users", "ada", "Downloads", "old", "c.txt"]));

    // It does not cover overwriting in the same folder either.
    assert_eq!(
        session
            .perform(&mut fs, &change("Downloads/old/c.txt", "new"))
            .unwrap_err(),
        PermissionError::DeniedByUser { line: 3 }
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "old", "c.txt"])
            .as_deref(),
        Some(&b"gamma"[..])
    );
    drop(session);
    assert_eq!(approval.prompts.len(), 4);
}

#[test]
fn batch_approval_for_overwrite_stays_in_one_folder_and_action() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[
        linux_declaration(Operation::Delete, "Downloads"),
        linux_declaration(Operation::Change, "Downloads"),
    ]);
    let mut approval = ScriptedApproval::allow(&[
        ActionVote::AllowSameScopeForRun,
        ActionVote::AllowSameScopeForRun,
    ]);
    let mut fs = sample_fs(Platform::Linux);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    session
        .perform(&mut fs, &change("Downloads/a.txt", "1"))
        .unwrap();
    session
        .perform(&mut fs, &change("Downloads/b.txt", "2"))
        .unwrap();

    // Delete needs its own confirmation in the same folder.
    assert_eq!(
        session
            .perform(&mut fs, &delete("Downloads/a.txt"))
            .unwrap(),
        Outcome::Deleted
    );
    drop(session);
    assert_eq!(approval.prompts.len(), 2);
}

#[test]
fn approvals_and_batches_do_not_carry_to_another_run() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Delete, "Downloads")]);
    let mut fs = sample_fs(Platform::Linux);

    let mut first_approval = ScriptedApproval::allow(&[ActionVote::AllowSameScopeForRun]);
    {
        let mut first = start(&cfg, &fs, &request, &mut first_approval).unwrap();
        assert_eq!(
            first.perform(&mut fs, &delete("Downloads/a.txt")).unwrap(),
            Outcome::Deleted
        );
    }
    assert_eq!(first_approval.run_requests.len(), 1);
    assert_eq!(first_approval.prompts.len(), 1);

    // A new run asks again at the first screen and does not keep the batch.
    let mut second_approval = ScriptedApproval::new(
        RunVote::Allow {
            acknowledge_broad: false,
        },
        &[ActionVote::Deny],
    );
    let mut second = start(&cfg, &fs, &request, &mut second_approval).unwrap();
    assert_eq!(
        second
            .perform(&mut fs, &delete("Downloads/b.txt"))
            .unwrap_err(),
        PermissionError::DeniedByUser { line: 4 }
    );
    assert_eq!(second.active_grants(), 1);
    drop(second);
    assert_eq!(second_approval.run_requests.len(), 1);
    assert_eq!(second_approval.prompts.len(), 1);
    assert!(fs.exists(&["Users", "ada", "Downloads", "b.txt"]));
}

#[test]
fn script_text_or_input_cannot_authorize_a_dangerous_step() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Delete, "Downloads")]);
    let mut approval = ScriptedApproval::allow(&[ActionVote::Deny]);
    let mut fs = sample_fs(Platform::Linux);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    // The script can only send an action with text. Approval comes from the host.
    let sneaky = create("Downloads/a.txt", "yes allow delete");
    assert!(matches!(
        session.perform(&mut fs, &sneaky),
        Err(PermissionError::AlreadyExists) | Err(PermissionError::NotAllowed { .. })
    ));
    let sneaky_delete = ScriptAction {
        line: 9,
        kind: ActionKind::Delete {
            path: "Downloads/a.txt".to_string(),
        },
    };
    assert_eq!(
        session.perform(&mut fs, &sneaky_delete).unwrap_err(),
        PermissionError::DeniedByUser { line: 9 }
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "a.txt"])
            .as_deref(),
        Some(&b"alpha"[..])
    );
}

#[test]
fn a_second_run_cannot_inherit_grants_from_the_first() {
    let cfg = config(Platform::Linux);
    let granted = declarations(&[linux_declaration(Operation::Read, "Downloads")]);
    let mut fs = sample_fs(Platform::Linux);
    let mut first_approval = ScriptedApproval::allow(&[]);
    let mut first = start(&cfg, &fs, &granted, &mut first_approval).unwrap();
    first.perform(&mut fs, &read("Downloads/a.txt")).unwrap();

    let empty = PermissionRequest::from_declarations(&cfg, &sample_program(), &[]).unwrap();
    let mut second_approval = ScriptedApproval::allow(&[]);
    let mut second = start(&cfg, &fs, &empty, &mut second_approval).unwrap();
    assert!(matches!(
        second.perform(&mut fs, &read("Downloads/a.txt")),
        Err(PermissionError::NotAllowed { .. })
    ));
}

#[test]
fn invalid_declarations_reject_the_whole_request() {
    let cfg = config(Platform::Linux);
    let result = PermissionRequest::from_declarations(
        &cfg,
        &sample_program(),
        &[
            linux_declaration(Operation::Read, "Downloads"),
            linux_declaration(Operation::Delete, "../Secrets"),
        ],
    );
    assert!(matches!(result, Err(PermissionError::InvalidPath(_))));
    let result = PermissionRequest::from_declarations(
        &cfg,
        &sample_program(),
        &[Declaration::In {
            operation: Operation::Move,
            folder: "Downloads".into(),
        }],
    );
    assert!(matches!(result, Err(PermissionError::InvalidPath(_))));
}

#[test]
fn parent_traversal_and_absolute_or_device_paths_are_rejected() {
    for platform in [Platform::Windows, Platform::MacOs, Platform::Linux] {
        for bad in [
            "",
            "../Secrets/key.txt",
            "Downloads/../Secrets/key.txt",
            "Downloads/./a.txt",
            "Downloads//a.txt",
            "/etc/passwd",
            "\\Windows\\System32",
            "C:/Windows/win.ini",
            "C:Downloads/a.txt",
            "//server/share/a.txt",
            "\\\\?\\C:\\a.txt",
            "Downloads/a.txt:stream",
            "Downloads/a.txt:$DATA",
            "Downloads/bad\u{0007}.txt",
            "Downloads/Cafe\u{0301}.txt",
            "Downloads/a\u{202E}txt",
        ] {
            let request = PermissionRequest::from_declarations(
                &config(platform),
                &sample_program(),
                &[linux_declaration(Operation::Read, bad)],
            );
            assert!(
                matches!(request, Err(PermissionError::InvalidPath(_))),
                "{platform:?} accepted {bad:?}"
            );
        }
    }
}

#[test]
fn windows_trailing_dot_and_reserved_names_are_also_rejected_for_actions() {
    let cfg = config(Platform::Windows);
    let request = PermissionRequest::from_declarations(
        &cfg,
        &sample_program(),
        &[linux_declaration(Operation::Read, "Downloads")],
    )
    .unwrap();
    let mut approval = ScriptedApproval::allow(&[]);
    let mut fs = sample_fs(Platform::Windows);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    for bad in [
        "Downloads/a.txt.",
        "Downloads/a.txt ",
        "Downloads/NUL",
        "Downloads/con.txt",
        "Downloads/COM1.txt",
        "Downloads/a.txt:secret",
        "Downloads/../Secrets/key.txt",
    ] {
        assert!(
            matches!(
                session.perform(&mut fs, &read(bad)),
                Err(PermissionError::InvalidPath(_))
            ),
            "accepted {bad:?}"
        );
    }
}

#[test]
fn sibling_prefix_is_not_inside_a_grant() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Read, "Reports")]);
    let mut approval = ScriptedApproval::allow(&[]);
    let mut fs = sample_fs(Platform::Linux);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    fs.add_file(&["Users", "ada", "Reports-old", "leak.txt"], b"leak");
    assert_eq!(
        session
            .perform(&mut fs, &read("Reports/april.txt"))
            .unwrap(),
        Outcome::Read(b"april".to_vec())
    );
    assert!(matches!(
        session.perform(&mut fs, &read("Reports-old/leak.txt")),
        Err(PermissionError::NotAllowed {
            operation: Operation::Read,
            ..
        })
    ));
}

#[test]
fn case_and_unicode_rules_follow_the_platform() {
    let mut windows = sample_fs(Platform::Windows);
    windows.add_dir(&["Users", "ada", "Café"]);
    windows.add_file(&["Users", "ada", "Café", "note.txt"], b"note");
    let cfg = HostConfig::new(Platform::Windows, &["Users", "ada"], &[]);
    let request = PermissionRequest::from_declarations(
        &cfg,
        &sample_program(),
        &[
            linux_declaration(Operation::Read, "downloads"),
            linux_declaration(Operation::Read, "Café"),
        ],
    )
    .unwrap();
    let mut approval = ScriptedApproval::allow(&[]);
    let mut session = start(&cfg, &windows, &request, &mut approval).unwrap();
    assert_eq!(
        session
            .perform(&mut windows, &read("Downloads/a.txt"))
            .unwrap(),
        Outcome::Read(b"alpha".to_vec())
    );
    // Windows resolves a different case to the real folder before checking scope.
    assert_eq!(
        session
            .perform(&mut windows, &read("café/note.txt"))
            .unwrap(),
        Outcome::Read(b"note".to_vec())
    );
    assert_eq!(
        session
            .perform(&mut windows, &read("Café/note.txt"))
            .unwrap(),
        Outcome::Read(b"note".to_vec())
    );

    let linux = sample_fs(Platform::Linux);
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Read, "Downloads")]);
    let mut approval = ScriptedApproval::allow(&[]);
    let mut fs = linux;
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    assert_eq!(
        session.perform(&mut fs, &read("Downloads/a.txt")).unwrap(),
        Outcome::Read(b"alpha".to_vec())
    );
    // Linux does not fold case, so the differently cased name does not exist.
    assert_eq!(
        session
            .perform(&mut fs, &read("downloads/a.txt"))
            .unwrap_err(),
        PermissionError::NotFound
    );
    // A grant that spells a missing folder cannot be approved on Linux.
    let missing = declarations(&[linux_declaration(Operation::Read, "downloads")]);
    let mut missing_approval = ScriptedApproval::allow(&[]);
    assert_eq!(
        start(&cfg, &fs, &missing, &mut missing_approval).err(),
        Some(PermissionError::NotFound)
    );

    let mut mac = SimFs::new(Platform::MacOs);
    mac.add_file(&["Users", "ada", "Café", "Note.txt"], b"note");
    let cfg = HostConfig::new(Platform::MacOs, &["Users", "ada"], &[]);
    let request = PermissionRequest::from_declarations(
        &cfg,
        &sample_program(),
        &[linux_declaration(Operation::Read, "Café")],
    )
    .unwrap();
    let mut approval = ScriptedApproval::allow(&[]);
    let mut session =
        RunSession::start(&cfg, &mac, &sample_program(), &request, &mut approval).unwrap();
    assert_eq!(
        session.perform(&mut mac, &read("Café/Note.txt")).unwrap(),
        Outcome::Read(b"note".to_vec())
    );
    assert_eq!(
        session
            .perform(&mut mac, &read("café/Note.txt"))
            .unwrap_err(),
        PermissionError::NotFound
    );
}

#[test]
fn host_can_grant_an_explicit_external_root_but_script_cannot_widen_it() {
    let cfg = windows_config();
    let request = PermissionRequest::from_declarations(
        &cfg,
        &sample_program(),
        &[linux_declaration(Operation::Read, "Pictures")],
    )
    .unwrap();
    let mut fs = SimFs::new(Platform::Windows);
    fs.add_file(&["Volumes", "D", "Pictures", "photo.jpg"], b"photo");
    fs.add_file(&["Volumes", "D", "Elsewhere", "hidden.txt"], b"hidden");
    let mut approval = ScriptedApproval::allow(&[]);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    assert_eq!(
        session
            .perform(&mut fs, &read("Pictures/photo.jpg"))
            .unwrap(),
        Outcome::Read(b"photo".to_vec())
    );
    // A path outside the overridden root maps under home, where no file exists.
    assert_eq!(
        session
            .perform(&mut fs, &read("Volumes/D/Elsewhere/hidden.txt"))
            .unwrap_err(),
        PermissionError::NotFound
    );
}

#[test]
fn symlinks_are_denied_even_when_the_target_is_inside_the_scope() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Read, "Downloads")]);
    let mut approval = ScriptedApproval::allow(&[]);
    let mut fs = sample_fs(Platform::Linux);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    fs.add_link(
        &["Users", "ada", "Downloads", "escape"],
        &["..", "Secrets", "key.txt"],
        false,
    );
    fs.add_link(
        &["Users", "ada", "Downloads", "alias.txt"],
        &["a.txt"],
        false,
    );
    assert!(matches!(
        session.perform(&mut fs, &read("Downloads/escape")),
        Err(PermissionError::UnsafeTarget(_))
    ));
    assert!(matches!(
        session.perform(&mut fs, &read("Downloads/alias.txt")),
        Err(PermissionError::UnsafeTarget(_))
    ));
    assert_eq!(
        fs.contents(&["Users", "ada", "Secrets", "key.txt"])
            .as_deref(),
        Some(&b"secret"[..])
    );
}

#[test]
fn junction_and_device_or_unc_links_are_refused() {
    let cfg = windows_config();
    let request = PermissionRequest::from_declarations(
        &cfg,
        &sample_program(),
        &[linux_declaration(Operation::Read, "Downloads")],
    )
    .unwrap();
    let mut approval = ScriptedApproval::allow(&[]);
    let mut fs = sample_fs(Platform::Windows);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    fs.add_file(&["Volumes", "D", "Elsewhere", "hidden.txt"], b"hidden");
    fs.add_junction(
        &["Users", "ada", "Downloads", "out"],
        &["Volumes", "D", "Elsewhere"],
    );
    assert!(matches!(
        session.perform(&mut fs, &read("Downloads/out/hidden.txt")),
        Err(PermissionError::UnsafeTarget(_))
    ));

    fs.add_link(
        &["Users", "ada", "Downloads", "device"],
        &["C:", "Windows"],
        true,
    );
    assert!(matches!(
        session.perform(&mut fs, &read("Downloads/device")),
        Err(PermissionError::UnsafeTarget(_))
    ));

    fs.add_link(&["Users", "ada", "Downloads", "loop"], &["loop"], false);
    assert!(matches!(
        session.perform(&mut fs, &read("Downloads/loop")),
        Err(PermissionError::UnsafeTarget(_))
    ));
}

#[test]
fn mount_boundaries_and_hard_link_aliases_fail_closed() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Read, "Downloads")]);
    let mut approval = ScriptedApproval::allow(&[]);
    let mut fs = sample_fs(Platform::Linux);
    fs.add_mount(&["Users", "ada", "Downloads", "mounted"]);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    fs.add_file(
        &["Users", "ada", "Downloads", "mounted", "sentinel.txt"],
        b"mounted sentinel",
    );
    fs.add_file(
        &["Users", "ada", "Secrets", "hard-link-sentinel.txt"],
        b"hard-link sentinel",
    );
    assert!(fs.add_hard_link(
        &["Users", "ada", "Downloads", "hard-link-alias.txt"],
        &["Users", "ada", "Secrets", "hard-link-sentinel.txt"]
    ));
    assert!(matches!(
        session.perform(&mut fs, &read("Downloads/mounted/sentinel.txt")),
        Err(PermissionError::UnsafeTarget(_))
    ));
    assert!(matches!(
        session.perform(&mut fs, &read("Downloads/hard-link-alias.txt")),
        Err(PermissionError::UnsafeTarget(_))
    ));
    assert_eq!(
        fs.contents(&["Users", "ada", "Secrets", "hard-link-sentinel.txt"])
            .as_deref(),
        Some(&b"hard-link sentinel"[..])
    );
}

#[test]
fn folder_swap_after_approval_is_refused_without_partial_move() {
    let cfg = config(Platform::Linux);
    let request = PermissionRequest::from_declarations(
        &cfg,
        &sample_program(),
        &[Declaration::Move {
            from: "Downloads".into(),
            to: "Pictures".into(),
        }],
    )
    .unwrap();
    let mut approval = ScriptedApproval::allow(&[]);
    let mut fs = sample_fs(Platform::Linux);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    fs.add_file(&["Users", "ada", "Elsewhere", "a.txt"], b"outside");

    let authorized = session
        .authorize(&fs, &move_file("Downloads/a.txt", "Pictures/a.txt"))
        .unwrap();
    // Another process swaps the destination folder for a link before the write.
    fs.replace_with_link(
        &["Users", "ada", "Pictures"],
        &["Users", "ada", "Elsewhere"],
        true,
    );
    assert_eq!(
        authorized.apply(&mut fs).unwrap_err(),
        PermissionError::ChangedDuringApproval { line: 5 }
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "a.txt"])
            .as_deref(),
        Some(&b"alpha"[..])
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Elsewhere", "a.txt"])
            .as_deref(),
        Some(&b"outside"[..])
    );
}

#[test]
fn approved_root_identity_change_after_check_is_refused() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Read, "Downloads")]);
    let mut approval = ScriptedApproval::allow(&[]);
    let mut fs = sample_fs(Platform::Linux);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    fs.add_file(
        &["Users", "ada", "Elsewhere", "sentinel.txt"],
        b"outside sentinel",
    );
    let authorized = session.authorize(&fs, &read("Downloads/a.txt")).unwrap();
    fs.replace_dir(&["Users", "ada", "Downloads"]);
    fs.add_file(&["Users", "ada", "Downloads", "a.txt"], b"replacement root");
    assert_eq!(
        authorized.apply(&mut fs).unwrap_err(),
        PermissionError::ChangedDuringApproval { line: 1 }
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Elsewhere", "sentinel.txt"])
            .as_deref(),
        Some(&b"outside sentinel"[..])
    );
}

#[test]
fn hard_link_alias_added_after_authorization_is_refused() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Read, "Downloads")]);
    let mut approval = ScriptedApproval::allow(&[]);
    let mut fs = sample_fs(Platform::Linux);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    let authorized = session.authorize(&fs, &read("Downloads/a.txt")).unwrap();
    assert!(fs.add_hard_link(
        &["Users", "ada", "Elsewhere", "alias.txt"],
        &["Users", "ada", "Downloads", "a.txt"]
    ));

    assert_eq!(
        authorized.apply(&mut fs).unwrap_err(),
        PermissionError::ChangedDuringApproval { line: 1 }
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "a.txt"])
            .as_deref(),
        Some(&b"alpha"[..])
    );
}

#[test]
fn changed_file_after_delete_approval_is_refused_and_original_kept() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Delete, "Downloads")]);
    let mut approval = ScriptedApproval::allow(&[ActionVote::AllowOnce]);
    let mut fs = sample_fs(Platform::Linux);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    let authorized = session.authorize(&fs, &delete("Downloads/a.txt")).unwrap();
    // Another process replaces the file with new content before deletion.
    fs.add_file(&["Users", "ada", "Downloads", "a.txt"], b"new content");
    assert_eq!(
        authorized.apply(&mut fs).unwrap_err(),
        PermissionError::ChangedDuringApproval { line: 4 }
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "a.txt"])
            .as_deref(),
        Some(&b"new content"[..])
    );
}

#[test]
fn broad_read_requires_explicit_typed_confirmation() {
    let cfg = config(Platform::Linux);
    let request =
        PermissionRequest::from_declarations(&cfg, &sample_program(), &[Declaration::Everywhere])
            .unwrap();
    assert!(request.needs_broad_confirmation());
    assert_eq!(request.summary(), vec!["Read files everywhere".to_string()]);

    let mut fs = SimFs::new(Platform::Linux);
    fs.add_file(&["Users", "ada", "Anything", "a.txt"], b"any");
    let mut no_typed = ScriptedApproval::new(
        RunVote::Allow {
            acknowledge_broad: false,
        },
        &[],
    );
    assert_eq!(
        start(&cfg, &fs, &request, &mut no_typed).err(),
        Some(PermissionError::BroadNotConfirmed)
    );

    let mut typed = ScriptedApproval::new(
        RunVote::Allow {
            acknowledge_broad: true,
        },
        &[],
    );
    let mut session = start(&cfg, &fs, &request, &mut typed).unwrap();
    assert_eq!(
        session.perform(&mut fs, &read("Anything/a.txt")).unwrap(),
        Outcome::Read(b"any".to_vec())
    );
}

#[test]
fn refusal_in_one_folder_leaves_prior_completed_work_only() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Delete, "Downloads")]);
    let mut approval = ScriptedApproval::allow(&[ActionVote::AllowOnce, ActionVote::Deny]);
    let mut fs = sample_fs(Platform::Linux);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    session
        .perform(&mut fs, &delete("Downloads/a.txt"))
        .unwrap();
    assert_eq!(
        session
            .perform(&mut fs, &delete("Downloads/b.txt"))
            .unwrap_err(),
        PermissionError::DeniedByUser { line: 4 }
    );
    assert!(!fs.exists(&["Users", "ada", "Downloads", "a.txt"]));
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "b.txt"])
            .as_deref(),
        Some(&b"beta"[..])
    );
}

#[test]
fn read_does_not_expose_missing_or_directory_paths() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Read, "Downloads")]);
    let mut approval = ScriptedApproval::allow(&[]);
    let mut fs = sample_fs(Platform::Linux);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    assert_eq!(
        session
            .perform(&mut fs, &read("Downloads/missing.txt"))
            .unwrap_err(),
        PermissionError::NotFound
    );
    assert_eq!(
        session
            .perform(&mut fs, &read("Downloads/old"))
            .unwrap_err(),
        PermissionError::WrongKind
    );
    fs.add_special(&["Users", "ada", "Downloads", "device"]);
    assert!(matches!(
        session.perform(&mut fs, &read("Downloads/device")),
        Err(PermissionError::UnsafeTarget(_))
    ));
}

#[test]
fn frozen_program_uses_sha256_and_blocks_changed_bytes() {
    let empty = ProgramId {
        len: 0,
        sha256: sha256(b""),
    };
    assert_eq!(
        empty.hex(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    let abc = ProgramId {
        len: 3,
        sha256: sha256(b"abc"),
    };
    assert_eq!(
        abc.hex(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let cfg = config(Platform::Linux);
    let original =
        FrozenProgram::freeze(b"allow reading files in \"Downloads\"\nshow \"a\"\n".to_vec());
    let request = PermissionRequest::from_declarations(
        &cfg,
        &original,
        &[linux_declaration(Operation::Read, "Downloads")],
    )
    .unwrap();
    assert_eq!(request.program_id(), original.id());
    let changed =
        FrozenProgram::freeze(b"allow reading files in \"Downloads\"\nshow \"b\"\n".to_vec());
    let fs = sample_fs(Platform::Linux);
    let mut approval = ScriptedApproval::allow(&[]);
    assert_eq!(
        RunSession::start(&cfg, &fs, &changed, &request, &mut approval).err(),
        Some(PermissionError::ProgramChanged)
    );
    assert_eq!(approval.run_requests.len(), 0);
    let mut approval = ScriptedApproval::allow(&[]);
    let session = RunSession::start(&cfg, &fs, &original, &request, &mut approval).unwrap();
    assert_eq!(session.program_bytes(), original.bytes());
    assert_eq!(session.program_id(), original.id());
    assert_eq!(approval.run_requests.len(), 1);
}

#[test]
fn host_configuration_and_platform_are_bound_to_the_request() {
    let linux_cfg = config(Platform::Linux);
    let program = sample_program();
    let request = PermissionRequest::from_declarations(
        &linux_cfg,
        &program,
        &[linux_declaration(Operation::Read, "Downloads")],
    )
    .unwrap();
    let windows_fs = sample_fs(Platform::Windows);
    let mut approval = ScriptedApproval::allow(&[]);
    assert_eq!(
        RunSession::start(&linux_cfg, &windows_fs, &program, &request, &mut approval).err(),
        Some(PermissionError::UnsafeTarget(
            "The file system model and host policy use different platform rules."
        ))
    );
    let other_cfg = HostConfig::new(Platform::Linux, &["Users", "grace"], &[]);
    let fs = sample_fs(Platform::Linux);
    assert_eq!(
        RunSession::start(&other_cfg, &fs, &program, &request, &mut approval).err(),
        Some(PermissionError::HostChanged)
    );
    let unsafe_cfg = HostConfig::new(Platform::Linux, &["Users", "..", "ada"], &[]);
    assert!(matches!(
        PermissionRequest::from_declarations(&unsafe_cfg, &program, &[]),
        Err(PermissionError::InvalidPath(_))
    ));
    let unsafe_override = HostConfig::new(
        Platform::Windows,
        &["Users", "ada"],
        &[("Pictures", &["C:", "..", "Windows"])],
    );
    assert!(matches!(
        PermissionRequest::from_declarations(&unsafe_override, &program, &[]),
        Err(PermissionError::InvalidPath(_))
    ));
}

#[test]
fn ambiguous_case_variant_overrides_fail_closed() {
    let cfg = HostConfig::new(
        Platform::Windows,
        &["Users", "ada"],
        &[
            ("Pictures", &["Volumes", "D", "Pictures"]),
            ("PICTURES", &["Volumes", "E", "Pictures"]),
        ],
    );
    assert!(matches!(
        PermissionRequest::from_declarations(&cfg, &sample_program(), &[]),
        Err(PermissionError::InvalidPath(_))
    ));
}

#[test]
fn move_across_a_mount_is_refused_before_mutation() {
    let cfg = HostConfig::new(
        Platform::Linux,
        &["Users", "ada"],
        &[("Archive", &["mnt", "archive"])],
    );
    let request = PermissionRequest::from_declarations(
        &cfg,
        &sample_program(),
        &[Declaration::Move {
            from: "Downloads".into(),
            to: "Archive".into(),
        }],
    )
    .unwrap();
    let mut fs = sample_fs(Platform::Linux);
    fs.add_dir(&["mnt", "archive"]);
    fs.add_mount_point(&["mnt"]);
    assert_ne!(
        fs.mount_id(&["Users", "ada", "Downloads"]),
        fs.mount_id(&["mnt", "archive"])
    );
    let mut approval = ScriptedApproval::allow(&[]);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    assert_eq!(
        session
            .perform(&mut fs, &move_file("Downloads/a.txt", "Archive/a.txt"))
            .unwrap_err(),
        PermissionError::UnsafeTarget("A move cannot cross a mount or volume boundary.")
    );
    assert!(fs.exists(&["Users", "ada", "Downloads", "a.txt"]));
    assert!(!fs.exists(&["mnt", "archive", "a.txt"]));
}

#[test]
fn approved_folder_identity_change_is_refused() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Read, "Downloads")]);
    let mut fs = sample_fs(Platform::Linux);
    let mut approval = ScriptedApproval::allow(&[]);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    assert_eq!(
        session.perform(&mut fs, &read("Downloads/a.txt")).unwrap(),
        Outcome::Read(b"alpha".to_vec())
    );
    fs.replace_with_plain_dir(&["Users", "ada", "Downloads"]);
    fs.add_file(&["Users", "ada", "Downloads", "a.txt"], b"new");
    assert_eq!(
        session
            .perform(&mut fs, &read("Downloads/a.txt"))
            .unwrap_err(),
        PermissionError::FolderChanged { line: 1 }
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "a.txt"]),
        Some(b"new".to_vec())
    );
}

#[test]
fn mount_boundary_inside_grant_is_refused() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Read, "Downloads")]);
    let mut fs = sample_fs(Platform::Linux);
    fs.add_file(
        &["Users", "ada", "Downloads", "other", "mounted.txt"],
        b"mounted",
    );
    fs.add_mount_point(&["Users", "ada", "Downloads", "other"]);
    assert_ne!(
        fs.mount_id(&["Users", "ada", "Downloads"]),
        fs.mount_id(&["Users", "ada", "Downloads", "other"])
    );
    let mut approval = ScriptedApproval::allow(&[]);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    assert_eq!(
        session.perform(&mut fs, &read("Downloads/a.txt")).unwrap(),
        Outcome::Read(b"alpha".to_vec())
    );
    assert!(matches!(
        session.perform(&mut fs, &read("Downloads/other/mounted.txt")),
        Err(PermissionError::UnsafeTarget(
            "The target crosses a mount or volume boundary."
        ))
    ));
    let mounted_request = declarations(&[linux_declaration(Operation::Read, "Downloads/other")]);
    let mut approval = ScriptedApproval::allow(&[]);
    let mut session = start(&cfg, &fs, &mounted_request, &mut approval).unwrap();
    assert_eq!(
        session
            .perform(&mut fs, &read("Downloads/other/mounted.txt"))
            .unwrap(),
        Outcome::Read(b"mounted".to_vec())
    );
}

#[test]
fn hard_link_aliases_fail_closed_and_outside_sentinel_is_unchanged() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Read, "Downloads")]);
    let mut fs = sample_fs(Platform::Linux);
    fs.add_file(
        &["Users", "ada", "Secrets", "outside.txt"],
        b"outside sentinel",
    );
    fs.add_hard_link(
        &["Users", "ada", "Downloads", "leak.txt"],
        &["Users", "ada", "Secrets", "outside.txt"],
    );
    fs.add_hard_link(
        &["Users", "ada", "Downloads", "alias.txt"],
        &["Users", "ada", "Downloads", "a.txt"],
    );
    let mut approval = ScriptedApproval::allow(&[]);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    assert_eq!(
        fs.contents(&["Users", "ada", "Secrets", "outside.txt"]),
        Some(b"outside sentinel".to_vec())
    );
    assert!(matches!(
        session.perform(&mut fs, &read("Downloads/leak.txt")),
        Err(PermissionError::UnsafeTarget(_))
    ));
    assert!(matches!(
        session.perform(&mut fs, &read("Downloads/alias.txt")),
        Err(PermissionError::UnsafeTarget(_))
    ));
    assert!(matches!(
        session.perform(&mut fs, &read("Downloads/a.txt")),
        Err(PermissionError::UnsafeTarget(_))
    ));
    assert_eq!(
        session.perform(&mut fs, &read("Downloads/b.txt")).unwrap(),
        Outcome::Read(b"beta".to_vec())
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Secrets", "outside.txt"]),
        Some(b"outside sentinel".to_vec())
    );
}

#[test]
fn batch_approval_is_bound_to_the_folder_identity() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Delete, "Downloads")]);
    let mut fs = sample_fs(Platform::Linux);
    let mut approval =
        ScriptedApproval::allow(&[ActionVote::AllowSameScopeForRun, ActionVote::Deny]);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    assert_eq!(
        session
            .perform(&mut fs, &delete("Downloads/old/c.txt"))
            .unwrap(),
        Outcome::Deleted
    );
    fs.replace_with_plain_dir(&["Users", "ada", "Downloads", "old"]);
    fs.add_file(&["Users", "ada", "Downloads", "old", "c.txt"], b"new");
    assert_eq!(
        session
            .perform(&mut fs, &delete("Downloads/old/c.txt"))
            .unwrap_err(),
        PermissionError::DeniedByUser { line: 4 }
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "old", "c.txt"]),
        Some(b"new".to_vec())
    );
    assert_eq!(approval.prompts.len(), 2);
}

#[test]
fn cancellation_and_ended_prompt_input_deny_every_stage() {
    let cfg = config(Platform::Linux);
    let request = declarations(&[linux_declaration(Operation::Delete, "Downloads")]);
    let fs = sample_fs(Platform::Linux);
    for (vote, error) in [
        (RunVote::Cancelled, PermissionError::RunCancelled),
        (RunVote::InputEnded, PermissionError::RunInputEnded),
    ] {
        let mut approval = ScriptedApproval::new(vote, &[]);
        assert_eq!(
            RunSession::start(&cfg, &fs, &sample_program(), &request, &mut approval).err(),
            Some(error)
        );
        assert_eq!(approval.run_requests.len(), 1);
    }
    let mut fs = sample_fs(Platform::Linux);
    for (vote, error) in [
        (
            ActionVote::Cancelled,
            PermissionError::ActionCancelled { line: 4 },
        ),
        (
            ActionVote::InputEnded,
            PermissionError::ActionInputEnded { line: 4 },
        ),
    ] {
        let mut approval = ScriptedApproval::allow(&[vote]);
        let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
        assert_eq!(
            session
                .perform(&mut fs, &delete("Downloads/a.txt"))
                .unwrap_err(),
            error
        );
        assert_eq!(
            fs.contents(&["Users", "ada", "Downloads", "a.txt"]),
            Some(b"alpha".to_vec())
        );
    }
}

#[test]
fn windows_invalid_name_characters_and_drive_roots_fail_closed() {
    let cfg = windows_config();
    let request = PermissionRequest::from_declarations(
        &cfg,
        &sample_program(),
        &[linux_declaration(Operation::Read, "Downloads")],
    )
    .unwrap();
    let mut fs = sample_fs(Platform::Windows);
    let mut approval = ScriptedApproval::allow(&[]);
    let mut session = start(&cfg, &fs, &request, &mut approval).unwrap();
    for bad in [
        "Downloads/a*.txt",
        "Downloads/a?.txt",
        "Downloads/a|b.txt",
        "Downloads/a<b.txt",
        "Downloads/a>b.txt",
        "Downloads/a\"b.txt",
    ] {
        assert!(
            matches!(
                session.perform(&mut fs, &read(bad)),
                Err(PermissionError::InvalidPath(_))
            ),
            "accepted {bad:?}"
        );
    }
    let drive_cfg = HostConfig::new(
        Platform::Windows,
        &["Users", "ada"],
        &[("Pictures", &["D:"])],
    );
    let drive_request = PermissionRequest::from_declarations(
        &drive_cfg,
        &sample_program(),
        &[linux_declaration(Operation::Read, "Pictures")],
    )
    .unwrap();
    let mut drive_fs = SimFs::new(Platform::Windows);
    drive_fs.add_file(&["D:", "photo.jpg"], b"photo");
    drive_fs.add_file(&["E:", "secret.txt"], b"secret");
    let mut approval = ScriptedApproval::allow(&[]);
    let mut session = start(&drive_cfg, &drive_fs, &drive_request, &mut approval).unwrap();
    assert_eq!(
        session
            .perform(&mut drive_fs, &read("Pictures/photo.jpg"))
            .unwrap(),
        Outcome::Read(b"photo".to_vec())
    );
    assert!(matches!(
        session.perform(&mut drive_fs, &read("E:/secret.txt")),
        Err(PermissionError::InvalidPath(_))
    ));
    assert!(matches!(
        session.perform(&mut drive_fs, &read("Pictures/../E:/secret.txt")),
        Err(PermissionError::InvalidPath(_))
    ));
    assert_eq!(
        session
            .perform(&mut drive_fs, &read("Pictures/secret.txt"))
            .unwrap_err(),
        PermissionError::NotFound
    );
}
