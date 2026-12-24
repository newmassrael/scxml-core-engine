// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The files a server process keeps a secret in: a relay's authority key, which issues every token
//! it takes, the private key of a certificate, a key-encryption key. Each is read only when its
//! owner alone may read it (as `ssh` reads a private key), and is made that way: a key another user
//! of the machine could read is a key that has leaked, and a server that started anyway would hide
//! it.
//!
//! A key the service manager hands the process as a credential is the exception: systemd copies it
//! into a directory only the service can enter (`$CREDENTIALS_DIRECTORY`) and may grant the
//! service's user its read by an access-control entry, which shows in the file's mode as a group
//! that may read. The directory is what keeps it, and its mode is not judged; the file it was
//! copied from is the operator's to keep at 0600.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

/// The variable in which the service manager names the directory of a service's credentials.
pub const CREDENTIALS_VARIABLE: &str = "CREDENTIALS_DIRECTORY";

/// Why a secret was not read or made. The text names the file and what is wrong, never what it
/// holds.
#[derive(Debug)]
pub struct SecretError {
    pub kind: SecretErrorKind,
    pub message: String,
}

/// What kind of wrong a [`SecretError`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretErrorKind {
    /// It is not there, or cannot be read.
    Unreadable,
    /// Someone other than its owner may read or change it.
    Exposed,
    /// A file is there already where one was to be made.
    Exists,
    /// It could not be made or written.
    Unwritable,
}

impl std::fmt::Display for SecretError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for SecretError {}

fn error(kind: SecretErrorKind, message: String) -> SecretError {
    SecretError { kind, message }
}

/// The bytes of the secret `what` kept at `path`, when only its owner may read it, or when it is
/// in `credentials`, the directory of the service's credentials (see the module's text).
pub fn read(path: &Path, what: &str, credentials: Option<&Path>) -> Result<Vec<u8>, SecretError> {
    let unreadable = |why: io::Error| {
        error(
            SecretErrorKind::Unreadable,
            format!("{what} at {} cannot be read: {why}", path.display()),
        )
    };
    let metadata = fs::metadata(path).map_err(unreadable)?;
    if !metadata.is_file() {
        return Err(error(
            SecretErrorKind::Unreadable,
            format!("{what} at {} is not a file", path.display()),
        ));
    }
    let credential = credentials.is_some_and(|directory| path.starts_with(directory));
    if let Some(mode) = exposed_mode(&metadata).filter(|_| !credential) {
        return Err(error(
            SecretErrorKind::Exposed,
            format!(
                "{what} at {} may be read or changed by others (mode {mode:04o}): make it its \
                 owner's alone (chmod 600) and replace it if anyone else could have read it",
                path.display()
            ),
        ));
    }
    fs::read(path).map_err(unreadable)
}

/// Make the file `path` holding `contents`, readable and writable by its owner alone, when there is
/// no file there: a key is never written over. It is on the disk when this returns.
pub fn create(path: &Path, what: &str, contents: &[u8]) -> Result<(), SecretError> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    owner_only(&mut options);
    let mut file = options.open(path).map_err(|why| {
        let kind = if why.kind() == io::ErrorKind::AlreadyExists {
            SecretErrorKind::Exists
        } else {
            SecretErrorKind::Unwritable
        };
        error(
            kind,
            format!("{what} cannot be made at {}: {why}", path.display()),
        )
    })?;
    let written = file.write_all(contents).and_then(|()| file.sync_all());
    written.map_err(|why| {
        // What was written is a key nobody may use: it is taken away, and made again.
        let _ = fs::remove_file(path);
        error(
            SecretErrorKind::Unwritable,
            format!("{what} cannot be written at {}: {why}", path.display()),
        )
    })?;
    sync_parent(path);
    Ok(())
}

/// The mode of a file someone other than its owner may read or change, or `None` when only its
/// owner may.
#[cfg(unix)]
fn exposed_mode(metadata: &fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    let mode = metadata.permissions().mode() & 0o7777;
    ((mode & 0o077) != 0).then_some(mode)
}

/// A system with no Unix modes says nothing of who may read a file.
#[cfg(not(unix))]
fn exposed_mode(_metadata: &fs::Metadata) -> Option<u32> {
    None
}

#[cfg(unix)]
fn owner_only(options: &mut OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt;
    options.mode(0o600);
}

#[cfg(not(unix))]
fn owner_only(_options: &mut OpenOptions) {}

/// Write the new file's name into its directory durably, when the directory can be opened as a
/// file (on Unix); a key whose name a crash lost is made again.
fn sync_parent(path: &Path) {
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    if let Ok(directory) = File::open(parent) {
        let _ = directory.sync_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sce-secret-file-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos())
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_secret_is_made_for_its_owner_alone_and_never_over_another() {
        let dir = scratch("made");
        let path = dir.join("key");
        create(&path, "the key", b"one").unwrap();
        assert_eq!(read(&path, "the key", None).unwrap(), b"one");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let again = create(&path, "the key", b"two").unwrap_err();
        assert_eq!(again.kind, SecretErrorKind::Exists);
        assert_eq!(fs::read(&path).unwrap(), b"one", "not written over");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_secret_that_is_not_there_says_which_file() {
        let dir = scratch("absent");
        let path = dir.join("nothing");
        let refused = read(&path, "the authority's key", None).unwrap_err();
        assert_eq!(refused.kind, SecretErrorKind::Unreadable);
        assert!(
            refused.message.contains("the authority's key")
                && refused.message.contains(&path.display().to_string()),
            "{refused}"
        );
        let refused = read(&dir, "the authority's key", None).unwrap_err();
        assert!(refused.message.contains("is not a file"), "{refused}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_secret_others_may_read_or_change_is_refused_and_not_said() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("exposed");
        let path = dir.join("key");
        create(&path, "the key", b"do-not-print-this").unwrap();
        for mode in [0o640, 0o604, 0o620, 0o644] {
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
            let refused = read(&path, "the key", None).unwrap_err();
            assert_eq!(refused.kind, SecretErrorKind::Exposed, "{mode:o}");
            assert!(
                refused.message.contains(&format!("{mode:04o}")),
                "{refused}"
            );
            assert!(!refused.message.contains("do-not-print-this"));
        }
        fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();
        assert_eq!(read(&path, "the key", None).unwrap(), b"do-not-print-this");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A credential the service manager granted the service's user by an access-control entry shows
    /// a group that may read: it is read, and the same mode outside that directory is not.
    #[cfg(unix)]
    #[test]
    fn a_credential_of_the_service_manager_is_read_whatever_its_mode_shows() {
        use std::os::unix::fs::PermissionsExt;
        let credentials = scratch("credentials");
        let path = credentials.join("authority.key");
        create(&path, "the key", b"granted").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o440)).unwrap();
        assert_eq!(
            read(&path, "the key", Some(credentials.as_path())).unwrap(),
            b"granted"
        );
        let elsewhere = scratch("elsewhere");
        let refused = read(&path, "the key", Some(elsewhere.as_path())).unwrap_err();
        assert_eq!(refused.kind, SecretErrorKind::Exposed);
        assert_eq!(
            read(&path, "the key", None).unwrap_err().kind,
            SecretErrorKind::Exposed
        );
        fs::remove_dir_all(&credentials).unwrap();
        fs::remove_dir_all(&elsewhere).unwrap();
    }
}
