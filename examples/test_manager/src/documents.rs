// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The test log and the trace of a run, put together from its frames
//! (docs/adr/0247, D8).
//!
//! Neither is ever held whole: a frame is written out as it comes, since a run may
//! be as long as it likes. The canonical text of a document lets it be: the records
//! of a log and the inputs of a trace are the first of their members.

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::canonical;
use crate::reader::{Conclusion, Outcome};

/// The file of the test log of a test case, where the run ended with a verdict.
pub const LOG: &str = "log.json";
/// The file of the trace of a test case, of every run that started: one that was
/// stopped, that failed or whose program died can be replayed as far as it went.
pub const TRACE: &str = "trace.json";

/// The documents of the run whose frames it is given.
#[derive(Debug)]
pub struct Documents {
    directory: PathBuf,
    records: Items,
    inputs: Items,
    outputs: Items,
    suite: String,
    test_case: Option<String>,
    /// The first thing that could not be written, after which nothing is.
    failed: Option<io::Error>,
}

impl Documents {
    /// Documents in `directory`, which is made where it is missing. Those of an
    /// earlier run are removed: a run that leaves none must not seem to have.
    pub fn in_directory(directory: &Path) -> io::Result<Self> {
        fs::create_dir_all(directory)?;
        for file in [LOG, TRACE] {
            match fs::remove_file(directory.join(file)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        Ok(Documents {
            records: Items::written_to(directory.join("log.json.part"), "{\"records\":[")?,
            inputs: Items::written_to(directory.join("trace.json.part"), "{\"inputs\":[")?,
            outputs: Items::written_to(directory.join("outputs.part"), "")?,
            directory: directory.to_path_buf(),
            suite: String::new(),
            test_case: None,
            failed: None,
        })
    }

    /// Takes `frame`, the next of the run.
    pub fn take(&mut self, frame: &Value) {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
        let written = match frame["kind"].as_str().unwrap_or_default() {
            "hello" => {
                self.suite = text(&frame["suite"]["name"]);
                Ok(())
            }
            "started" => {
                self.test_case = Some(text(&frame["test_case"]));
                Ok(())
            }
            _ if self.failed.is_some() => Ok(()),
            "record" => self.records.push(&frame["record"]),
            "crossing" if frame["direction"] == "input" => self.inputs.push(&frame["crossing"]),
            "crossing" => self.outputs.push(&frame["crossing"]),
            // A message nobody took has crossed nothing, and the rest is no part of
            // either document.
            _ => Ok(()),
        };
        if let Err(error) = written {
            self.failed = Some(error);
        }
    }

    /// Ends the documents of a run of which `conclusion` is concluded: the trace of
    /// a run that started, and the log of one that ended with a verdict.
    pub fn end(self, conclusion: &Conclusion) -> io::Result<()> {
        let Documents {
            directory,
            records,
            mut inputs,
            outputs,
            suite,
            test_case,
            failed,
        } = self;
        if let Some(error) = failed {
            return Err(error);
        }
        let Some(test_case) = test_case else {
            records.dropped()?;
            inputs.dropped()?;
            return outputs.dropped();
        };
        let of = |schema: &str| {
            format!(
                "\"schema\":\"{schema}\",\"suite\":{},\"test_case\":{}",
                canonical::string(&suite),
                canonical::string(&test_case)
            )
        };
        match &conclusion.outcome {
            Outcome::Verdict { verdict, .. } => {
                let verdict = canonical::string(verdict);
                let rest = format!("],{},\"verdict\":{verdict}}}", of("sce-test-log.v1"));
                records.ended(&rest, &directory.join(LOG))?;
            }
            Outcome::Described(_)
            | Outcome::Accepted
            | Outcome::Refused(_)
            | Outcome::Stopped { .. }
            | Outcome::Failed(_) => records.dropped()?,
        }
        inputs.file.write_all(b"],\"outputs\":[")?;
        outputs.moved_into(&mut inputs.file)?;
        let rest = format!("],{}}}", of("sce-test-trace.v1"));
        inputs.ended(&rest, &directory.join(TRACE))
    }
}

/// The items of a JSON array, each written as it comes, in a file that has the name
/// of its document only once it is one.
#[derive(Debug)]
struct Items {
    path: PathBuf,
    file: BufWriter<File>,
    is_empty: bool,
}

impl Items {
    /// No items yet, in the file `path`, after `opening`.
    fn written_to(path: PathBuf, opening: &str) -> io::Result<Self> {
        let mut file = BufWriter::new(File::create(&path)?);
        file.write_all(opening.as_bytes())?;
        Ok(Items {
            path,
            file,
            is_empty: true,
        })
    }

    fn push(&mut self, item: &Value) -> io::Result<()> {
        if !self.is_empty {
            self.file.write_all(b",")?;
        }
        self.is_empty = false;
        self.file.write_all(canonical::text(item).as_bytes())
    }

    /// The items with `rest` after them are the document `path`.
    fn ended(mut self, rest: &str, path: &Path) -> io::Result<()> {
        self.file.write_all(rest.as_bytes())?;
        self.file.flush()?;
        fs::rename(&self.path, path)
    }

    /// The items are written into `file` instead.
    fn moved_into(mut self, file: &mut impl Write) -> io::Result<()> {
        self.file.flush()?;
        io::copy(&mut BufReader::new(File::open(&self.path)?), file)?;
        self.dropped()
    }

    /// The items are of no document.
    fn dropped(self) -> io::Result<()> {
        fs::remove_file(&self.path)
    }
}
