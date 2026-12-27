// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a judge leaves behind when a signal ends it: no directory of a run
//! and no process of a tool.
//!
//! A run's directory is removed when its value is dropped, which a signal
//! never lets happen: the process ends where it stands, a run of TLC leaves
//! its states behind (gigabytes of them), and the tool it started runs on.
//! So every directory a judge makes ([`create_dir`]) and every tool it starts
//! ([`spawn`], each in a process group of its own) is held here, and the first
//! SIGTERM, SIGINT or SIGHUP is taken on a thread of its own, where it is safe
//! to do more than a handler may: it ends every tool's group (SIGTERM, then
//! SIGKILL to what is left after `GRACE`), removes every directory, and
//! ends the process as the signal would have, so its parent reads the signal
//! (a shell's `128 + n`). Once it begins, no directory is made and no tool
//! started, and a thread that reaches this registry waits for the end.
//!
//! What no signal reaches, a SIGKILL of the judge itself, is answered twice:
//! on Linux a tool is given SIGKILL as its parent dies, and the directories
//! of a judge whose process is gone are removed by the next judge
//! ([`sweep`]): each live directory is locked by the process that made it,
//! so a directory another host's process made, whose number this host does
//! not know, is never taken for one left behind.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How long a tool's group is given to end after SIGTERM before what is left
/// of it is sent SIGKILL.
#[cfg(unix)]
const GRACE: Duration = Duration::from_secs(3);

/// What a signal must end or remove before the process ends.
struct Held {
    /// A signal was taken and the process is ending.
    ending: bool,
    /// The key the next directory or group is held under.
    next: u64,
    dirs: BTreeMap<u64, PathBuf>,
    /// The process that leads each tool's group, whose number is the group's.
    groups: BTreeMap<u64, u32>,
}

impl Held {
    fn key(&mut self) -> u64 {
        self.next += 1;
        self.next
    }
}

static HELD: Mutex<Held> = Mutex::new(Held {
    ending: false,
    next: 0,
    dirs: BTreeMap::new(),
    groups: BTreeMap::new(),
});

/// Told each time a group is let go, which the end waits on.
static LET_GO: Condvar = Condvar::new();

fn held() -> MutexGuard<'static, Held> {
    HELD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What is held, where the process is not ending; a thread that asks while
/// it is waits for the end there.
fn going() -> MutexGuard<'static, Held> {
    let holding = held();
    if holding.ending {
        drop(holding);
        the_end();
    }
    holding
}

/// Wait for the end a signal began, which ends the process.
fn the_end() -> ! {
    loop {
        std::thread::park();
    }
}

/// A directory a signal removes with the process, removed when dropped.
pub(crate) struct Dir {
    key: u64,
    path: PathBuf,
    /// The lock held on the directory while it is in use ([`sweep`]).
    #[cfg(unix)]
    _lock: std::fs::File,
}

impl Dir {
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

/// Create the directory `path`, which must not exist (`std::fs::create_dir`,
/// whose error it returns where it does), locked by this process and held so
/// a signal removes it.
pub(crate) fn create_dir(path: &Path) -> io::Result<Dir> {
    watch()?;
    let mut holding = going();
    std::fs::create_dir(path)?;
    #[cfg(unix)]
    let lock = match locked(path) {
        Ok(lock) => lock,
        Err(e) => {
            let _ = std::fs::remove_dir(path);
            return Err(e);
        }
    };
    let key = holding.key();
    holding.dirs.insert(key, path.to_path_buf());
    Ok(Dir {
        key,
        path: path.to_path_buf(),
        #[cfg(unix)]
        _lock: lock,
    })
}

impl Drop for Dir {
    /// Removed while held, so a signal that comes as it is removed finds it
    /// still held and removes what is left.
    fn drop(&mut self) {
        let mut holding = going();
        let _ = std::fs::remove_dir_all(&self.path);
        holding.dirs.remove(&self.key);
    }
}

/// Tools started together, on several threads, that one failure ends
/// together: where one of the searches a judgement makes at once cannot be
/// made, the others are of no use, and each is ended rather than left to run
/// to an answer no one reads (docs/adr/0115, D15, "Searches made at once").
/// A thread holds the tools it starts here while it works [`Halt::within`]
/// it; once [`Halt::halt`] is called, every tool held is ended with its
/// group and none is started after.
#[derive(Debug, Default)]
pub(crate) struct Halt {
    held: Mutex<Halting>,
}

/// What a [`Halt`] holds.
#[derive(Debug, Default)]
struct Halting {
    /// The tools were ended, and no tool is started.
    halted: bool,
    /// The process that leads each tool's group, by the key it is held under
    /// in the registry of the tools a signal ends.
    groups: BTreeMap<u64, u32>,
}

thread_local! {
    /// The halt the tools this thread starts are held by, where any is.
    static HALT: RefCell<Option<Arc<Halt>>> = const { RefCell::new(None) };
}

impl Halt {
    fn halting(&self) -> MutexGuard<'_, Halting> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Do `work` on this thread with every tool it starts held by `halt`,
    /// and the thread's halt as it was after.
    pub(crate) fn within<T>(halt: &Arc<Halt>, work: impl FnOnce() -> T) -> T {
        /// Gives the thread back the halt it had, however `work` ends.
        struct Restored(Option<Arc<Halt>>);
        impl Drop for Restored {
            fn drop(&mut self) {
                let before = self.0.take();
                HALT.with(|halt| *halt.borrow_mut() = before);
            }
        }
        let _restored = Restored(HALT.with(|held| held.replace(Some(Arc::clone(halt)))));
        work()
    }

