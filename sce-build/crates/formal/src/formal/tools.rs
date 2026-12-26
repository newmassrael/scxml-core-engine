// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! Where the tools the judge of seams runs are kept, and what a run of one is
//! given of the machine it runs on (docs/adr/0238, D3).
//!
//! A person's judge runs the tools of the account: [`super::toolchain`]'s
//! installer puts each under `~/.local`, and a run of one is given the judge's own
//! environment, since cargo finds the packages of a registry by it. A build's
//! judge is an action, and what an action reads and does not declare is a fault of
//! its key: the verdict would be answered again from a cache after the undeclared
//! thing moved. So a judge told where its tools are ([`Tools::declared`]) looks
//! nowhere else for one, and gives each run of one closed surroundings
//! ([`Surroundings`]): none of the caller's variables, and a home, a cargo home
//! and a directory for what is written aside that are the run's own and hold only
//! what the judge put there.
//!
//! What stays the machine's is what the platform of an action is: the kernel, the C
//! library, the shell that bounds a run and starts a tool, and the C compiler,
//! which CBMC preprocesses with and rustc links with. They are found where a
//! platform keeps its programs ([`PLATFORM_PATH`]), never on the caller's search
//! path, and the platform is the image an action runs in (docs/adr/0237, D3).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::toolchain::{self, CbmcPin, KaniPin, VerusPin};
use super::FormalError;

/// Where an execution platform keeps its own programs: the search path Bazel gives
/// an action whose environment is fixed (`--incompatible_strict_action_env`), and
/// the one a closed run is given after the directory of the tool it runs.
pub const PLATFORM_PATH: &str = "/usr/local/bin:/usr/bin:/bin";

/// The names cargo reads its configuration under in every directory above the one
/// it runs in.
const CARGO_CONFIGURATIONS: [&str; 2] = [".cargo/config.toml", ".cargo/config"];

/// The directory the tools of a judgement are kept under: a tool at
/// `<tool>/<version>`, where the installer puts it, and a Rust release one runs
/// on at `rust/<release>`, where `scripts/install_rust.sh` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tools {
    root: PathBuf,
    declared: bool,
}

impl Tools {
    /// The account's, `~/.local`: where `formal install` puts a tool, and the
    /// places `bx.toml` declares for a build machine.
    pub fn of_the_account() -> Result<Self, FormalError> {
        Ok(Self {
            root: toolchain::home()?.join(".local"),
            declared: false,
        })
    }

    /// The ones the directory `root` holds, laid out as the account's are, which
    /// the run declares as its inputs: a tool is looked for there and nowhere
    /// else.
    pub fn declared(root: &Path) -> Result<Self, FormalError> {
        let refused = |why: String| FormalError::ToolUnavailable {
            tool: "the directory of the tools".to_string(),
            detail: format!("{}: {why}", root.display()),
        };
        // Whole, since a run of a tool has a directory of its own; and the path as
        // it was given, since what a sandbox holds are links out of it.
        let whole = std::path::absolute(root).map_err(|e| refused(e.to_string()))?;
        if !whole.is_dir() {
            return Err(refused("no such directory".to_string()));
        }
        Ok(Self {
            root: whole,
            declared: true,
        })
    }

    /// Whether they are the inputs a run declares, and not the account's.
    pub fn are_declared(&self) -> bool {
        self.declared
    }

    /// Where the pinned Kani is: `kani/<version>`.
    pub fn kani(&self, pin: &KaniPin) -> PathBuf {
        self.root.join("kani").join(&pin.version)
    }

    /// Where the pinned Verus is: `verus/<version>`.
    pub fn verus(&self, pin: &VerusPin) -> PathBuf {
        self.root.join("verus").join(&pin.version)
    }

    /// Where the pinned CBMC is: `cbmc/<version>`.
    pub fn cbmc(&self, pin: &CbmcPin) -> PathBuf {
        self.root.join("cbmc").join(&pin.version)
    }

    /// Where the Rust releases are, each a directory named as the release is.
    fn releases(&self) -> PathBuf {
        self.root.join("rust")
    }

    /// Where the Rust release `release` is: `rust/<release>`.
    pub fn rust(&self, release: &str) -> PathBuf {
        self.releases().join(release)
    }

    /// Whether `path` leads to `release` of these tools: to the directory it is
    /// kept in, or, of tools a run declares, to a place within theirs, since a
    /// sandbox that lays its inputs out as files makes a directory of a link to one.
    pub(super) fn leads_to(&self, path: &Path, release: &Path) -> bool {
        let real = |path: &Path| dunce::canonicalize(path).ok();
        let Some(place) = real(path) else {
            return false;
        };
        real(release).as_ref() == Some(&place)
            || (self.declared && real(&self.root).is_some_and(|root| place.starts_with(root)))
    }

    /// What a refusal of a tool that is not there says puts it there, `install` the
    /// command that puts it among the account's.
    pub(super) fn put_there_by(&self, install: &str) -> String {
        if self.declared {
            format!(
                "the run declares its tools (--tools), and {} is where each is, laid out as {install} lays the account's out under ~/.local",
                self.root.display()
            )
        } else {
            install.to_string()
        }
    }

