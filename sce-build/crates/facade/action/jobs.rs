// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How many runs of the generator go on at once.
//!
//! A machine that builds hands out its processors as slots. A process holds one
//! by running. Where a jobserver is named in its environment it asks there for
//! each one more and gives it back as the job that ran on it ends: cargo names
//! one to every build script, GNU make to a recipe, and a scheduler of builds
//! to a run it started. The slots are taken as they come, since a machine
//! grants more of them while a run goes on than it had free when the run began.
//! Where no jobserver is named, the process runs as many at once as its caller
//! says.
//!
//! What is made does not depend on any of it: [`Jobs::in_order`] answers in the
//! order of what it was given, and the refusal it reports is the first in that
//! order, whatever ran beside it and whichever ended first.
//!
//! Whoever starts the generator many times over does it here: a tree, whose
//! runs are processes, and a build script that generates its documents in its
//! own process (`backends/rust/forge-conformance/build.rs`), whose runs are
//! threads. A thread is kept for the items after its first, since the generator
//! holds some of what it has read by the thread that read it: the compiled
//! schema of a document, and the facts of the documents it imports.

use std::io;
use std::num::NonZeroUsize;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::{mpsc, Mutex, OnceLock, PoisonError};
use std::thread;

use jobserver::{Acquired, Client, FromEnvErrorKind, HelperThread};

/// The slots a process runs its jobs on.
#[derive(Clone, Debug)]
pub struct Jobs {
    /// Those it has without asking.
    own: NonZeroUsize,
    /// Where it asks for more.
    server: Option<Client>,
}

/// What the threads of [`Jobs::in_order`] tell the thread that started them.
enum Event<A> {
    /// The job of this index ended, with its answer or with its panic.
    Ended(usize, thread::Result<A>),
    /// The jobserver answered the one request made of it.
    Token(io::Result<Acquired>),
}

impl Jobs {
    /// `count` jobs at a time.
    pub fn count(count: NonZeroUsize) -> Jobs {
        Jobs {
            own: count,
            server: None,
        }
    }

    /// The slots of the jobserver this process's environment names, beside the
    /// one the process holds by running, else `count` jobs at a time.
    ///
    /// Called at the start of what a program does, before it opens a file: a
    /// jobserver may be named by the numbers of descriptors the process was
    /// started with.
    pub fn of_environment(count: NonZeroUsize) -> Jobs {
        match jobserver_of_environment() {
            Some(client) => Jobs {
                own: NonZeroUsize::MIN,
                server: Some(client),
            },
            None => Jobs::count(count),
        }
    }