    /// End every tool held, each with its group, and start none after.
    pub(crate) fn halt(&self) {
        let mut halting = self.halting();
        halting.halted = true;
        for &leader in halting.groups.values() {
            end_group(leader);
        }
    }

    /// Whether the tools were ended.
    pub(crate) fn halted(&self) -> bool {
        self.halting().halted
    }
}

/// A tool's process, which leads a process group of its own; a signal ends
/// the group with the process, and so does the halt it is held by, where
/// the thread that started it had one ([`Halt`]).
pub(crate) struct Spawned {
    key: u64,
    child: Child,
    halt: Option<Arc<Halt>>,
}

impl Spawned {
    pub(crate) fn child(&mut self) -> &mut Child {
        &mut self.child
    }
}

/// Start `command` in a process group of its own, held so a signal ends the
/// group, and so does the halt of the thread that starts it, where it has
/// one ([`Halt`]); where that halt was called, nothing is started.
pub(crate) fn spawn(command: &mut Command) -> io::Result<Spawned> {
    watch()?;
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(target_os = "linux")]
    dies_with_this_process(command);
    let halt = HALT.with(|held| held.borrow().clone());
    // The halt is held while the tool starts, so a halt called as it starts
    // finds it held and ends it.
    let mut halting = halt.as_deref().map(Halt::halting);
    if halting.as_ref().is_some_and(|halting| halting.halted) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "not started: a search made at the same time could not be made, and every one \
             made with it was ended",
        ));
    }
    let mut holding = going();
    let child = command.spawn()?;
    let key = holding.key();
    holding.groups.insert(key, child.id());
    drop(holding);
    if let Some(halting) = halting.as_mut() {
        halting.groups.insert(key, child.id());
    }
    drop(halting);
    Ok(Spawned { key, child, halt })
}

impl Drop for Spawned {
    /// A tool still running when its run is left (its output could not be
    /// read) is ended with its group, so no run leaves a tool behind.
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            end_tool(&mut self.child);
            let _ = self.child.wait();
        }
        if let Some(halt) = &self.halt {
            halt.halting().groups.remove(&self.key);
        }
        let mut holding = held();
        holding.groups.remove(&self.key);
        LET_GO.notify_all();
        if holding.ending {
            drop(holding);
            the_end();
        }
    }
}

/// Run `command` as `Command::output` does, its standard input empty and both
/// its outputs read whole, its process held ([`spawn`]); `line` is given each
/// line of either output as it is printed.
pub(crate) fn output(command: &mut Command, line: &(dyn Fn(&str) + Sync)) -> io::Result<Output> {
    output_within(command, line, None).map(|(output, _)| output)
}

/// Run `command` as [`output`] does, and where it runs past `guard`, end its
/// group with SIGKILL; with whether the guard ended it: it ran past the guard
/// and SIGKILL is what ended it, so a run that ended of itself as the guard
/// came is not taken for one the guard ended.
pub(crate) fn output_within(
    command: &mut Command,
    line: &(dyn Fn(&str) + Sync),
    guard: Option<Duration>,
) -> io::Result<(Output, bool)> {
    output_watched(command, line, guard).map(|ended| (ended.output, ended.guarded))
}

/// How a run [`output_watched`] watched ended: what it printed and its
/// status, whether its guard ended it, and the most resident memory its
/// process was read to hold.
pub(crate) struct Ended {
    pub(crate) output: Output,
    pub(crate) guarded: bool,
    /// The high-water mark of the resident memory of the process `command`
    /// started (the process that leads its group, whose program an `exec`
    /// may replace), in kilobytes, as last read while it ran
    /// ([`HIGH_WATER_READ_EVERY`]): none where it ended before a reading, or
    /// where the system gives none ([`high_water_kb`]). Of that process
    /// alone, not of the processes it starts, and read, not decided: a
    /// reading says how a run went, and no verdict reads it.
    pub(crate) peak_kb: Option<u64>,
}

/// How often the high-water mark of a watched run's resident memory is read
/// ([`output_watched`]).
const HIGH_WATER_READ_EVERY: Duration = Duration::from_secs(1);

