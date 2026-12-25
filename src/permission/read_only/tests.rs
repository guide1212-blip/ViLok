use std::sync::{Arc, Barrier, Mutex};
use std::thread;

use super::*;
use crate::permission::{ActionPrompt, ActionVote, Platform, RunVote, TrustedApproval, Unattended};

struct ScriptedApproval {
    run: RunVote,
    run_requests: usize,
}

impl ScriptedApproval {
    fn allow() -> Self {
        Self {
            run: RunVote::Allow {
                acknowledge_broad: false,
            },
            run_requests: 0,
        }
    }

    fn new(run: RunVote) -> Self {
        Self {
            run,
            run_requests: 0,
        }
    }
}

impl TrustedApproval for ScriptedApproval {
    fn approve_run(&mut self, _: &PermissionRequest) -> RunVote {
        self.run_requests += 1;
        self.run
    }

    fn approve_action(&mut self, _: &ActionPrompt) -> ActionVote {
        panic!("read-only runs must not ask for a risky action");
    }
}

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

fn program() -> FrozenProgram {
    FrozenProgram::freeze(b"allow reading files in \"Downloads\"\nshow \"ok\"\n".to_vec())
}

fn folders(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

fn sample_fs(platform: Platform) -> SimFs {
    let mut fs = SimFs::new(platform);
    fs.add_file(&["Users", "ada", "Downloads", "a.txt"], b"alpha");
    fs.add_file(&["Users", "ada", "Downloads", "b.txt"], b"beta");
    fs.add_file(&["Users", "ada", "Downloads", "old", "c.txt"], b"gamma");
    fs.add_file(&["Users", "ada", "Downloads", "old", "yes"], b"yes");
    fs.add_file(&["Users", "ada", "Pictures", "keep.txt"], b"keep");
    fs.add_file(&["Users", "ada", "Reports", "april.txt"], b"april");
    fs.add_file(&["Users", "ada", "Secrets", "key.txt"], b"secret sentinel");
    fs.add_file(&["Users", "ada", "Downloads-old", "leak.txt"], b"leak");
    fs
}

#[test]
fn scoped_read_allows_positive_in_root_and_refuses_outside() {
    let cfg = config(Platform::Linux);
    let program = program();
    let request = ReadOnlyRequest::from_folders(&cfg, &program, &folders(&["Downloads"])).unwrap();
    assert_eq!(request.preview(), &["Read files in Downloads".to_string()]);
    assert_eq!(request.program_id(), program.id());
    let mut fs = sample_fs(Platform::Linux);
    let mut approval = ScriptedApproval::allow();
    let mut session = ReadOnlySession::start(&cfg, &fs, &program, &request, &mut approval).unwrap();
    assert_eq!(session.active_grants(), 1);
    assert_eq!(session.program_bytes(), program.bytes());
    assert_eq!(
        session.read(&mut fs, 1, "Downloads/a.txt").unwrap(),
        b"alpha"
    );
    assert_eq!(
        session.read(&mut fs, 2, "Downloads/old/c.txt").unwrap(),
        b"gamma"
    );
    assert!(matches!(
        session.read(&mut fs, 3, "Secrets/key.txt"),
        Err(PermissionError::NotAllowed {
            operation: Operation::Read,
            ..
        })
    ));
    assert!(matches!(
        session.read(&mut fs, 4, "Downloads-old/leak.txt"),
        Err(PermissionError::NotAllowed { .. })
    ));
    assert_eq!(
        session
            .read(&mut fs, 5, "Downloads/missing.txt")
            .unwrap_err(),
        PermissionError::NotFound
    );
    assert_eq!(
        session.read(&mut fs, 6, "Downloads/old").unwrap_err(),
        PermissionError::WrongKind
    );
    assert_eq!(approval.run_requests, 1);
    assert_eq!(
        fs.contents(&["Users", "ada", "Secrets", "key.txt"]),
        Some(b"secret sentinel".to_vec())
    );
}

#[test]
fn narrow_scope_and_parent_or_absolute_paths_are_refused() {
    let cfg = config(Platform::Linux);
    let program = program();
    let request =
        ReadOnlyRequest::from_folders(&cfg, &program, &folders(&["Downloads/old"])).unwrap();
    let mut fs = sample_fs(Platform::Linux);
    let mut approval = ScriptedApproval::allow();
    let mut session = ReadOnlySession::start(&cfg, &fs, &program, &request, &mut approval).unwrap();
    assert_eq!(
        session.read(&mut fs, 1, "Downloads/old/c.txt").unwrap(),
        b"gamma"
    );
    assert!(matches!(
        session.read(&mut fs, 2, "Downloads/a.txt"),
        Err(PermissionError::NotAllowed { .. })
    ));
    for bad in [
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
        assert!(
            matches!(
                session.read(&mut fs, 1, bad),
                Err(PermissionError::InvalidPath(_))
            ),
            "accepted {bad:?}"
        );
    }
    assert!(matches!(
        ReadOnlyRequest::from_folders(&cfg, &program, &folders(&["../Secrets"])),
        Err(PermissionError::InvalidPath(_))
    ));
}

#[test]
fn default_deny_unattended_cancelled_and_eof_deny() {
    let cfg = config(Platform::Linux);
    let program = program();
    let request = ReadOnlyRequest::from_folders(&cfg, &program, &[]).unwrap();
    let mut fs = sample_fs(Platform::Linux);
    let mut approval = ScriptedApproval::allow();
    let mut session = ReadOnlySession::start(&cfg, &fs, &program, &request, &mut approval).unwrap();
    assert_eq!(session.active_grants(), 0);
    assert!(matches!(
        session.read(&mut fs, 1, "Downloads/a.txt"),
        Err(PermissionError::NotAllowed { .. })
    ));

    let request = ReadOnlyRequest::from_folders(&cfg, &program, &folders(&["Downloads"])).unwrap();
    let mut unattended = Unattended;
    assert_eq!(
        ReadOnlySession::start(&cfg, &fs, &program, &request, &mut unattended)
            .err()
            .unwrap(),
        PermissionError::RunDenied
    );
    for (vote, error) in [
        (RunVote::Deny, PermissionError::RunDenied),
        (RunVote::Cancelled, PermissionError::RunCancelled),
        (RunVote::InputEnded, PermissionError::RunInputEnded),
    ] {
        let mut approval = ScriptedApproval::new(vote);
        assert_eq!(
            ReadOnlySession::start(&cfg, &fs, &program, &request, &mut approval)
                .err()
                .unwrap(),
            error
        );
        assert_eq!(approval.run_requests, 1);
    }
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "a.txt"]),
        Some(b"alpha".to_vec())
    );
}