    /// `work` of each of `items`, in the order of `items`, or the first refusal in
    /// that order.
    ///
    /// The items are started in their order, each as soon as there is a slot
    /// for it. One token is asked for while an item waits, and a job that ends
    /// gives one back before the next is started, as GNU make does: whatever
    /// else of the build waits for a slot, a compiler of cargo's among it, comes
    /// to its turn between two items and not after the last. After a refusal no
    /// other item is started; those before the refused one were started before
    /// it, so waiting for what runs is enough to know which refusal comes first.
    /// A `work` that panics refuses its item, and the panic is the caller's.
    ///
    /// Where no token comes, the items are worked on one after another in the
    /// slot the process has.
    pub fn in_order<T, R, E>(
        &self,
        items: &[T],
        work: impl Fn(&T) -> Result<R, E> + Sync,
    ) -> Result<Vec<R>, E>
    where
        T: Sync,
        R: Send + 'static,
        E: Send + From<io::Error> + 'static,
    {
        let own = self.own.get();
        let work = &work;
        let mut answers: Vec<Option<thread::Result<Result<R, E>>>> =
            items.iter().map(|_| None).collect();
        let mut unserved = None;
        // The index of each item started, for whichever thread is free.
        let (give, given) = mpsc::channel::<usize>();
        let given = &Mutex::new(given);
        thread::scope(|scope| {
            // Dropped before the threads are waited for, which end as nothing
            // more can be given to them.
            let give = give;
            let mut threads = 0;
            let (sender, events) = mpsc::channel();
            let mut helper: Option<HelperThread> = None;
            let mut tokens: Vec<Acquired> = Vec::new();
            let (mut started, mut running) = (0, 0);
            let (mut asked, mut ending) = (false, false);
            loop {
                while !ending && started < items.len() && running < own + tokens.len() {
                    if threads == running {
                        let sender = sender.clone();
                        let turns = move || loop {
                            let next = given.lock().unwrap_or_else(PoisonError::into_inner).recv();
                            let Ok(index) = next else { break };
                            let answer = catch_unwind(AssertUnwindSafe(|| work(&items[index])));
                            // Refused only when the thread that started this one
                            // is unwinding, and nobody reads the answer.
                            let _ = sender.send(Event::Ended(index, answer));
                        };
                        // On the stack the generator works on, since a job may
                        // generate a document in this process.
                        crate::stack::spawn_scoped(scope, turns);
                        threads += 1;
                    }
                    give.send(started)
                        .expect("this function holds the other end");
                    started += 1;
                    running += 1;
                }
                if ending || started == items.len() {
                    helper = None;
                } else if let (Some(client), false) = (&self.server, asked) {
                    match ask(&mut helper, client, &sender) {
                        Ok(()) => asked = true,
                        Err(error) => {
                            unserved = Some(error);
                            ending = true;
                            continue;
                        }
                    }
                }
                // A token that came when no item waited any more.
                tokens.truncate(running.saturating_sub(own));
                if running == 0 {
                    break;
                }
                match events.recv().expect("this thread holds a sender") {
                    Event::Ended(index, answer) => {
                        running -= 1;
                        tokens.truncate(running.saturating_sub(own));
                        ending |= !matches!(answer, Ok(Ok(_)));
                        answers[index] = Some(answer);
                    }
                    Event::Token(Ok(token)) => {
                        asked = false;
                        tokens.push(token);
                    }
                    Event::Token(Err(error)) => {
                        asked = false;
                        unserved = Some(error);
                        ending = true;
                    }
                }
            }
        });
        let answered = answers
            .into_iter()
            .flatten()
            .map(|answer| answer.unwrap_or_else(|panic| resume_unwind(panic)))
            .collect::<Result<Vec<R>, E>>()?;
        match unserved {
            Some(error) if answered.len() < items.len() => Err(io::Error::new(
                error.kind(),
                format!("the jobserver of this build gave no slot: {error}"),
            )
            .into()),
            _ => Ok(answered),
        }
    }
}

/// Ask `client` for one token, which `sender` is told of when it comes, by
/// `helper`: the thread that waits for it, started by the first request.
fn ask<A: Send + 'static>(
    helper: &mut Option<HelperThread>,
    client: &Client,
    sender: &mpsc::Sender<Event<A>>,
) -> io::Result<()> {
    let waiting = match helper.take() {
        Some(waiting) => waiting,
        None => {
            let sender = sender.clone();
            client.clone().into_helper_thread(move |token| {
                // Refused only when nothing waits for a token any more: the
                // refused one goes back as it is dropped.
                let _ = sender.send(Event::Token(token));
            })?
        }
    };
    waiting.request_token();
    *helper = Some(waiting);
    Ok(())
}