/// Run `command` as [`output_within`] does, and read, while it runs, the
/// most resident memory its process has held.
pub(crate) fn output_watched(
    command: &mut Command,
    line: &(dyn Fn(&str) + Sync),
    guard: Option<Duration>,
) -> io::Result<Ended> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut spawned = spawn(command)?;
    let leader = spawned.child().id();
    let printed = spawned.child().stdout.take();
    let reported = spawned.child().stderr.take();
    let (read, watched) = std::sync::mpsc::channel::<()>();
    let (stdout, stderr, (fired, peak_kb)) = std::thread::scope(|scope| {
        let watching =
            crate::stack::spawn_scoped(scope, move || watch_run(leader, &watched, guard));
        let errors = crate::stack::spawn_scoped(scope, move || read_lines(reported, line));
        let stdout = read_lines(printed, line);
        let stderr = errors
            .join()
            .unwrap_or_else(|panicked| std::panic::resume_unwind(panicked));
        drop(read);
        let watched = watching
            .join()
            .unwrap_or_else(|panicked| std::panic::resume_unwind(panicked));
        (stdout, stderr, watched)
    });
    let (stdout, stderr) = (stdout?, stderr?);
    let status = spawned.child().wait()?;
    Ok(Ended {
        output: Output {
            status,
            stdout,
            stderr,
        },
        guarded: fired && killed(&status),
        peak_kb,
    })
}

/// Watch the run whose group `leader` leads until `done` says both its
/// outputs have ended: every [`HIGH_WATER_READ_EVERY`], read the most
/// resident memory its process has held, and where it runs past `guard`,
/// end its group. Whether the guard ended it, and the last reading. The
/// process is not reaped while it is watched, so its number names no other.
fn watch_run(
    leader: u32,
    done: &std::sync::mpsc::Receiver<()>,
    guard: Option<Duration>,
) -> (bool, Option<u64>) {
    let until = guard.map(|guard| std::time::Instant::now() + guard);
    let mut peak = None;
    loop {
        let wait = until.map_or(HIGH_WATER_READ_EVERY, |until| {
            until
                .saturating_duration_since(std::time::Instant::now())
                .min(HIGH_WATER_READ_EVERY)
        });
        match done.recv_timeout(wait) {
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                // A process that has ended and is not yet reaped holds no
                // memory to read, and the last reading stands.
                if let Some(kb) = high_water_kb(leader) {
                    peak = Some(kb);
                }
                if until.is_some_and(|until| std::time::Instant::now() >= until) {
                    end_group(leader);
                    return (true, peak);
                }
            }
            Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return (false, peak),
        }
    }
}

/// The high-water mark of the resident memory of the process `pid`, in
/// kilobytes: the `VmHWM` line of its `/proc/<pid>/status`, which an `exec`
/// starts again for the program it runs. None where the process holds no
/// memory (it has ended) or the line is not there.
#[cfg(target_os = "linux")]
fn high_water_kb(pid: u32) -> Option<u64> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// No system but Linux is read for the memory a process held.
#[cfg(not(target_os = "linux"))]
fn high_water_kb(_pid: u32) -> Option<u64> {
    None
}

/// End the group `leader` leads at once, where a guard on its run has passed
/// or the halt it is held by was called ([`Halt::halt`]).
fn end_group(leader: u32) {
    #[cfg(unix)]
    signal_group(leader, rustix::process::Signal::KILL);
    #[cfg(not(unix))]
    let _ = leader;
}

/// Whether SIGKILL ended the process `status` is of.
#[cfg(unix)]
fn killed(status: &std::process::ExitStatus) -> bool {
    use std::os::unix::process::ExitStatusExt;
    status.signal() == Some(signal_hook::consts::SIGKILL)
}

/// No guard ends a process where no group is signalled.
#[cfg(not(unix))]
fn killed(_status: &std::process::ExitStatus) -> bool {
    false
}

/// Everything `from` gives until it ends, each line given to `line` as it is
/// read.
fn read_lines(from: Option<impl Read>, line: &(dyn Fn(&str) + Sync)) -> io::Result<Vec<u8>> {
    let mut whole = Vec::new();
    let Some(from) = from else {
        return Ok(whole);
    };
    let mut reader = BufReader::new(from);
    let mut read = Vec::new();
    loop {
        read.clear();
        if reader.read_until(b'\n', &mut read)? == 0 {
            return Ok(whole);
        }
        line(String::from_utf8_lossy(&read).trim_end_matches(['\r', '\n']));
        whole.extend_from_slice(&read);
    }
}

/// End the group `child` leads at once, where its run is left early.
fn end_tool(child: &mut Child) {
    #[cfg(unix)]
    signal_group(child.id(), rustix::process::Signal::KILL);
    #[cfg(not(unix))]
    let _ = child.kill();
}