#[test]
fn frozen_program_and_approvals_are_bound_to_one_run() {
    let cfg = config(Platform::Linux);
    let original = FrozenProgram::freeze(
        b"allow reading files in \"Downloads\"\nshow \"original\"\n".to_vec(),
    );
    let request = ReadOnlyRequest::from_folders(&cfg, &original, &folders(&["Downloads"])).unwrap();
    let changed = FrozenProgram::freeze(
        b"allow reading files in \"Downloads\"\nshow \"changed!\"\n".to_vec(),
    );
    let mut fs = sample_fs(Platform::Linux);
    let mut approval = ScriptedApproval::allow();
    assert_eq!(
        ReadOnlySession::start(&cfg, &fs, &changed, &request, &mut approval)
            .err()
            .unwrap(),
        PermissionError::ProgramChanged
    );
    assert_eq!(approval.run_requests, 0);

    let mut first_approval = ScriptedApproval::allow();
    {
        let mut first =
            ReadOnlySession::start(&cfg, &fs, &original, &request, &mut first_approval).unwrap();
        assert_eq!(first.program_bytes(), original.bytes());
        assert_eq!(first.read(&mut fs, 1, "Downloads/a.txt").unwrap(), b"alpha");
    }
    assert_eq!(first_approval.run_requests, 1);

    // A second run must ask again. The first run's grant and answer are gone.
    let mut second_approval = ScriptedApproval::new(RunVote::Deny);
    assert_eq!(
        ReadOnlySession::start(&cfg, &fs, &original, &request, &mut second_approval)
            .err()
            .unwrap(),
        PermissionError::RunDenied
    );
    assert_eq!(second_approval.run_requests, 1);

    let mut replay_approval = ScriptedApproval::allow();
    let mut replay =
        ReadOnlySession::start(&cfg, &fs, &original, &request, &mut replay_approval).unwrap();
    assert_eq!(
        replay.read(&mut fs, 1, "Downloads/a.txt").unwrap(),
        b"alpha"
    );
    assert_eq!(replay_approval.run_requests, 1);
}

