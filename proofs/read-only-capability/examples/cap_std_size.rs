mod support;

use std::fs;
use std::io::{self, Read};

use cap_std::ambient_authority;
use cap_std::fs::Dir;

fn main() -> io::Result<()> {
    let temp = support::TempRoot::new()?;
    let root = temp.path().join("approved");
    fs::create_dir(&root)?;
    fs::write(root.join("sentinel.txt"), b"synthetic proof bytes")?;
    let capability = Dir::open_ambient_dir(&root, ambient_authority())?;
    let mut file = capability.open("sentinel.txt")?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    assert_eq!(bytes, b"synthetic proof bytes");
    Ok(())
}
