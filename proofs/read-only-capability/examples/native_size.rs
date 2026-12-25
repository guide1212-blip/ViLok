mod support;

use std::fs;
use std::io;

use vilok_read_only_capability_proof::native::ReadCapability;

fn main() -> io::Result<()> {
    let temp = support::TempRoot::new()?;
    let root = temp.path().join("approved");
    fs::create_dir(&root)?;
    fs::write(root.join("sentinel.txt"), b"synthetic proof bytes")?;
    let capability = ReadCapability::open(&root)?;
    assert_eq!(
        capability.read("sentinel.txt", 1024)?,
        b"synthetic proof bytes"
    );
    Ok(())
}