#[test]
fn host_change_missing_root_and_invalid_host_parts_fail_closed() {
    let program = program();
    let linux_cfg = config(Platform::Linux);
    let request =
        ReadOnlyRequest::from_folders(&linux_cfg, &program, &folders(&["Downloads"])).unwrap();
    let fs = sample_fs(Platform::Linux);
    let mut approval = ScriptedApproval::allow();
    let other = HostConfig::new(Platform::Linux, &["Users", "grace"], &[]);
    assert_eq!(
        ReadOnlySession::start(&other, &fs, &program, &request, &mut approval)
            .err()
            .unwrap(),
        PermissionError::HostChanged
    );
    let windows_fs = sample_fs(Platform::Windows);
    assert_eq!(
        ReadOnlySession::start(&linux_cfg, &windows_fs, &program, &request, &mut approval)
            .err()
            .unwrap(),
        PermissionError::UnsafeTarget(
            "The file system model and host policy use different platform rules."
        )
    );
    let missing =
        ReadOnlyRequest::from_folders(&config(Platform::Linux), &program, &folders(&["downloads"]))
            .unwrap();
    assert_eq!(
        ReadOnlySession::start(
            &config(Platform::Linux),
            &fs,
            &program,
            &missing,
            &mut approval
        )
        .err()
        .unwrap(),
        PermissionError::NotFound
    );
    let unsafe_cfg = HostConfig::new(Platform::Linux, &["Users", "..", "ada"], &[]);
    assert!(matches!(
        ReadOnlyRequest::from_folders(&unsafe_cfg, &program, &[]),
        Err(PermissionError::InvalidPath(_))
    ));
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "a.txt"]),
        Some(b"alpha".to_vec())
    );
}

#[test]
fn approved_root_identity_change_is_refused() {
    let cfg = config(Platform::Linux);
    let program = program();
    let request = ReadOnlyRequest::from_folders(&cfg, &program, &folders(&["Downloads"])).unwrap();
    let mut fs = sample_fs(Platform::Linux);
    let mut approval = ScriptedApproval::allow();
    let mut session = ReadOnlySession::start(&cfg, &fs, &program, &request, &mut approval).unwrap();
    assert_eq!(
        session.read(&mut fs, 1, "Downloads/a.txt").unwrap(),
        b"alpha"
    );
    fs.replace_with_plain_dir(&["Users", "ada", "Downloads"]);
    fs.add_file(&["Users", "ada", "Downloads", "a.txt"], b"new");
    assert_eq!(
        session.read(&mut fs, 2, "Downloads/a.txt").unwrap_err(),
        PermissionError::FolderChanged { line: 2 }
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "a.txt"]),
        Some(b"new".to_vec())
    );
}

#[test]
fn links_reparse_points_and_mount_crossings_fail_closed() {
    let cfg = config(Platform::Linux);
    let program = program();
    let request = ReadOnlyRequest::from_folders(&cfg, &program, &folders(&["Downloads"])).unwrap();
    let mut fs = sample_fs(Platform::Linux);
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
    fs.add_link(&["Users", "ada", "Downloads", "loop"], &["loop"], false);
    fs.add_file(
        &["Users", "ada", "Downloads", "other", "mounted.txt"],
        b"mounted",
    );
    fs.add_mount_point(&["Users", "ada", "Downloads", "other"]);
    let mut approval = ScriptedApproval::allow();
    let mut session = ReadOnlySession::start(&cfg, &fs, &program, &request, &mut approval).unwrap();
    for bad in ["Downloads/escape", "Downloads/alias.txt", "Downloads/loop"] {
        assert!(
            matches!(
                session.read(&mut fs, 1, bad),
                Err(PermissionError::UnsafeTarget(_))
            ),
            "accepted link {bad}"
        );
    }
    assert!(matches!(
        session.read(&mut fs, 2, "Downloads/other/mounted.txt"),
        Err(PermissionError::UnsafeTarget(
            "The target crosses a mount or volume boundary."
        ))
    ));
    assert_eq!(
        session.read(&mut fs, 3, "Downloads/a.txt").unwrap(),
        b"alpha"
    );

    // A grant that itself names a mount root still stays inside its own mount.
    let mounted_request =
        ReadOnlyRequest::from_folders(&cfg, &program, &folders(&["Downloads/other"])).unwrap();
    let mut approval = ScriptedApproval::allow();
    let mut mounted =
        ReadOnlySession::start(&cfg, &fs, &program, &mounted_request, &mut approval).unwrap();
    assert_eq!(
        mounted
            .read(&mut fs, 4, "Downloads/other/mounted.txt")
            .unwrap(),
        b"mounted"
    );
    assert!(matches!(
        mounted.read(&mut fs, 5, "Downloads/a.txt"),
        Err(PermissionError::NotAllowed { .. })
    ));

    // A root that is itself a link or reparse point is refused before approval.
    fs.replace_with_link(
        &["Users", "ada", "Downloads"],
        &["Users", "ada", "Secrets"],
        true,
    );
    let mut approval = ScriptedApproval::allow();
    assert!(matches!(
        ReadOnlySession::start(&cfg, &fs, &program, &request, &mut approval),
        Err(PermissionError::UnsafeTarget(_))
    ));
}