    /// What a run of one of these tools in `dir`, a directory of the judgement's
    /// own, is given of the machine: closed surroundings where the run declares its
    /// tools, and the judge's own where they are the account's.
    pub fn surroundings(&self, dir: &Path) -> Result<Surroundings, FormalError> {
        let given = Surroundings {
            dir: dir.to_path_buf(),
            closed: self.declared,
        };
        if self.declared {
            given.lay_out(&self.releases())?;
        }
        Ok(given)
    }
}

/// What a run of a tool is given of the machine it runs on, and the directory of
/// the judgement it is a part of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surroundings {
    dir: PathBuf,
    closed: bool,
}

impl Surroundings {
    /// The judge's own, for a run in `dir`.
    pub fn inherited(dir: &Path) -> Self {
        Self {
            dir: dir.to_path_buf(),
            closed: false,
        }
    }

    /// The directory of the judgement.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Whether they hold nothing of the caller's.
    pub fn are_closed(&self) -> bool {
        self.closed
    }

    fn home(&self) -> PathBuf {
        self.dir.join("home")
    }

    fn aside(&self) -> PathBuf {
        self.dir.join("aside")
    }

    /// Cargo's home, of closed surroundings: what a judgement gives cargo beside
    /// the tree is there.
    pub fn cargo_home(&self) -> PathBuf {
        self.dir.join("cargo")
    }

    /// Make the directories of closed surroundings, the home holding the Rust
    /// releases at `releases` where the program an installer wrote for a tool looks
    /// for its own (`~/.local/rust/<release>`).
    fn lay_out(&self, releases: &Path) -> Result<(), FormalError> {
        let refused = |what: &Path, e: std::io::Error| FormalError::ToolUnavailable {
            tool: "a working directory".to_string(),
            detail: format!("cannot make {}: {e}", what.display()),
        };
        let kept = self.home().join(".local");
        for dir in [&kept, &self.aside(), &self.cargo_home()] {
            std::fs::create_dir_all(dir).map_err(|e| refused(dir, e))?;
        }
        let link = kept.join("rust");
        linked(releases, &link).map_err(|e| refused(&link, e))?;
        // Cargo reads its configuration in every directory above the one it runs
        // in, and no option of it stops at the tree's root.
        let above = self
            .dir
            .ancestors()
            .flat_map(|dir| CARGO_CONFIGURATIONS.map(|name| dir.join(name)))
            .find(|configuration| configuration.exists());
        match above {
            None => Ok(()),
            Some(configuration) => Err(FormalError::ToolUnavailable {
                tool: "a working directory".to_string(),
                detail: format!(
                    "cargo, run in {}, would read {}, which the run does not declare: name \
                     another directory for what is written aside (TMPDIR)",
                    self.dir.display(),
                    configuration.display()
                ),
            }),
        }
    }

    /// Give `command` these surroundings: nothing where they are the judge's own,
    /// which a process inherits. A variable set after it is the run's.
    pub fn give(&self, command: &mut Command) {
        if !self.closed {
            return;
        }
        command
            .env_clear()
            .env("PATH", PLATFORM_PATH)
            .env("HOME", self.home())
            .env("CARGO_HOME", self.cargo_home())
            .env("TMPDIR", self.aside())
            .env("LC_ALL", "C");
    }

    /// The search path of a run whose programs of `bin` come first: before the
    /// platform's in closed surroundings, and before the caller's otherwise.
    pub fn path_led_by(&self, bin: &Path) -> Result<OsString, std::env::JoinPathsError> {
        let rest = if self.closed {
            OsString::from(PLATFORM_PATH)
        } else {
            std::env::var_os("PATH").unwrap_or_default()
        };
        std::env::join_paths(std::iter::once(bin.to_path_buf()).chain(std::env::split_paths(&rest)))
    }
}

/// Make `link` lead to `target`.
#[cfg(unix)]
fn linked(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

/// The tools a run declares are Linux's, as every pin of one is.
#[cfg(not(unix))]
fn linked(_target: &Path, _link: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "the pinned tools run on Linux",
    ))
}

#[cfg(test)]
mod tests {
    use super::super::WorkDir;
    use super::*;

    /// The variables the program `/usr/bin/env` says it was given, by their names.
    #[cfg(target_os = "linux")]
    fn given(surroundings: &Surroundings) -> std::collections::BTreeMap<String, String> {
        let mut command = Command::new("/usr/bin/env");
        command.env("SCE_OF_THE_CALLER", "read");
        surroundings.give(&mut command);
        let ran = command.output().expect("env runs");
        assert!(ran.status.success(), "{ran:?}");
        String::from_utf8(ran.stdout)
            .expect("text")
            .lines()
            .filter_map(|line| line.split_once('='))
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect()
    }