/// Take the first SIGTERM, SIGINT or SIGHUP on a thread of its own, once in
/// the process, from the first directory or tool held.
#[cfg(unix)]
fn watch() -> io::Result<()> {
    use std::sync::OnceLock;
    static WATCHING: OnceLock<Result<(), String>> = OnceLock::new();
    WATCHING
        .get_or_init(|| {
            use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
            let mut signals = signal_hook::iterator::Signals::new([SIGTERM, SIGINT, SIGHUP])
                .map_err(|e| format!("cannot take the signals that end a judge: {e}"))?;
            match std::thread::Builder::new()
                .name("sce-formal-signals".to_string())
                .stack_size(crate::stack::BYTES)
                .spawn(move || {
                    if let Some(signal) = signals.forever().next() {
                        end_on(signal);
                    }
                }) {
                Ok(_watching) => Ok(()),
                Err(e) => Err(format!(
                    "cannot start the thread that takes the signals that end a judge: {e}"
                )),
            }
        })
        .clone()
        .map_err(io::Error::other)
}

/// No signal is taken where a process has no groups to end.
#[cfg(not(unix))]
fn watch() -> io::Result<()> {
    Ok(())
}

/// End every tool's group, remove every directory, and end the process as
/// `signal` would have. What is held stays held to the end, so no thread
/// makes or removes anything while it is removed.
#[cfg(unix)]
fn end_on(signal: i32) -> ! {
    use rustix::process::Signal;
    let mut holding = held();
    holding.ending = true;
    for &leader in holding.groups.values() {
        signal_group(leader, Signal::TERM);
    }
    holding = let_go(holding);
    for &leader in holding.groups.values() {
        signal_group(leader, Signal::KILL);
    }
    holding = let_go(holding);
    for dir in holding.dirs.values() {
        let _ = std::fs::remove_dir_all(dir);
    }
    let _ = signal_hook::low_level::emulate_default_handler(signal);
    // Only a signal whose default leaves the process running comes back
    // here, and none of the signals taken is one; this is the status a shell
    // gives a process the signal ended.
    std::process::exit(128 + signal)
}

/// `holding` once every group is let go by the run that started it, or
/// [`GRACE`] has passed.
#[cfg(unix)]
fn let_go(mut holding: MutexGuard<'static, Held>) -> MutexGuard<'static, Held> {
    let until = std::time::Instant::now() + GRACE;
    while !holding.groups.is_empty() {
        let left = until.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            break;
        }
        holding = LET_GO
            .wait_timeout(holding, left)
            .unwrap_or_else(PoisonError::into_inner)
            .0;
    }
    holding
}

/// Send `signal` to the group `leader` leads.
#[cfg(unix)]
fn signal_group(leader: u32, signal: rustix::process::Signal) {
    if let Some(group) = i32::try_from(leader)
        .ok()
        .and_then(rustix::process::Pid::from_raw)
    {
        let _ = rustix::process::kill_process_group(group, signal);
    }
}

/// Give the process `command` starts SIGKILL as this one ends, however it
/// ends, SIGKILL among the ways.
#[cfg(target_os = "linux")]
fn dies_with_this_process(command: &mut Command) {
    use rustix::process::{getpid, getppid, set_parent_process_death_signal, Signal};
    use std::os::unix::process::CommandExt;
    let parent = getpid();
    // SAFETY: the closure runs in the child between fork and exec, where only
    // what is async-signal-safe may be done. It makes two system calls,
    // prctl(PR_SET_PDEATHSIG) and getppid, and allocates nothing: an
    // `io::Error` made of a kind holds no allocation.
    unsafe {
        command.pre_exec(move || {
            set_parent_process_death_signal(Some(Signal::KILL))?;
            // This process ended before the signal was asked for, which
            // would then never come.
            if getppid() != Some(parent) {
                return Err(io::Error::from(io::ErrorKind::Interrupted));
            }
            Ok(())
        });
    }
}

/// The directory `path`, open and locked by this process for as long as the
/// value is held; an error where another process holds its lock.
#[cfg(unix)]
fn locked(path: &Path) -> io::Result<std::fs::File> {
    let dir = std::fs::File::open(path)?;
    rustix::fs::flock(&dir, rustix::fs::FlockOperation::NonBlockingLockExclusive)?;
    Ok(dir)
}

/// What opens the name of each directory a judge makes
/// (`super::WorkDir::new_in`): the purpose, the process, the moment and a
/// count follow it, each after a `-`.
pub(crate) const DIR_PREFIX: &str = "sce-formal-";

/// The process that made the directory named `name`, where it is named as a
/// judge names one ([`DIR_PREFIX`]).
#[cfg(unix)]
fn maker(name: &str) -> Option<u32> {
    let mut fields = name.strip_prefix(DIR_PREFIX)?.rsplitn(4, '-');
    let digits = |field: &str| !field.is_empty() && field.bytes().all(|b| b.is_ascii_digit());
    let (count, moment, process) = (fields.next()?, fields.next()?, fields.next()?);
    let purpose = fields.next()?;
    if purpose.is_empty() || !digits(count) || !digits(moment) || !digits(process) {
        return None;
    }
    process.parse().ok()
}