#[test]
fn windows_junctions_device_paths_and_cases_fail_closed() {
    let cfg = windows_config();
    let program = program();
    let request = ReadOnlyRequest::from_folders(&cfg, &program, &folders(&["Downloads"])).unwrap();
    let mut fs = sample_fs(Platform::Windows);
    fs.add_file(&["Volumes", "D", "Elsewhere", "hidden.txt"], b"hidden");
    fs.add_junction(
        &["Users", "ada", "Downloads", "out"],
        &["Volumes", "D", "Elsewhere"],
    );
    fs.add_link(
        &["Users", "ada", "Downloads", "device"],
        &["C:", "Windows"],
        true,
    );
    let mut approval = ScriptedApproval::allow();
    let mut session = ReadOnlySession::start(&cfg, &fs, &program, &request, &mut approval).unwrap();
    assert!(matches!(
        session.read(&mut fs, 1, "Downloads/out/hidden.txt"),
        Err(PermissionError::UnsafeTarget(_))
    ));
    assert!(matches!(
        session.read(&mut fs, 2, "Downloads/device"),
        Err(PermissionError::UnsafeTarget(_))
    ));
    assert_eq!(
        session.read(&mut fs, 3, "downloads/A.TXT").unwrap(),
        b"alpha"
    );
    for bad in [
        "Downloads/a?.txt",
        "Downloads/a*.txt",
        "Downloads/a|b.txt",
        "Downloads/a<b.txt",
        "Downloads/a>b.txt",
        "Downloads/a\"b.txt",
        "Downloads/a.txt:secret",
        "Downloads/con.txt",
        "Downloads/a.txt.",
        "Downloads/a.txt ",
        "E:/secret.txt",
    ] {
        let line = 4;
        assert!(
            matches!(
                session.read(&mut fs, line, bad),
                Err(PermissionError::InvalidPath(_))
            ),
            "accepted {bad:?}"
        );
    }
    fs.replace_with_plain_dir(&["Users", "ada", "Downloads"]);
    fs.add_file(&["Users", "ada", "Downloads", "a.txt"], b"new");
    assert_eq!(
        session.read(&mut fs, 5, "Downloads/a.txt").unwrap_err(),
        PermissionError::FolderChanged { line: 5 }
    );
}