    /// docs/adr/0238, D3: a run of a declared tool is given no variable of the
    /// caller's, and a home that is its own and holds nothing but the declared Rust
    /// releases. Turns red if a variable of the judge's reaches the run
    /// (`env_clear`), if a directory is the caller's, or if the home does not lead
    /// to the declared releases.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_run_of_a_declared_tool_is_given_nothing_of_the_callers() {
        let tools = WorkDir::new("test-tools").expect("a directory");
        std::fs::create_dir_all(tools.path().join("rust/1.0.0")).expect("made");
        let own = WorkDir::new("test-surroundings").expect("a directory");
        let closed = Tools::declared(tools.path())
            .expect("the tools")
            .surroundings(own.path())
            .expect("laid out");
        assert!(closed.are_closed());
        let given_closed = given(&closed);
        assert_eq!(
            given_closed.keys().collect::<Vec<_>>(),
            ["CARGO_HOME", "HOME", "LC_ALL", "PATH", "TMPDIR"]
        );
        assert_eq!(given_closed["PATH"], PLATFORM_PATH);
        for directory in ["CARGO_HOME", "HOME", "TMPDIR"] {
            let at = Path::new(&given_closed[directory]);
            assert!(at.starts_with(own.path()) && at.is_dir(), "{directory}");
        }
        assert!(Path::new(&given_closed["HOME"])
            .join(".local/rust/1.0.0")
            .is_dir());
        assert_eq!(
            closed.path_led_by(Path::new("/tools/bin")).expect("a path"),
            OsString::from(format!("/tools/bin:{PLATFORM_PATH}"))
        );

        let inherited = given(&Surroundings::inherited(own.path()));
        assert_eq!(inherited["SCE_OF_THE_CALLER"], "read", "the control");
    }

    /// Turns red if a tool a run declares is looked for in the account, or the
    /// place of one is named otherwise than the installer lays it out.
    #[test]
    fn a_declared_tool_is_where_the_directory_holds_it() {
        let pins = toolchain::pinned();
        let dir = WorkDir::new("test-tools").expect("a directory");
        let tools = Tools::declared(dir.path()).expect("the tools");
        assert_eq!(
            tools.kani(&pins.kani),
            dir.path().join("kani").join(&pins.kani.version)
        );
        assert_eq!(
            tools.verus(&pins.verus),
            dir.path().join("verus").join(&pins.verus.version)
        );
        assert_eq!(
            tools.cbmc(&pins.cbmc),
            dir.path().join("cbmc").join(&pins.cbmc.version)
        );
        assert_eq!(
            tools.rust(&pins.kani.toolchain),
            dir.path().join("rust").join(&pins.kani.toolchain)
        );
        match Tools::declared(&dir.path().join("none")).expect_err("no such directory") {
            FormalError::ToolUnavailable { detail, .. } => {
                assert!(detail.contains("no such directory"), "{detail}")
            }
            other => panic!("refused as unavailable, not {other:?}"),
        }
    }

    /// Turns red if a configuration of cargo's above a judgement's directory, which
    /// cargo reads and no input names, is let through.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_configuration_of_cargo_above_the_run_is_refused() {
        let tools = WorkDir::new("test-tools").expect("a directory");
        let above = WorkDir::new("test-above").expect("a directory");
        let own = above.path().join("own");
        std::fs::create_dir_all(&own).expect("made");
        let tools = Tools::declared(tools.path()).expect("the tools");
        tools.surroundings(&own).expect("the control: none above");
        std::fs::remove_dir_all(own.join("home")).expect("removed");
        std::fs::create_dir_all(above.path().join(".cargo")).expect("made");
        std::fs::write(above.path().join(".cargo/config.toml"), "").expect("written");
        match tools.surroundings(&own).expect_err("one above") {
            FormalError::ToolUnavailable { detail, .. } => {
                assert!(detail.contains(".cargo/config.toml"), "{detail}")
            }
            other => panic!("refused as unavailable, not {other:?}"),
        }
    }

    /// Turns red if a link out of the declared directory, or to another release than
    /// the pinned one of the account, is taken for the release it stands for.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_link_leads_to_a_release_the_run_declares() {
        let dir = WorkDir::new("test-tools").expect("a directory");
        let outside = WorkDir::new("test-outside").expect("a directory");
        let tools = Tools::declared(dir.path()).expect("the tools");
        let release = tools.rust("1.0.0");
        std::fs::create_dir_all(&release).expect("made");
        let link = dir.path().join("toolchain");
        linked(&release, &link).expect("linked");
        assert!(tools.leads_to(&link, &release));
        std::fs::remove_file(&link).expect("removed");
        std::fs::create_dir_all(&link).expect("a sandbox makes a directory of it");
        assert!(tools.leads_to(&link, &release));
        std::fs::remove_dir(&link).expect("removed");
        linked(outside.path(), &link).expect("linked");
        assert!(!tools.leads_to(&link, &release));
        std::fs::remove_file(&link).expect("removed");
        assert!(!tools.leads_to(&link, &release), "nothing is there");
    }
}