/// Remove each directory in `parent` a judge made and left behind: named as
/// a judge names one, made by a process that is gone, and locked by none.
/// A directory a process of another host made, where the number names a
/// process this host does not hold, is locked by that process while it is
/// in use, and is left.
#[cfg(unix)]
pub(crate) fn sweep(parent: &Path) {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    let own = std::process::id();
    for entry in entries.flatten() {
        let Some(process) = entry.file_name().to_str().and_then(maker) else {
            continue;
        };
        if process == own || alive(process) {
            continue;
        }
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let path = entry.path();
        // Held while it is removed, so no other judge removes it at once.
        if let Ok(_lock) = locked(&path) {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
}

/// No directory is removed where no process can be asked after.
#[cfg(not(unix))]
pub(crate) fn sweep(_parent: &Path) {}

/// Whether a process numbered `process` runs on this host: one of another
/// user, which may not be signalled, runs.
#[cfg(unix)]
fn alive(process: u32) -> bool {
    let Some(pid) = i32::try_from(process)
        .ok()
        .and_then(rustix::process::Pid::from_raw)
    else {
        return false;
    };
    !matches!(
        rustix::process::test_kill_process(pid),
        Err(rustix::io::Errno::SRCH)
    )
}

#[cfg(all(test, unix))]
pub(crate) mod tests {
    use super::*;
    use crate::formal::{apalache, houdini, progress, theorems, tlc, WorkDir};

    /// The variable that makes [`as_a_child_judge_runs_the_tool_it_is_given`]
    /// a judge: the path of the tool it runs as TLC.
    const CHILD_TOOL: &str = "SCE_FORMAL_ENDING_TEST_TOOL";

    /// The name the test binary knows that test by.
    const CHILD_TEST: &str = "formal::ending::tests::as_a_child_judge_runs_the_tool_it_is_given";

    /// What the tool prints as TLC prints how far its search has gone, in the
    /// form of the pinned commit's `tlc2.output.MP`.
    const PROGRESS: &str = "Progress(2) at 2026-12-09 10:00:01: 120 states generated (120 s/min), \
                            80 distinct states found (80 ds/min), 40 states left on queue.";

    /// The step the child judge runs its tool in.
    const STEP: &str = "the run under test";

    /// A judge in a process of its own, which a test of the process starts
    /// with `CHILD_TOOL` set; run without it, it does nothing. It shows its
    /// progress as the command line does, runs the tool as TLC in a step,
    /// and prints what the run answered.
    #[test]
    fn as_a_child_judge_runs_the_tool_it_is_given() {
        let Some(tool) = std::env::var_os(CHILD_TOOL) else {
            return;
        };
        progress::show_with(|line| eprintln!("{line}"));
        let sources = WorkDir::new("test-ending-sources").expect("a working directory");
        let _step = progress::step(STEP.to_string());
        let answer = tlc::run(&tlc::Run {
            tools: tlc::Tools {
                java: Path::new(&tool),
                jar: Path::new("tla2tools.jar"),
                library: None,
            },
            sources: sources.path(),
            module: "M",
            config_name: "M.cfg",
            config_text: "INIT Init\n",
            extra: &[],
            resources: tlc::Resources {
                workers: std::num::NonZeroUsize::MIN,
                memory: tlc::Memory::of_total(4096),
            },
            graph: tlc::Graph::Unasked,
        })
        .expect("an answer");
        println!(
            "answered {} with {:?} distinct states",
            answer.status,
            answer.distinct_states()
        );
    }

    /// The variable that makes [`as_a_child_judge_runs_houdini_by_the_tool_it_is_given`]
    /// a judge: the path of the tool it runs as Apalache.
    const CHILD_APALACHE: &str = "SCE_FORMAL_ENDING_TEST_APALACHE";

    /// The name the test binary knows that test by.
    const CHILD_HOUDINI_TEST: &str =
        "formal::ending::tests::as_a_child_judge_runs_houdini_by_the_tool_it_is_given";

    /// A judge in a process of its own, as the one above, which runs Houdini
    /// over one candidate and one action by `CHILD_APALACHE` in a step, and
    /// prints the subset reached.
    #[test]
    fn as_a_child_judge_runs_houdini_by_the_tool_it_is_given() {
        let Some(tool) = std::env::var_os(CHILD_APALACHE) else {
            return;
        };
        progress::show_with(|line| eprintln!("{line}"));
        let sources = WorkDir::new("test-ending-sources").expect("a working directory");
        let _step = progress::step(STEP.to_string());
        let actions = [theorems::Action {
            name: "Move".to_string(),
            params: Vec::new(),
        }];
        let checker = houdini::ApalacheChecker {
            tools: apalache::Tools {
                tool: Path::new(&tool),
                java_home: Path::new("/nonexistent"),
            },
            kept: None,
            memory: tlc::Memory::of_total(4096),
            formal: sources.path(),
            module: "M",
            start: houdini::Start {
                gen: None,
                variables: &[],
                types: None,
            },
            actions: &actions,
            constants: String::new(),
        };
        let found = houdini::fixed_point(
            &["Kept".to_string()],
            &actions,
            &checker,
            std::num::NonZeroUsize::MIN,
        )
        .expect("an answer");
        println!("reached {:?}", found.subset());
    }

    /// Turns red if a run of Apalache shows no line as it starts (its number,
    /// the steps of the thread that asked for it, what it checks) or none as
    /// it ends, or shows either on stdout: each check of a round is made on a
    /// thread of its own, and a judgement cut off in one is told by its line.
    #[test]
    fn a_run_of_apalache_shows_its_start_and_its_end_on_stderr_alone() {
        use std::os::unix::fs::PermissionsExt;
        let tools = tool_dir();
        let tool = tools.path().join("apalache-mc");
        std::fs::write(&tool, "#!/bin/sh\nexit 0\n").expect("the tool is written");
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755))
            .expect("the tool is made executable");
        let ran = child_test(CHILD_HOUDINI_TEST, CHILD_APALACHE, &tool)
            .wait_with_output()
            .expect("the judge ends");
        let stdout = String::from_utf8_lossy(&ran.stdout);
        let stderr = String::from_utf8_lossy(&ran.stderr);
        assert!(ran.status.success(), "{stdout}{stderr}");
        assert!(
            stdout.contains("reached Some([\"Kept\"])"),
            "{stdout}{stderr}"
        );
        for (run, obligation, length) in [
            (1, "the base", 0),
            (2, "a step of Move", 1),
            (3, "a step of Next", 1),
        ] {
            assert!(
                stderr.contains(&format!(
                    "formal: Apalache run {run} ({STEP}, {obligation}, Kept alone): module "
                )),
                "{stderr}"
            );
            assert!(
                stderr.contains(&format!(" within {length} step(s)")),
                "{stderr}"
            );
            assert!(
                stderr.contains(&format!(
                    "formal: Apalache run {run}: ended with status 0 after "
                )),
                "{stderr}"
            );
        }
        assert!(!stdout.contains("formal: Apalache run"), "{stdout}");
    }

    /// Write, into `dir`, a tool that prints as TLC starts and as it says how
    /// far its search has gone, the latter a message of TLC's tool mode,
    /// writes its process's number into `started` in the directory it is run
    /// in, and then runs `then`.
    pub(crate) fn fake_tlc(dir: &Path, then: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("java");
        let progress: String =
            tlc::said::message(tlc::code::PROGRESS_STATS, tlc::CLASS_NONE, PROGRESS)
                .lines()
                .map(|line| format!("echo '{line}'\n"))
                .collect();
        std::fs::write(
            &path,
            format!(
                "#!/bin/sh\necho 'Starting... (2026-12-09 10:00:00)'\n{progress}\
                 echo $$ > started\n{then}\n"
            ),
        )
        .expect("the tool is written");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("the tool is made executable");
        path
    }

    /// A directory the tool is written into, beside the test binary: a
    /// temporary directory may be mounted where nothing is run from it.
    pub(crate) fn tool_dir() -> WorkDir {
        let binary = std::env::current_exe().expect("the test binary");
        WorkDir::new_in(
            binary.parent().expect("the test binary's directory"),
            "test-ending-tool",
        )
        .expect("a working directory")
    }

    /// The child judge, started with `tool` as its TLC. What a judge left
    /// behind is removed first, so no directory a process of the child's
    /// number once left is taken for the child's.
    fn child_judge(tool: &Path) -> Child {
        child_test(CHILD_TEST, CHILD_TOOL, tool)
    }

    /// The test named `test` in a process of its own, made a judge by the path
    /// of `tool` in the variable `variable`. What a judge left behind is
    /// removed first, as [`child_judge`] says.
    fn child_test(test: &str, variable: &str, tool: &Path) -> Child {
        sweep(&std::env::temp_dir());
        Command::new(std::env::current_exe().expect("the test binary"))
            .args(["--exact", test, "--nocapture", "--test-threads=1"])
            .env(variable, tool)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the test binary runs")
    }

    /// The directory the run of TLC of the process `process` is made in,
    /// once one is.
    fn run_dir_of(process: u32) -> Option<PathBuf> {
        let opening = format!("{DIR_PREFIX}tlc-{process}-");
        std::fs::read_dir(std::env::temp_dir())
            .ok()?
            .flatten()
            .find(|entry| entry.file_name().to_string_lossy().starts_with(&opening))
            .map(|entry| entry.path())
    }

    /// Whether the process numbered `process` has ended: it is gone, or only
    /// its exit status is left.
    #[cfg(target_os = "linux")]
    fn ended(process: i32) -> bool {
        match std::fs::read_to_string(format!("/proc/{process}/stat")) {
            Err(_) => true,
            Ok(stat) => stat
                .rsplit_once(") ")
                .is_some_and(|(_, after)| after.starts_with('Z')),
        }
    }

    /// Turns red if a judge a signal ends leaves the directory of its run of
    /// TLC behind (the defect: it was removed only when the run ended), ends
    /// with no signal or another, leaves the tool running, or shows nothing
    /// of the run until it ends: the tool says how far its search has gone
    /// and never ends, and the line is shown all the same.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_judge_a_signal_ends_leaves_no_directory_and_no_tool_behind() {
        use std::os::unix::process::ExitStatusExt;
        let tools = tool_dir();
        let tool = fake_tlc(tools.path(), "exec sleep 600");
        let mut child = child_judge(&tool);
        let process = child.id();
        let until = std::time::Instant::now() + Duration::from_secs(120);
        let started = loop {
            if let Some(started) =
                run_dir_of(process)
                    .map(|dir| dir.join("started"))
                    .filter(|started| {
                        std::fs::read_to_string(started).is_ok_and(|text| text.ends_with('\n'))
                    })
            {
                break started;
            }
            if let Ok(Some(status)) = child.try_wait() {
                let ran = child.wait_with_output().expect("its output is read");
                panic!(
                    "the judge ended before its tool started ({status}): {}{}",
                    String::from_utf8_lossy(&ran.stdout),
                    String::from_utf8_lossy(&ran.stderr)
                );
            }
            if std::time::Instant::now() >= until {
                let _ = child.kill();
                panic!("the tool never started");
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        let run_dir = started.parent().expect("a directory").to_path_buf();
        let tool_process: i32 = std::fs::read_to_string(&started)
            .expect("the tool's number")
            .trim()
            .parse()
            .expect("a number");
        let judge = rustix::process::Pid::from_raw(i32::try_from(process).expect("a number"))
            .expect("a process");
        rustix::process::kill_process(judge, rustix::process::Signal::TERM)
            .expect("the judge is sent SIGTERM");
        let ran = child.wait_with_output().expect("the judge ends");
        let stderr = String::from_utf8_lossy(&ran.stderr);
        assert_eq!(
            ran.status.signal(),
            Some(signal_hook::consts::SIGTERM),
            "{}{stderr}",
            String::from_utf8_lossy(&ran.stdout)
        );
        assert!(
            !run_dir.exists(),
            "the run's directory is left: {}",
            run_dir.display()
        );
        assert_eq!(run_dir_of(process), None, "a directory of the run is left");
        let until = std::time::Instant::now() + Duration::from_secs(10);
        while !ended(tool_process) {
            assert!(
                std::time::Instant::now() < until,
                "the tool runs on after its judge ended"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(
            stderr.contains(&format!("formal: TLC run 1: {PROGRESS}")),
            "how far the search has gone is not shown as it goes: {stderr}"
        );
    }

    /// Turns red if a run of TLC shows no line as it starts (its number, its
    /// step, its module and configuration) or none of how far its search has
    /// gone or as it ends, shows them on stdout, where the answer goes, or
    /// keeps from its answer what TLC printed, which the answer is read of.
    #[test]
    fn a_run_shows_its_start_and_its_progress_on_stderr_alone() {
        let tools = tool_dir();
        let tool = fake_tlc(tools.path(), "exit 0");
        let child = child_judge(&tool);
        let process = child.id();
        let ran = child.wait_with_output().expect("the judge ends");
        let stdout = String::from_utf8_lossy(&ran.stdout);
        let stderr = String::from_utf8_lossy(&ran.stderr);
        assert!(ran.status.success(), "{stdout}{stderr}");
        assert!(
            stdout.contains("answered 0 with Some(80) distinct states"),
            "{stdout}{stderr}"
        );
        assert!(
            stderr.contains(&format!(
                "formal: TLC run 1 ({STEP}): module M, configuration M.cfg"
            )),
            "{stderr}"
        );
        assert!(
            stderr.contains(&format!("formal: TLC run 1: {PROGRESS}")),
            "{stderr}"
        );
        assert!(
            stderr.contains("formal: TLC run 1: ended with status 0 after "),
            "{stderr}"
        );
        assert!(
            !stderr.contains("formal: TLC run 1: Starting..."),
            "{stderr}"
        );
        assert!(!stdout.contains("formal: TLC run"), "{stdout}");
        assert_eq!(run_dir_of(process), None, "the run's directory is left");
    }

    /// docs/adr/0115, D15, "Searches made at once": turns red if a halt
    /// leaves a tool it holds running, if a tool is started on a thread
    /// after the halt it works within was called, or if a tool started
    /// outside the halt is refused by it.
    #[test]
    fn a_halt_ends_the_tools_it_holds_and_starts_none_after() {
        use std::os::unix::process::ExitStatusExt;
        let halt = Arc::new(Halt::default());
        let begun = std::sync::Barrier::new(2);
        let started = std::time::Instant::now();
        let ran = std::thread::scope(|scope| {
            let held = scope.spawn(|| {
                Halt::within(&halt, || {
                    output(
                        Command::new("/bin/sh").args(["-c", "echo begun; sleep 600"]),
                        &|line: &str| {
                            if line == "begun" {
                                begun.wait();
                            }
                        },
                    )
                })
            });
            begun.wait();
            assert!(!halt.halted());
            halt.halt();
            held.join()
                .unwrap_or_else(|panicked| std::panic::resume_unwind(panicked))
        })
        .expect("the run");
        assert_eq!(
            ran.status.signal(),
            Some(signal_hook::consts::SIGKILL),
            "{:?}",
            ran.status
        );
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the run outlived its halt"
        );
        assert!(halt.halted());
        let late = Halt::within(&halt, || {
            output(
                Command::new("/bin/sh").args(["-c", "echo late"]),
                &|_line: &str| {},
            )
        });
        assert_eq!(
            late.expect_err("a tool started after its halt").kind(),
            io::ErrorKind::Interrupted
        );
        let outside = output(
            Command::new("/bin/sh").args(["-c", "echo outside"]),
            &|_line: &str| {},
        )
        .expect("a tool outside the halt");
        assert!(outside.status.success());
    }

    /// Turns red if a run past its guard is not ended, or is not said to be,
    /// if a run that ends of itself within its guard is said to be ended by
    /// it, or if what a run printed before its guard ended it is lost.
    #[test]
    fn a_guard_ends_a_run_past_it_and_no_other() {
        let started = std::time::Instant::now();
        let (ran, guarded) = output_within(
            Command::new("/bin/sh").args(["-c", "echo begun; sleep 600"]),
            &|_line: &str| {},
            Some(Duration::from_millis(300)),
        )
        .expect("the run");
        assert!(guarded, "the guard did not end the run: {:?}", ran.status);
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the run outlived its guard"
        );
        assert_eq!(String::from_utf8_lossy(&ran.stdout), "begun\n");
        let (ran, guarded) = output_within(
            Command::new("/bin/sh").args(["-c", "echo done"]),
            &|_line: &str| {},
            Some(Duration::from_secs(600)),
        )
        .expect("the run");
        assert!(!guarded);
        assert!(ran.status.success());
        assert_eq!(String::from_utf8_lossy(&ran.stdout), "done\n");
    }

    /// Turns red if the memory a run held is not read while it runs on
    /// Linux, or a run that ends before the first reading is given one (a
    /// reading taken before its program replaced the judge's copy of itself
    /// would be the judge's).
    #[cfg(target_os = "linux")]
    #[test]
    fn the_most_memory_a_run_held_is_read_while_it_runs() {
        let long = output_watched(
            Command::new("/bin/sh").args(["-c", "sleep 2.5"]),
            &|_line: &str| {},
            None,
        )
        .expect("the run");
        assert!(long.output.status.success());
        assert!(!long.guarded);
        assert!(
            long.peak_kb.is_some_and(|kb| kb > 0),
            "no reading of a run of 2.5 s: {:?}",
            long.peak_kb
        );
        let short = output_watched(
            Command::new("/bin/sh").args(["-c", "true"]),
            &|_line: &str| {},
            None,
        )
        .expect("the run");
        assert_eq!(short.peak_kb, None);
    }

    /// Turns red if a directory a judge left whose process is gone is kept,
    /// or one is removed that a live process made, that a process holds
    /// locked whatever its number says, or that a judge did not name.
    #[test]
    fn a_directory_left_by_a_judge_that_is_gone_is_removed_and_no_other() {
        let parent = WorkDir::new("test-sweep").expect("a working directory");
        // No process is ever numbered so: a number is at most 2^22 on Linux.
        let gone = i32::MAX;
        let own = std::process::id();
        let made = |name: String| {
            let path = parent.path().join(name);
            std::fs::create_dir_all(path.join("states")).expect("made");
            std::fs::write(path.join("states").join("1.fp"), "states").expect("written");
            path
        };
        let left = made(format!("{DIR_PREFIX}tlc-{gone}-5-0"));
        let left_with_dashes = made(format!("{DIR_PREFIX}test-at-once-{gone}-5-1"));
        let live = made(format!("{DIR_PREFIX}tlc-{own}-5-2"));
        let locked_by_one = made(format!("{DIR_PREFIX}tlc-{gone}-5-3"));
        let other = made(format!("sce-other-tlc-{gone}-5-4"));
        let unnamed = made(format!("{DIR_PREFIX}tlc-{gone}-moment-5"));
        let lock = locked(&locked_by_one).expect("locked");
        sweep(parent.path());
        assert!(!left.exists(), "{}", left.display());
        assert!(!left_with_dashes.exists(), "{}", left_with_dashes.display());
        for kept in [&live, &locked_by_one, &other, &unnamed] {
            assert!(kept.is_dir(), "{}", kept.display());
        }
        drop(lock);
    }

    /// Turns red if the process is read of another field of a judge's name,
    /// or of a name a judge does not give.
    #[test]
    fn the_process_that_made_a_directory_is_read_of_its_name() {
        assert_eq!(
            maker("sce-formal-tlc-4242-1765000000000000000-7"),
            Some(4242)
        );
        assert_eq!(maker("sce-formal-test-at-once-17-99-0"), Some(17));
        for name in [
            "sce-formal-tlc-4242-99",
            "sce-formal--4242-99-0",
            "sce-formal-tlc-x-99-0",
            "sce-formal-schedules-test-4242",
            "tlc-4242-99-0",
        ] {
            assert_eq!(maker(name), None, "{name}");
        }
    }
}
