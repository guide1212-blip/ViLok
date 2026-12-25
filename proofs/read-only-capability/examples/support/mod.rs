use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub struct TempRoot(PathBuf);

impl TempRoot {
    pub fn new() -> io::Result<Self> {
        let base = std::env::temp_dir();
        for suffix in 0..100 {
            let path = base.join(format!(
                "vilok-read-only-measure-{}-{suffix}",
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
            "Could not create a unique disposable measurement root.",
        ))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0)
            .expect("remove only the disposable root created by this example");
    }
}
