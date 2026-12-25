#![cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier, mpsc};
use std::thread;

use vilok_read_only_capability_proof::native::ReadCapability;

struct TempRoot(PathBuf);

impl TempRoot {
    fn new() -> io::Result<Self> {
        let base = std::env::temp_dir();
        for suffix in 0..100 {
            let path = base.join(format!(
                "vilok-read-only-proof-{}-{suffix}",
                std::process::id()
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Could not create a unique disposable test root.",
        ))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("remove only the disposable root created by this test");
    }
}

#[test]
fn positive_read_and_sibling_prefix_confusion() -> io::Result<()> {
    let temp = TempRoot::new()?;
    let root = temp.path().join("approved");
    let sibling = temp.path().join("approved-old");
    fs::create_dir(&root)?;
    fs::create_dir(&sibling)?;
    fs::write(root.join("inside.txt"), b"safe in-root bytes")?;
    fs::write(root.join("Café.txt"), b"exact Unicode name")?;
    fs::write(sibling.join("sentinel.txt"), b"synthetic outside sentinel")?;

    let capability = ReadCapability::open(&root)?;
    assert_eq!(capability.read("inside.txt", 1024)?, b"safe in-root bytes");
    assert_eq!(capability.read("Café.txt", 1024)?, b"exact Unicode name");
    assert!(capability.read("café.txt", 1024).is_err());
    assert!(capability.read("approved-old/sentinel.txt", 1024).is_err());
    assert!(
        capability
            .read("../approved-old/sentinel.txt", 1024)
            .is_err()
    );
    assert_eq!(
        fs::read(sibling.join("sentinel.txt"))?,
        b"synthetic outside sentinel"
    );
    Ok(())
}

#[test]
fn unsafe_path_forms_are_rejected_before_opening() -> io::Result<()> {
    let temp = TempRoot::new()?;
    let root = temp.path().join("approved");
    fs::create_dir(&root)?;
    let capability = ReadCapability::open(&root)?;
    for path in [
        "/definitely-not-opened",
        "../outside",
        "inside/../../outside",
        "C:/Windows/win.ini",
        "C:relative.txt",
        "//server/share/file",
        "\\\\?\\C:\\device",
        "file.txt:alternate",
        "Cafe\u{0301}.txt",
    ] {
        assert!(
            capability.read(path, 1024).is_err(),
            "accepted unsafe path {path:?}"
        );
    }
    Ok(())
}

#[test]
fn symlinks_are_rejected_even_when_the_target_is_inside_the_root() -> io::Result<()> {
    use std::os::unix::fs::symlink;

    let temp = TempRoot::new()?;
    let root = temp.path().join("approved");
    fs::create_dir(&root)?;
    fs::write(root.join("inside.txt"), b"safe bytes")?;
    fs::write(
        temp.path().join("outside.txt"),
        b"synthetic outside sentinel",
    )?;
    symlink("inside.txt", root.join("in-root-link"))?;
    symlink(temp.path().join("outside.txt"), root.join("outside-link"))?;

    let capability = ReadCapability::open(&root)?;
    assert!(capability.read("in-root-link", 1024).is_err());
    assert!(capability.read("outside-link", 1024).is_err());
    assert_eq!(
        fs::read(temp.path().join("outside.txt"))?,
        b"synthetic outside sentinel"
    );
    Ok(())
}

#[test]
fn hard_link_to_outside_sentinel_is_rejected() -> io::Result<()> {
    let temp = TempRoot::new()?;
    let root = temp.path().join("approved");
    fs::create_dir(&root)?;
    let sentinel = temp.path().join("outside-sentinel.txt");
    fs::write(&sentinel, b"synthetic outside sentinel")?;
    fs::hard_link(&sentinel, root.join("alias.txt"))?;

    let capability = ReadCapability::open(&root)?;
    assert!(capability.read("alias.txt", 1024).is_err());
    assert_eq!(fs::read(&sentinel)?, b"synthetic outside sentinel");
    Ok(())
}

#[test]
fn oversized_reads_return_no_partial_file_contents() -> io::Result<()> {
    let temp = TempRoot::new()?;
    let root = temp.path().join("approved");
    fs::create_dir(&root)?;
    fs::write(root.join("large.txt"), b"more than five bytes")?;
    let capability = ReadCapability::open(&root)?;

    assert!(capability.read("large.txt", 5).is_err());
    assert!(capability.read("large.txt", usize::MAX).is_err());
    Ok(())
}

#[test]
fn directory_replaced_during_prompt_is_refused_without_reading_outside() -> io::Result<()> {
    use std::os::unix::fs::symlink;

    let temp = TempRoot::new()?;
    let root = temp.path().join("approved");
    let outside = temp.path().join("outside");
    fs::create_dir(&root)?;
    fs::create_dir(root.join("docs"))?;
    fs::create_dir(&outside)?;
    fs::write(root.join("docs/readme.txt"), b"approved bytes")?;
    fs::write(outside.join("sentinel.txt"), b"synthetic outside sentinel")?;
    let capability = ReadCapability::open(&root)?;

    let prompt_open = Arc::new(Barrier::new(2));
    let worker_prompt = Arc::clone(&prompt_open);
    let root_for_worker = root.clone();
    let outside_for_worker = outside.clone();
    let (replacement_tx, replacement_rx) = mpsc::sync_channel(1);
    let worker = thread::spawn(move || -> io::Result<()> {
        worker_prompt.wait();
        let result = fs::rename(
            root_for_worker.join("docs"),
            root_for_worker.join("docs-before-swap"),
        )
        .and_then(|()| symlink(outside_for_worker, root_for_worker.join("docs")));
        replacement_tx
            .send(result)
            .expect("the test is waiting for the replacement result");
        Ok(())
    });
    prompt_open.wait();
    replacement_rx
        .recv()
        .expect("swap worker did not report its result")?;
    worker.join().expect("swap worker did not panic")?;

    assert!(capability.read("docs/sentinel.txt", 1024).is_err());
    assert_eq!(
        fs::read(outside.join("sentinel.txt"))?,
        b"synthetic outside sentinel"
    );
    Ok(())
}

#[test]
fn approved_root_replaced_during_prompt_fails_identity_revalidation() -> io::Result<()> {
    use std::os::unix::fs::symlink;

    let temp = TempRoot::new()?;
    let root = temp.path().join("approved");
    let original = temp.path().join("approved-before-swap");
    let outside = temp.path().join("outside");
    fs::create_dir(&root)?;
    fs::create_dir(&outside)?;
    fs::write(root.join("readme.txt"), b"approved bytes")?;
    fs::write(outside.join("sentinel.txt"), b"synthetic outside sentinel")?;
    let capability = ReadCapability::open(&root)?;

    let prompt_open = Arc::new(Barrier::new(2));
    let worker_prompt = Arc::clone(&prompt_open);
    let root_for_worker = root.clone();
    let original_for_worker = original.clone();
    let outside_for_worker = outside.clone();
    let (replacement_tx, replacement_rx) = mpsc::sync_channel(1);
    let worker = thread::spawn(move || -> io::Result<()> {
        worker_prompt.wait();
        let result = fs::rename(&root_for_worker, &original_for_worker)
            .and_then(|()| symlink(outside_for_worker, &root_for_worker));
        replacement_tx
            .send(result)
            .expect("the test is waiting for the replacement result");
        Ok(())
    });
    prompt_open.wait();
    replacement_rx
        .recv()
        .expect("swap worker did not report its result")?;
    worker.join().expect("swap worker did not panic")?;

    assert!(capability.verify_root_identity().is_err());
    assert!(capability.read("sentinel.txt", 1024).is_err());
    assert_eq!(
        fs::read(outside.join("sentinel.txt"))?,
        b"synthetic outside sentinel"
    );
    Ok(())
}

#[test]
fn cap_std_containment_and_in_root_symlink_behavior() -> io::Result<()> {
    use cap_std::ambient_authority;
    use cap_std::fs::Dir;
    use std::io::Read;
    use std::os::unix::fs::symlink;

    let temp = TempRoot::new()?;
    let root = temp.path().join("approved");
    fs::create_dir(&root)?;
    fs::write(root.join("inside.txt"), b"safe in-root bytes")?;
    fs::write(
        temp.path().join("outside.txt"),
        b"synthetic outside sentinel",
    )?;
    symlink("inside.txt", root.join("in-root-link"))?;
    symlink(temp.path().join("outside.txt"), root.join("outside-link"))?;
    let capability = Dir::open_ambient_dir(&root, ambient_authority())?;

    let mut file = capability.open("inside.txt")?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    assert_eq!(bytes, b"safe in-root bytes");
    assert!(capability.open("../outside.txt").is_err());
    assert!(capability.open("outside-link").is_err());
    let mut linked_file = capability.open("in-root-link")?;
    let mut linked_bytes = Vec::new();
    linked_file.read_to_end(&mut linked_bytes)?;
    assert_eq!(linked_bytes, b"safe in-root bytes");
    Ok(())
}