/// The jobserver this process's environment names, looked for once: its
/// descriptors are taken over by the first look.
fn jobserver_of_environment() -> Option<Client> {
    static FOUND: OnceLock<Option<Client>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            // SAFETY: the environment names a jobserver by a path, or by the
            // numbers of two descriptors this process was started with, and a
            // number that is not open, or is not a pipe, is refused rather than
            // used (`true`). This is the one place of the process that looks,
            // and it looks once.
            let looked = unsafe { Client::from_env_ext(true) };
            match looked.client {
                Ok(client) => Some(client),
                Err(error) => {
                    // A build that names a jobserver this process cannot reach
                    // (a recipe of make that is not marked as a make of its
                    // own) is told, since all it would see is a slower run.
                    if !matches!(
                        error.kind(),
                        FromEnvErrorKind::NoEnvVar
                            | FromEnvErrorKind::NoJobserver
                            | FromEnvErrorKind::NegativeFd
                            | FromEnvErrorKind::Unsupported
                    ) {
                        eprintln!("the jobserver this build names is not used: {error}");
                    }
                    None
                }
            }
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::{BTreeSet, HashSet};
    use std::sync::Condvar;
    use std::time::Duration;

    fn count(jobs: usize) -> Jobs {
        Jobs::count(NonZeroUsize::new(jobs).expect("a count of jobs"))
    }

    /// The process's own slot and a jobserver that holds `tokens` more.
    #[cfg(unix)]
    fn served(tokens: usize) -> (Jobs, Client) {
        let client = Client::new(tokens).expect("a jobserver");
        let jobs = Jobs {
            own: NonZeroUsize::MIN,
            server: Some(client.clone()),
        };
        (jobs, client)
    }

    /// Which jobs were started, which ended, and how many ran at once at most.
    #[derive(Debug, Default)]
    struct Seen {
        started: BTreeSet<usize>,
        ended: BTreeSet<usize>,
        most: usize,
    }

    #[derive(Default)]
    struct Watch {
        seen: Mutex<Seen>,
        changed: Condvar,
    }

    impl Watch {
        /// Run `job`: seen to start, held until `until` holds, seen to end.
        fn run(&self, job: usize, until: impl Fn(&Seen) -> bool) {
            {
                let mut seen = self.seen.lock().unwrap();
                seen.started.insert(job);
                seen.most = seen.most.max(seen.started.len() - seen.ended.len());
            }
            self.changed.notify_all();
            self.wait(until);
            self.seen.lock().unwrap().ended.insert(job);
            self.changed.notify_all();
        }

        /// Wait until `until` holds, and panic where it does not come to.
        fn wait(&self, until: impl Fn(&Seen) -> bool) {
            let seen = self.seen.lock().unwrap();
            let (seen, waited) = self
                .changed
                .wait_timeout_while(seen, Duration::from_secs(60), |seen| !until(seen))
                .unwrap();
            assert!(!waited.timed_out(), "it did not come to that: {seen:?}");
        }
    }

    /// The answers are in the order of the items, and here each item ends after
    /// every later one has: which is also that all four run at once.
    #[test]
    fn the_answers_are_in_the_order_of_the_items_whichever_ends_first() {
        let watch = Watch::default();
        let answers = count(4).in_order(&[0, 1, 2, 3], |&job| {
            watch.run(job, |seen| {
                (job + 1..4).all(|later| seen.ended.contains(&later))
            });
            Ok::<_, io::Error>(job * 10)
        });
        assert_eq!(answers.unwrap(), [0, 10, 20, 30]);
    }

    /// Of two refusals the first in the order of the items is the answer, also
    /// when the other came first, and an item that waited is not started after.
    #[test]
    fn the_first_refusal_in_order_is_the_answer() {
        let watch = Watch::default();
        let answers = count(3).in_order(&[0, 1, 2, 3, 4, 5, 6, 7], |&job| {
            watch.run(job, |seen| job == 2 || seen.ended.contains(&2));
            match job {
                1 | 2 => Err(io::Error::other(format!("job {job} is refused"))),
                _ => Ok(job),
            }
        });
        assert_eq!(answers.unwrap_err().to_string(), "job 1 is refused");

        let watch = Watch::default();
        let answers = count(1).in_order(&[0, 1, 2, 3], |&job| {
            watch.run(job, |_| true);
            match job {
                1 => Err(io::Error::other("job 1 is refused")),
                _ => Ok(job),
            }
        });
        assert_eq!(answers.unwrap_err().to_string(), "job 1 is refused");
        assert_eq!(watch.seen.lock().unwrap().started, BTreeSet::from([0, 1]));
    }

    /// As many run at once as there are slots and no more: the first jobs wait
    /// for one another, and the most seen at once is the count.
    #[test]
    fn as_many_run_at_once_as_there_are_slots() {
        let items: Vec<usize> = (0..20).collect();
        let watch = Watch::default();
        let answers = count(3).in_order(&items, |&job| {
            watch.run(job, |seen| seen.started.len() >= 3);
            Ok::<_, io::Error>(job)
        });
        assert_eq!(answers.unwrap(), items);
        assert_eq!(watch.seen.lock().unwrap().most, 3);
    }

    /// A jobserver's tokens are slots beside the process's own, and each is
    /// given back.
    #[cfg(unix)]
    #[test]
    fn a_token_of_the_jobserver_is_a_slot_and_is_given_back() {
        let items: Vec<usize> = (0..20).collect();
        let (jobs, client) = served(2);
        let watch = Watch::default();
        let answers = jobs.in_order(&items, |&job| {
            watch.run(job, |seen| seen.started.len() >= 3);
            Ok::<_, io::Error>(job)
        });
        assert_eq!(answers.unwrap(), items);
        assert_eq!(watch.seen.lock().unwrap().most, 3);
        assert_eq!(client.available().expect("the tokens it holds"), 2);
    }

    /// The token of a job that ended goes back before the next job is started:
    /// another of the build that waits for the one token gets it while jobs
    /// still wait. The first job holds the process's own slot until it has.
    #[cfg(unix)]
    #[test]
    fn a_token_goes_back_between_two_jobs() {
        let items: Vec<usize> = (0..500).collect();
        let (jobs, client) = served(1);
        let watch = Watch::default();
        let turn = OnceLock::new();
        let answers = thread::scope(|scope| {
            scope.spawn(|| {
                watch.wait(|seen| seen.started.contains(&1));
                let _token = client.acquire().expect("the one token");
                let seen = watch.seen.lock().unwrap();
                turn.set(seen.started.len()).expect("one turn");
                drop(seen);
                watch.changed.notify_all();
            });
            jobs.in_order(&items, |&job| {
                watch.run(job, |_| job != 0 || turn.get().is_some());
                Ok::<_, io::Error>(job)
            })
        });
        assert_eq!(answers.unwrap(), items);
        let started = turn.get().expect("the other's turn");
        assert!(*started < items.len(), "its turn came after every job's");
    }

    /// A jobserver with no token to give holds nothing up: the process has the
    /// slot it runs in.
    #[cfg(unix)]
    #[test]
    fn a_jobserver_that_gives_nothing_leaves_the_process_its_own_slot() {
        let (jobs, client) = served(0);
        let watch = Watch::default();
        let answers = jobs.in_order(&[0, 1, 2, 3], |&job| {
            watch.run(job, |_| true);
            Ok::<_, io::Error>(job)
        });
        assert_eq!(answers.unwrap(), [0, 1, 2, 3]);
        assert_eq!(watch.seen.lock().unwrap().most, 1);
        assert_eq!(client.available().expect("the tokens it holds"), 0);
    }

    /// A slot that frees while a job runs is taken then: the second job starts
    /// beside the first, which gave the jobserver its one token itself.
    #[cfg(unix)]
    #[test]
    fn a_token_that_comes_while_a_job_runs_is_taken_then() {
        let (jobs, client) = served(0);
        let watch = Watch::default();
        let answers = jobs.in_order(&[0, 1], |&job| {
            if job == 0 {
                client.release_raw().expect("a token for the jobserver");
            }
            watch.run(job, |seen| seen.started.len() == 2);
            Ok::<_, io::Error>(job)
        });
        assert_eq!(answers.unwrap(), [0, 1]);
        assert_eq!(client.available().expect("the tokens it holds"), 1);
    }

    /// Nothing is asked of a jobserver for work that fits the process's slot.
    #[cfg(unix)]
    #[test]
    fn one_item_asks_for_no_token() {
        let (jobs, client) = served(1);
        let held = jobs.in_order(&[()], |()| client.available());
        assert_eq!(held.unwrap(), [1]);
        let held = jobs.in_order(&[(); 0], |()| client.available());
        assert!(held.unwrap().is_empty());
    }

    /// Of a refusal and a panic the first in the order of the items is the
    /// caller's, also when the other came first.
    #[test]
    fn a_panic_comes_in_the_order_of_the_items() {
        let watch = Watch::default();
        let caught = catch_unwind(AssertUnwindSafe(|| {
            count(3).in_order(&[0, 1, 2, 3], |&job| {
                watch.run(job, |seen| job == 2 || seen.ended.contains(&2));
                assert_ne!(job, 1, "job 1 fails");
                match job {
                    2 => Err(io::Error::other("job 2 is refused")),
                    _ => Ok(job),
                }
            })
        }));
        assert!(caught.is_err(), "job 1 comes before job 2: {caught:?}");

        let watch = Watch::default();
        let answers = count(3).in_order(&[0, 1, 2, 3], |&job| {
            watch.run(job, |seen| job == 2 || seen.ended.contains(&2));
            assert_ne!(job, 2, "job 2 fails");
            match job {
                1 => Err(io::Error::other("job 1 is refused")),
                _ => Ok(job),
            }
        });
        assert_eq!(answers.unwrap_err().to_string(), "job 1 is refused");
    }

    /// A thread is kept for the items after its first, so what it has read
    /// serves them: as many threads as slots, however many items.
    #[test]
    fn a_thread_is_kept_for_the_items_after_its_first() {
        let items: Vec<usize> = (0..50).collect();
        let used = Mutex::new(HashSet::new());
        let answers = count(3).in_order(&items, |&job| {
            used.lock().unwrap().insert(thread::current().id());
            Ok::<_, io::Error>(job)
        });
        assert_eq!(answers.unwrap(), items);
        let used = used.lock().unwrap().len();
        assert!((1..=3).contains(&used), "{used} threads for three slots");
    }

    /// A job that panics is the caller's panic, after what ran beside it.
    #[test]
    fn a_job_that_panics_is_the_callers_panic() {
        let watch = Watch::default();
        let caught = catch_unwind(AssertUnwindSafe(|| {
            count(2).in_order(&[0, 1], |&job| {
                watch.run(job, |seen| seen.started.len() == 2);
                assert_ne!(job, 0, "job 0 fails");
                Ok::<_, io::Error>(job)
            })
        }));
        let message = caught.expect_err("the panic of job 0");
        let message = message
            .downcast_ref::<String>()
            .expect("the message of an assertion");
        assert!(message.contains("job 0 fails"), "{message}");
        assert_eq!(watch.seen.lock().unwrap().ended, BTreeSet::from([0, 1]));
    }

    /// Names, in the process a test of this module starts by running itself
    /// again ([`again`]), what that process should see of its environment.
    #[cfg(unix)]
    const EXPECTED: &str = "SCE_TEST_JOBS_EXPECTED";

    /// The test `test` of this module as a process of its own, told that
    /// `expected` is what it should see, and with no jobserver in its
    /// environment.
    #[cfg(unix)]
    fn again(test: &str, expected: &str) -> std::process::Command {
        let mut command =
            std::process::Command::new(std::env::current_exe().expect("this test binary"));
        command
            .args(["--exact", "--nocapture"])
            .arg(format!("action::jobs::tests::{test}"))
            .env(EXPECTED, expected);
        for name in ["CARGO_MAKEFLAGS", "MAKEFLAGS", "MFLAGS"] {
            command.env_remove(name);
        }
        command
    }

    /// Run `command`, a process of [`again`], and hold it to have passed its
    /// one test; what it wrote on stderr.
    #[cfg(unix)]
    fn passed(command: &mut std::process::Command) -> String {
        let output = command.output().expect("run this test binary");
        let (out, err) = (
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        );
        assert!(
            output.status.success() && out.contains("1 passed"),
            "{command:?}:\n{out}{err}"
        );
        err
    }

    /// A process whose environment names a jobserver it can reach takes its
    /// slots there and not by the count, and by the count otherwise.
    #[cfg(unix)]
    #[test]
    fn the_jobserver_of_the_environment_goes_before_a_count() {
        const THIS: &str = "the_jobserver_of_the_environment_goes_before_a_count";
        if let Ok(expected) = std::env::var(EXPECTED) {
            let expected: usize = expected.parse().expect("a count of jobs");
            let items: Vec<usize> = (0..20).collect();
            let watch = Watch::default();
            Jobs::of_environment(NonZeroUsize::new(4).unwrap())
                .in_order(&items, |&job| {
                    watch.run(job, |seen| seen.started.len() >= expected);
                    Ok::<_, io::Error>(())
                })
                .unwrap();
            assert_eq!(watch.seen.lock().unwrap().most, expected);
            return;
        }

        let client = Client::new(1).expect("a jobserver");
        let mut reached = again(THIS, "2");
        client.configure(&mut reached);
        passed(&mut reached);
        assert_eq!(client.available().expect("the tokens it holds"), 1);

        passed(&mut again(THIS, "4"));

        let said = passed(again(THIS, "4").env("MAKEFLAGS", "-j --jobserver-auth=1000,1001"));
        assert!(
            said.contains("the jobserver this build names is not used"),
            "descriptors that are not open: {said}"
        );
    }

    /// A jobserver that ends under a build is an error of the build, which says
    /// so, and not a build that goes on one job at a time: here its descriptors
    /// are the process's standard input, which nothing writes to, and output.
    #[cfg(unix)]
    #[test]
    fn a_jobserver_that_ends_is_named() {
        const THIS: &str = "a_jobserver_that_ends_is_named";
        if std::env::var_os(EXPECTED).is_some() {
            let refused = Jobs::of_environment(NonZeroUsize::MIN)
                .in_order(&[(); 50], |()| {
                    thread::sleep(Duration::from_millis(100));
                    Ok::<_, io::Error>(())
                })
                .unwrap_err();
            assert_eq!(refused.kind(), io::ErrorKind::UnexpectedEof);
            let said = refused.to_string();
            assert!(said.contains("the jobserver of this build"), "{said}");
            return;
        }
        passed(
            again(THIS, "an error")
                .env("MAKEFLAGS", "-j --jobserver-auth=0,1")
                .stdin(std::process::Stdio::piped()),
        );
    }
}