#[test]
fn unicode_and_drive_root_behavior_is_platform_specific() {
    let mut windows = sample_fs(Platform::Windows);
    windows.add_file(&["Users", "ada", "Café", "note.txt"], b"note");
    let cfg = HostConfig::new(Platform::Windows, &["Users", "ada"], &[]);
    let program = program();
    let request = ReadOnlyRequest::from_folders(&cfg, &program, &folders(&["Café"])).unwrap();
    let mut approval = ScriptedApproval::allow();
    let mut session =
        ReadOnlySession::start(&cfg, &windows, &program, &request, &mut approval).unwrap();
    assert_eq!(
        session.read(&mut windows, 1, "café/note.txt").unwrap(),
        b"note"
    );
    assert_eq!(
        session.read(&mut windows, 2, "Café/note.txt").unwrap(),
        b"note"
    );
    assert!(matches!(
        session.read(&mut windows, 3, "Cafe\u{0301}/note.txt"),
        Err(PermissionError::InvalidPath(_))
    ));

    let drive_cfg = HostConfig::new(
        Platform::Windows,
        &["Users", "ada"],
        &[("Pictures", &["D:"])],
    );
    let drive_request =
        ReadOnlyRequest::from_folders(&drive_cfg, &program, &folders(&["Pictures"])).unwrap();
    let mut drive_fs = SimFs::new(Platform::Windows);
    drive_fs.add_file(&["D:", "photo.jpg"], b"photo");
    drive_fs.add_file(&["E:", "secret.txt"], b"secret");
    let mut approval = ScriptedApproval::allow();
    let mut session = ReadOnlySession::start(
        &drive_cfg,
        &drive_fs,
        &program,
        &drive_request,
        &mut approval,
    )
    .unwrap();
    assert_eq!(
        session
            .read(&mut drive_fs, 4, "Pictures/photo.jpg")
            .unwrap(),
        b"photo"
    );
    assert!(matches!(
        session.read(&mut drive_fs, 5, "E:/secret.txt"),
        Err(PermissionError::InvalidPath(_))
    ));
    assert_eq!(
        session
            .read(&mut drive_fs, 6, "Pictures/secret.txt")
            .unwrap_err(),
        PermissionError::NotFound
    );

    let linux = sample_fs(Platform::Linux);
    let linux_cfg = config(Platform::Linux);
    let missing =
        ReadOnlyRequest::from_folders(&linux_cfg, &program, &folders(&["downloads"])).unwrap();
    let mut approval = ScriptedApproval::allow();
    assert_eq!(
        ReadOnlySession::start(&linux_cfg, &linux, &program, &missing, &mut approval)
            .err()
            .unwrap(),
        PermissionError::NotFound
    );
}

#[test]
fn hard_link_aliases_fail_closed_and_keep_outside_sentinel() {
    let cfg = config(Platform::Linux);
    let program = program();
    let request = ReadOnlyRequest::from_folders(&cfg, &program, &folders(&["Downloads"])).unwrap();
    let mut fs = sample_fs(Platform::Linux);
    fs.add_hard_link(
        &["Users", "ada", "Secrets", "key.txt"],
        &["Users", "ada", "Downloads", "leak.txt"],
    );
    fs.add_hard_link(
        &["Users", "ada", "Downloads", "a.txt"],
        &["Users", "ada", "Downloads", "alias.txt"],
    );
    let mut approval = ScriptedApproval::allow();
    let mut session = ReadOnlySession::start(&cfg, &fs, &program, &request, &mut approval).unwrap();
    for bad in [
        "Downloads/leak.txt",
        "Downloads/a.txt",
        "Downloads/alias.txt",
    ] {
        assert!(
            matches!(
                session.read(&mut fs, 1, bad),
                Err(PermissionError::UncertainObject(_))
            ),
            "accepted hard link {bad}"
        );
    }
    assert_eq!(
        session.read(&mut fs, 2, "Downloads/b.txt").unwrap(),
        b"beta"
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Secrets", "key.txt"]),
        Some(b"secret sentinel".to_vec())
    );
}

#[test]
fn hard_link_created_after_approval_is_refused() {
    let cfg = config(Platform::Linux);
    let program = program();
    let request = ReadOnlyRequest::from_folders(&cfg, &program, &folders(&["Downloads"])).unwrap();
    let mut fs = sample_fs(Platform::Linux);
    let mut approval = ScriptedApproval::allow();
    let mut session = ReadOnlySession::start(&cfg, &fs, &program, &request, &mut approval).unwrap();
    fs.add_hard_link(
        &["Users", "ada", "Secrets", "key.txt"],
        &["Users", "ada", "Downloads", "late.txt"],
    );
    fs.add_hard_link(
        &["Users", "ada", "Downloads", "a.txt"],
        &["Users", "ada", "Downloads", "late2.txt"],
    );
    assert!(matches!(
        session.read(&mut fs, 1, "Downloads/late.txt"),
        Err(PermissionError::UncertainObject(_))
    ));
    assert!(matches!(
        session.read(&mut fs, 2, "Downloads/a.txt"),
        Err(PermissionError::UncertainObject(_))
    ));
    assert_eq!(
        session.read(&mut fs, 3, "Downloads/b.txt").unwrap(),
        b"beta"
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Secrets", "key.txt"]),
        Some(b"secret sentinel".to_vec())
    );
}

