//! Sibling temporary files owned by one save. The destination changes only after preparation
//! succeeds; concurrent saves have separate files and the last successful replacement wins.
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let permissions = match fs::metadata(path) {
        Ok(meta) if meta.is_file() => Some(meta.permissions()),
        Ok(_) => None,
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    // A new document gets the usual mode (0666 less the umask); a replaced one keeps its own,
    // and its temporary file stays private until that mode is applied.
    let private = permissions.is_some();
    replace_with(path, private, |file| {
        file.write_all(bytes)?;
        finish(file, permissions, |f, p| f.set_permissions(p), File::sync_all)
    })
}

/// Applies the replaced document's mode and flushes the prepared file. A file system that can't
/// do either at all (a GVFS-mounted SMB share answers chmod with EOPNOTSUPP, some network mounts
/// can't fsync) still gets the document: the step is skipped and the save goes on. Any other
/// failure is a failed save.
fn finish(
    file: &File,
    permissions: Option<fs::Permissions>,
    chmod: impl FnOnce(&File, fs::Permissions) -> io::Result<()>,
    sync: impl FnOnce(&File) -> io::Result<()>,
) -> io::Result<()> {
    if let Some(permissions) = permissions {
        chmod(file, permissions).or_else(skip_unsupported)?;
    }
    // Synchronize the prepared file before replacing the destination. Directory durability
    // and network-filesystem/power-loss guarantees are outside this operation's contract.
    sync(file).or_else(skip_unsupported)
}

fn skip_unsupported(e: io::Error) -> io::Result<()> {
    if unsupported_on(&e, cfg!(unix), cfg!(target_vendor = "apple")) { Ok(()) } else { Err(e) }
}

/// True when a step failed only because the file system cannot do it: an unsupported-operation
/// error (EOPNOTSUPP/ENOTSUP, ENOSYS), on Unix ENOTTY (25, what `fcntl(F_FULLFSYNC)` returns on
/// volumes that can't flush; on Windows 25 is ERROR_SEEK, a real failure), and on Apple targets
/// ENOTSUP (45; older std left it uncategorized there).
fn unsupported_on(e: &io::Error, unix: bool, apple: bool) -> bool {
    let raw = e.raw_os_error();
    e.kind() == io::ErrorKind::Unsupported || (unix && raw == Some(25)) || (apple && raw == Some(45))
}

fn replace_with(path: &Path, private: bool, prepare: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let mut temp = Temporary::create(path, private)?;
    prepare(temp.file()?)?;
    temp.commit(path)
}

struct Temporary {
    path: PathBuf,
    file: Option<File>,
    committed: bool,
}

