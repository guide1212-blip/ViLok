#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod linux {
    use std::ffi::CString;
    use std::io::{self, Read};
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::MetadataExt;
    use std::path::{Component, Path, PathBuf};

    use crate::protocol::RootIdentity;

    const AT_FDCWD: i32 = -100;
    const O_RDONLY: u64 = 0;
    const O_CLOEXEC: u64 = 0o2_000_000;
    const O_DIRECTORY: u64 = 0o200_000;
    const O_NONBLOCK: u64 = 0o4_000;
    const O_NOFOLLOW: u64 = 0o400_000;
    const RESOLVE_NO_XDEV: u64 = 0x01;
    const RESOLVE_NO_SYMLINKS: u64 = 0x04;
    const RESOLVE_BENEATH: u64 = 0x08;
    const MAX_READ_BYTES: usize = 1024 * 1024;
    const MAX_PATH_BYTES: usize = 4096;
    const MAX_COMPONENT_BYTES: usize = 255;
    const SYS_OPENAT2: std::ffi::c_long = 437;

    #[repr(C)]
    struct OpenHow {
        flags: u64,
        mode: u64,
        resolve: u64,
    }

    unsafe extern "C" {
        fn syscall(number: std::ffi::c_long, ...) -> std::ffi::c_long;
    }

    pub struct ReadCapability {
        root: std::fs::File,
        root_path: PathBuf,
        identity: RootIdentity,
    }

    impl ReadCapability {
        pub fn open(root_path: &Path) -> io::Result<Self> {
            if !root_path.is_absolute()
                || root_path
                    .components()
                    .any(|component| matches!(component, Component::ParentDir | Component::CurDir))
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "The approved root must be an absolute, normalized host path.",
                ));
            }
            let root = open_root_path(root_path)?;
            let identity = identity(&root)?;
            Ok(Self {
                root,
                root_path: root_path.to_path_buf(),
                identity,
            })
        }

        pub fn identity(&self) -> io::Result<RootIdentity> {
            Ok(self.identity)
        }

        pub fn verify_root_identity(&self) -> io::Result<()> {
            let current = open_root_path(&self.root_path)?;
            if identity(&current)? != self.identity {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "The approved root identity changed.",
                ));
            }
            Ok(())
        }

        pub fn read(&self, relative_path: &str, max_bytes: usize) -> io::Result<Vec<u8>> {
            validate_relative(relative_path)?;
            if max_bytes > MAX_READ_BYTES {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "The proof read limit cannot exceed 1 MiB.",
                ));
            }
            self.verify_root_identity()?;
            let path = CString::new(relative_path.as_bytes()).map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidInput, "The path contains a NUL byte.")
            })?;
            let mut file = open_relative(
                self.root.as_raw_fd(),
                &path,
                O_RDONLY | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK,
                RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS | RESOLVE_NO_XDEV,
            )?;
            ensure_regular_unaliased(&file)?;
            let limit = u64::try_from(max_bytes)
                .ok()
                .and_then(|value| value.checked_add(1))
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "The read limit is too large.")
                })?;
            let mut bytes = Vec::new();
            (&mut file).take(limit).read_to_end(&mut bytes)?;
            if bytes.len() > max_bytes {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "The file exceeds the proof read limit.",
                ));
            }
            ensure_regular_unaliased(&file)?;
            Ok(bytes)
        }
    }

    fn open_root_path(path: &Path) -> io::Result<std::fs::File> {
        let path = CString::new(path.as_os_str().as_bytes()).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "The root path contains a NUL byte.",
            )
        })?;
        open_relative(
            AT_FDCWD,
            &path,
            O_RDONLY | O_CLOEXEC | O_DIRECTORY,
            RESOLVE_NO_SYMLINKS,
        )
    }

    fn open_relative(
        directory_fd: i32,
        path: &CString,
        flags: u64,
        resolve: u64,
    ) -> io::Result<std::fs::File> {
        let how = OpenHow {
            flags,
            mode: 0,
            resolve,
        };
        // The descriptor is converted to File only after the kernel returns a nonnegative fd.
        let fd = unsafe {
            syscall(
                SYS_OPENAT2,
                directory_fd,
                path.as_ptr(),
                &how as *const OpenHow,
                std::mem::size_of::<OpenHow>(),
            )
        };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(unsafe { std::fs::File::from_raw_fd(fd as i32) })
    }

    fn identity(file: &std::fs::File) -> io::Result<RootIdentity> {
        let metadata = file.metadata()?;
        Ok(RootIdentity::new(
            metadata.dev(),
            u128::from(metadata.ino()),
        ))
    }

    fn ensure_regular_unaliased(file: &std::fs::File) -> io::Result<()> {
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.nlink() != 1 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Only unaliased regular files are supported.",
            ));
        }
        Ok(())
    }

    fn validate_relative(path: &str) -> io::Result<()> {
        if path.is_empty()
            || path.len() > MAX_PATH_BYTES
            || path.starts_with('/')
            || path.starts_with('\\')
            || path.contains('\\')
            || path.contains(':')
            || path
                .chars()
                .any(|character| character.is_control() || is_uncertain_unicode(character))
            || path.split('/').any(|part| {
                part.is_empty() || part.len() > MAX_COMPONENT_BYTES || part == "." || part == ".."
            })
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "The path is not a safe scoped relative path.",
            ));
        }
        Ok(())
    }

    fn is_uncertain_unicode(character: char) -> bool {
        matches!(
            character,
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
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
pub use linux::ReadCapability;

#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
pub struct ReadCapability;

#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
impl ReadCapability {
    pub fn open(_: &std::path::Path) -> std::io::Result<Self> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "The native capability proof is verified only on Linux x86_64 and aarch64.",
        ))
    }

    pub fn identity(&self) -> std::io::Result<crate::protocol::RootIdentity> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "The native capability proof is verified only on Linux x86_64 and aarch64.",
        ))
    }

    pub fn verify_root_identity(&self) -> std::io::Result<()> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "The native capability proof is verified only on Linux x86_64 and aarch64.",
        ))
    }

    pub fn read(&self, _: &str, _: usize) -> std::io::Result<Vec<u8>> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "The native capability proof is verified only on Linux x86_64 and aarch64.",
        ))
    }
}