#[test]
fn changed_file_after_authorization_is_refused_without_read() {
    let cfg = config(Platform::Linux);
    let program = program();
    let request = ReadOnlyRequest::from_folders(&cfg, &program, &folders(&["Downloads"])).unwrap();
    let mut fs = sample_fs(Platform::Linux);
    let mut approval = ScriptedApproval::allow();
    let mut session = ReadOnlySession::start(&cfg, &fs, &program, &request, &mut approval).unwrap();
    let authorized = session.authorize_read(&fs, 1, "Downloads/b.txt").unwrap();
    // Same file identity, new bytes. The snapshot version must catch it.
    fs.mutate_file(&["Users", "ada", "Downloads", "b.txt"], b"changed");
    assert_eq!(
        authorized.apply(&mut fs).unwrap_err(),
        PermissionError::ChangedDuringApproval { line: 1 }
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Downloads", "b.txt"]),
        Some(b"changed".to_vec())
    );
    assert_eq!(
        fs.contents(&["Users", "ada", "Secrets", "key.txt"]),
        Some(b"secret sentinel".to_vec())
    );
}

#[test]
fn barrier_swap_between_check_and_apply_refuses_and_keeps_sentinel() {
    let cfg = config(Platform::Linux);
    let program = program();
    let request = ReadOnlyRequest::from_folders(&cfg, &program, &folders(&["Downloads"])).unwrap();
    let fs = sample_fs(Platform::Linux);
    let mut approval = ScriptedApproval::allow();
    let mut session = ReadOnlySession::start(&cfg, &fs, &program, &request, &mut approval).unwrap();
    let shared = Arc::new(Mutex::new(fs));
    let go = Arc::new(Barrier::new(2));
    let mutated = Arc::new(Barrier::new(2));
    let attacker_shared = Arc::clone(&shared);
    let attacker_go = Arc::clone(&go);
    let attacker_mutated = Arc::clone(&mutated);
    let attacker = thread::spawn(move || {
        attacker_go.wait();
        {
            let mut guard = attacker_shared.lock().unwrap();
            guard.replace_with_link(
                &["Users", "ada", "Downloads"],
                &["Users", "ada", "Secrets"],
                true,
            );
        }
        attacker_mutated.wait();
    });
    let authorized = {
        let guard = shared.lock().unwrap();
        session
            .authorize_read(&guard, 7, "Downloads/a.txt")
            .unwrap()
    };
    go.wait();
    mutated.wait();
    attacker.join().unwrap();
    let mut guard = shared.lock().unwrap();
    assert_eq!(
        authorized.apply(&mut guard).unwrap_err(),
        PermissionError::ChangedDuringApproval { line: 7 }
    );
    assert_eq!(
        guard.contents(&["Users", "ada", "Secrets", "key.txt"]),
        Some(b"secret sentinel".to_vec())
    );
}

#[test]
fn read_only_request_has_no_broad_or_write_surface() {
    let cfg = config(Platform::Linux);
    let program = program();
    assert!(matches!(
        ReadOnlyRequest::from_folders(&cfg, &program, &folders(&["Downloads/../Secrets"])),
        Err(PermissionError::InvalidPath(_))
    ));
    assert!(ReadOnlyRequest::from_folders(&cfg, &program, &folders(&["Downloads"])).is_ok());
    // The approval flow is separate from script paths. A path that looks like
    // an answer cannot approve anything; only TrustedApproval::approve_run can.
    let fs = sample_fs(Platform::Linux);
    let request = ReadOnlyRequest::from_folders(&cfg, &program, &folders(&["Downloads"])).unwrap();
    let mut approval = ScriptedApproval::new(RunVote::Deny);
    assert_eq!(
        ReadOnlySession::start(&cfg, &fs, &program, &request, &mut approval)
            .err()
            .unwrap(),
        PermissionError::RunDenied
    );
    assert_eq!(approval.run_requests, 1);
}