impl Temporary {
    /// `private`: create the file readable by its owner only (0600) rather than with the default
    /// mode (0666 less the umask).
    fn create(destination: &Path, private: bool) -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        if destination.file_name().is_none() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "save destination needs a file name"));
        }
        // A short name also works beside a destination already at the filename-length limit.
        for _ in 0..128 {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = destination.with_file_name(format!(".wordcraft-save-{}-{id}.tmp", std::process::id()));
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            if private {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            #[cfg(not(unix))]
            let _ = private;
            match options.open(&path) {
                Ok(file) => return Ok(Self { path, file: Some(file), committed: false }),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(io::ErrorKind::AlreadyExists, "could not create a save temporary file"))
    }

    fn file(&mut self) -> io::Result<&mut File> {
        self.file.as_mut().ok_or_else(|| io::Error::other("save temporary file is closed"))
    }

    fn commit(mut self, destination: &Path) -> io::Result<()> {
        // Close before replacement, including on Windows.
        drop(self.file.take());
        fs::rename(&self.path, destination)?;
        self.committed = true;
        Ok(())
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        drop(self.file.take());
        if !self.committed {
            // If filesystem permissions change, cleanup can fail too. Never remove a neighbour
            // or the destination to compensate for a failed save.
            let _ = fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path =
                std::env::temp_dir().join(format!("wordcraft-save-owner-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn target(&self) -> PathBuf {
            self.0.join("original.docx")
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn partial_and_complete_preparation_failures_leave_original_and_no_owned_temp() {
        for partial in [true, false] {
            let d = Scratch::new();
            let path = d.target();
            fs::write(&path, b"Original bytes.").unwrap();
            let err = replace_with(&path, true, |file| {
                file.write_all(if partial { b"Partial" } else { b"Complete replacement bytes." })?;
                Err(io::Error::other("injected preparation failure"))
            })
            .unwrap_err();
            assert!(err.to_string().contains("injected"));
            assert_eq!(fs::read(&path).unwrap(), b"Original bytes.");
            assert_eq!(fs::read_dir(&d.0).unwrap().count(), 1);
        }
    }

    #[test]
    fn overlapping_prepared_saves_keep_separate_bytes_and_commit_complete_files() {
        let d = Scratch::new();
        let path = d.target();
        fs::write(&path, b"Original bytes.").unwrap();
        let mut first = Temporary::create(&path, true).unwrap();
        let mut second = Temporary::create(&path, true).unwrap();
        assert_ne!(first.path, second.path);
        first.file().unwrap().write_all(b"First complete save.").unwrap();
        second.file().unwrap().write_all(b"Second complete save.").unwrap();
        first.file().unwrap().sync_all().unwrap();
        second.file().unwrap().sync_all().unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"Original bytes.");
        first.commit(&path).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"First complete save.");
        second.commit(&path).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"Second complete save.");
        assert_eq!(fs::read_dir(&d.0).unwrap().count(), 1);
    }

    /// Exports (`write_file`) replace the destination instead of truncating it in place: another
    /// hard link to the old file keeps the old bytes, and no temporary file is left behind.
    #[test]
    fn write_file_replaces_the_destination_instead_of_truncating_it() {
        let d = Scratch::new();
        let path = d.target();
        let alias = d.0.join("alias.docx");
        fs::write(&path, b"Original bytes.").unwrap();
        fs::hard_link(&path, &alias).unwrap();
        crate::io::write_file(&path.to_string_lossy(), b"Exported bytes.").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"Exported bytes.");
        assert_eq!(fs::read(&alias).unwrap(), b"Original bytes.");
        assert_eq!(fs::read_dir(&d.0).unwrap().count(), 2);
    }

    /// Issue kruboffice-desktop#5: saving to a GVFS-mounted SMB share failed with
    /// "Operation not supported (os error 95)" because the share can't chmod. A file system that
    /// can't chmod or fsync still gets the document; any other failure still fails the save.
    #[test]
    fn unsupported_chmod_or_flush_still_saves_but_real_failures_do_not() {
        let unsupported = || io::Error::from(io::ErrorKind::Unsupported);
        let d = Scratch::new();
        let path = d.target();
        fs::write(&path, b"Original bytes.").unwrap();
        let perms = fs::metadata(&path).unwrap().permissions();
        replace_with(&path, true, |file| {
            file.write_all(b"Saved on a share.")?;
            finish(file, Some(perms.clone()), |_, _| Err(unsupported()), |_| Err(unsupported()))
        })
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"Saved on a share.");
        assert_eq!(fs::read_dir(&d.0).unwrap().count(), 1, "no temporary file is left behind");

        for (chmod_fails, why) in [(true, "chmod"), (false, "fsync")] {
            let err = replace_with(&path, true, |file| {
                file.write_all(b"Lost?")?;
                let real = || io::Error::from(io::ErrorKind::StorageFull);
                if chmod_fails {
                    finish(file, Some(perms.clone()), |_, _| Err(real()), |_| Ok(()))
                } else {
                    finish(file, Some(perms.clone()), |_, _| Ok(()), |_| Err(real()))
                }
            })
            .unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::StorageFull, "a real {why} failure fails the save");
            assert_eq!(fs::read(&path).unwrap(), b"Saved on a share.");
            assert_eq!(fs::read_dir(&d.0).unwrap().count(), 1);
        }
    }

    /// The raw codes per platform, testable on any host.
    #[test]
    fn unsupported_codes_per_platform() {
        let raw = io::Error::from_raw_os_error;
        assert!(unsupported_on(&io::Error::from(io::ErrorKind::Unsupported), false, false));
        assert!(unsupported_on(&raw(25), true, false), "ENOTTY from F_FULLFSYNC");
        assert!(!unsupported_on(&raw(25), false, false), "ERROR_SEEK on Windows is real");
        assert!(unsupported_on(&raw(45), true, true), "ENOTSUP on Apple");
        // The error kind comes from the host: on macOS std already calls 45 Unsupported.
        #[cfg(target_os = "linux")]
        assert!(!unsupported_on(&raw(45), true, false), "45 is EL2NSYNC on Linux");
        assert!(!unsupported_on(&io::Error::from(io::ErrorKind::PermissionDenied), true, true));
        #[cfg(target_os = "linux")]
        assert!(unsupported_on(&raw(95), true, false), "EOPNOTSUPP, the error in issue #5");
    }

    #[cfg(unix)]
    #[test]
    fn new_temporary_files_are_private_until_prepared() {
        use std::os::unix::fs::PermissionsExt;
        let d = Scratch::new();
        let temp = Temporary::create(&d.target(), true).unwrap();
        assert_eq!(fs::metadata(&temp.path).unwrap().permissions().mode() & 0o777, 0o600);
    }

    /// A new document gets the default mode, as `fs::write` would give it — not 0600; a replaced
    /// document keeps its own mode.
    #[cfg(unix)]
    #[test]
    fn new_documents_get_the_default_mode_and_replaced_ones_keep_theirs() {
        use std::os::unix::fs::PermissionsExt;
        let d = Scratch::new();
        let reference = d.0.join("reference.docx");
        fs::write(&reference, b"x").unwrap();
        let default_mode = fs::metadata(&reference).unwrap().permissions().mode() & 0o777;
        let path = d.target();
        write(&path, b"New document.").unwrap();
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, default_mode);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        write(&path, b"Saved again.").unwrap();
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o640);
        assert_eq!(fs::read(&path).unwrap(), b"Saved again.");
    }
}
