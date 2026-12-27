// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The runner program of a generated suite (docs/SCE_TTCN3_LANE.md §4, §10.5):
// it runs every test case a world selects against its recorded input trace
// and writes each one's canonical test log.
//
// The unit of a suite generates the program's `main`
// (`SCE::Generated::<Suite>::main`), which hands Runner::main() the suite's
// tables; a build makes it a program with a one-line `main` that calls it. The
// command line is the same on every backend:
//
//   <runner> --trace-dir <dir> --log-dir <dir> [--record-dir <dir>] [--world <feature>,...]
//            [--module-parameter <id>=<value>]...
//   <runner> --managed
//
// `--managed` is for a test manager, a program that starts this one: it runs one test
// case, asked for on the standard input and told of on the standard output
// (docs/adr/0247; test/Managed.h). It stands alone, and what follows is of the other
// use, the replay of recorded traces.
//
// - `--trace-dir`: the directory of the traces, `<test case>.json` each
//   (`schemas/sce-test-trace.v1.schema.json`);
// - `--log-dir`: the directory the logs are written to, `<test case>.log.json`
//   each, the canonical test log's text with nothing after it
//   (`schemas/sce-test-log.v1.schema.json`), made where it is missing;
// - `--record-dir`: the directory the records are written to, `<test case>.json`
//   each, the canonical text of the trace of what crossed the system adapter of
//   the run, its `outputs` given, with nothing after it (docs/adr/0102, section
//   3), made where it is missing; none is written where it is not given, nor for a
//   test case whose trace was not played;
// - `--world`: the features the world enables, by name, separated by commas,
//   each with every feature it requires; none where it is not given (ADR 0057
//   §2);
// - `--module-parameter`: a module parameter's value, in place of its default
//   where it has one, written as `<sce:module-parameter value>` writes a literal
//   of its type (docs/SCE_TEST_PROFILE.md §11.4, §11.8); repeated, one per
//   parameter.
//
// Each test case run prints `<test case> <verdict>` on its own line. A test case
// whose trace is missing or refused has no verdict: the test system failed before
// it started, so no line is printed for it and no log written, its reason goes to
// the standard error, and the next test case is run. A log or a record of it that
// an earlier run left in the directories is removed, so that what they hold is of
// this run; a trace is never removed, also where the records go to the directory
// of the traces. The exit status is 0 when every selected test case ran and its
// log was written, whatever its verdict: the verdict is the log's. It is 2 when a
// test case has none, when the command line is not one of the above, when what it
// asks for does not fit the suite (Suite::judged()), each thing of it on a line of
// the standard error, or when a log or a record cannot be written.
//
// The record of a replay is a trace of the same test case (`--record-dir`): the
// same inputs, each at the instant the run took it, and the run's sends to the
// system ports. Replayed, it is the same run.
//
// The Rust sibling is `sce_rust_runtime::test::runner`, whose command line,
// output and refusals these are, word for word.

#ifndef SCE_CPP_TEST_RUNNER_H
#define SCE_CPP_TEST_RUNNER_H

#include <cerrno>
#include <cstddef>
#include <cstdio>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <ios>
#include <optional>
#include <ostream>
#include <sstream>
#include <stdexcept>
#include <streambuf>
#include <string>
#include <system_error>
#include <utility>
#include <vector>

#include "common/ILoggerBackend.h"
#include "common/LogSink.h"
#include "common/Logger.h"
#include "common/SourceLocation.h"
#include "test/Managed.h"
#include "test/ModuleParameters.h"
#include "test/Refusal.h"
#include "test/Suite.h"
#include "test/SystemAdapter.h"
#include "test/Trace.h"
#include "test/Verdict.h"

namespace SCE::Test::Runner {

/// The program's usage, a line for each of its two uses.
inline constexpr const char *USAGE = "usage: <runner> --trace-dir <dir> --log-dir <dir> [--record-dir <dir>] "
                                     "[--world <feature>,...] [--module-parameter <id>=<value>]...\n"
                                     "usage: <runner> --managed";

/// The command line of a test manager.
inline constexpr const char *MANAGED = "--managed";

/// What the command line asks of the runner.
struct RunnerOptions {
    /// The directory of the traces, `<test case>.json` each.
    std::filesystem::path traceDir;
    /// The directory the logs are written to, `<test case>.log.json` each.
    std::filesystem::path logDir;
    /// The directory the records are written to, `<test case>.json` each; none
    /// where no record is asked for.
    std::optional<std::filesystem::path> recordDir;
    /// The features the world enables.
    Features world;
    /// Each `--module-parameter`, the literal it gives by its id.
    GivenValues moduleParameters;

    /// The options @p args give, the program's name not among them; refused
    /// with std::invalid_argument, naming why, where they are not the
    /// program's command line.
    static RunnerOptions parse(const std::vector<std::string> &args) {
        RunnerOptions options;
        bool traceDirGiven = false;
        bool logDirGiven = false;
        bool worldGiven = false;
        std::string world;
        // Every option takes one value: the line is read a pair at a time.
        for (std::size_t at = 0; at < args.size(); at += 2) {
            const std::string &option = args[at];
            if (option == MANAGED) {
                throw std::invalid_argument(option + " stands alone on the command line");
            }
            if (at + 1 == args.size()) {
                throw std::invalid_argument(option + " is given no value");
            }
            const std::string &value = args[at + 1];
            if (option == "--trace-dir" && !traceDirGiven) {
                options.traceDir = value;
                traceDirGiven = true;
            } else if (option == "--log-dir" && !logDirGiven) {
                options.logDir = value;
                logDirGiven = true;
            } else if (option == "--record-dir" && !options.recordDir) {
                options.recordDir = value;
            } else if (option == "--world" && !worldGiven) {
                world = value;
                worldGiven = true;
            } else if (option == "--module-parameter") {
                const std::size_t equals = value.find('=');
                if (equals == std::string::npos) {
                    // What it holds is not repeated: it may be a secret's value.
                    throw std::invalid_argument("what --module-parameter is given is not <id>=<value>");
                }
                const std::string id = value.substr(0, equals);
                if (options.moduleParameters.has(id)) {
                    throw std::invalid_argument("the module parameter '" + id + "' is given twice");
                }
                options.moduleParameters.giveLiteral(id, value.substr(equals + 1));
            } else if (option == "--trace-dir" || option == "--log-dir" || option == "--record-dir" ||
                       option == "--world") {
                throw std::invalid_argument(option + " is given twice");
            } else {
                throw std::invalid_argument(option + " is no option of the runner");
            }
        }
        if (!traceDirGiven) {
            throw std::invalid_argument("--trace-dir is not given");
        }
        if (!logDirGiven) {
            throw std::invalid_argument("--log-dir is not given");
        }
        std::stringstream features(world);
        std::string feature;
        while (std::getline(features, feature, ',')) {
            if (!feature.empty()) {
                options.world.insert(feature);
            }
        }
        return options;
    }
};

/// The trace of the test case @p testCase, `<dir>/<test case>.json`; refused
/// with TraceRefusal, naming why, where it is not read or not a trace.
inline Trace readTrace(const std::filesystem::path &dir, const std::string &testCase) {
    const std::filesystem::path path = dir / (testCase + ".json");
    std::ifstream in(path, std::ios::binary);
    if (!in) {
        throw TraceRefusal(path.string() + " is not read: " + std::strerror(errno));
    }
    std::ostringstream text;
    text << in.rdbuf();
    if (in.bad()) {
        throw TraceRefusal(path.string() + " is not read: " + std::strerror(errno));
    }
    return Trace::parse(text.str());
}

namespace detail {

/// Writes @p text to @p path; refused with std::runtime_error, naming the file,
/// where it cannot be done.
inline void written(const std::filesystem::path &path, const std::string &text) {
    std::ofstream file(path, std::ios::binary | std::ios::trunc);
    file << text;
    file.close();
    if (!file) {
        throw std::runtime_error(path.string() + " is not written");
    }
}

/// Removes what an earlier run left at @p path, which may be nothing; refused with
/// std::runtime_error, naming the file, where it cannot be done.
inline void removed(const std::filesystem::path &path) {
    std::error_code error;
    std::filesystem::remove(path, error);
    if (error) {
        throw std::runtime_error(path.string() + " is not removed: " + error.message());
    }
}

/// Whether @p a and @p b are one directory, however each is written.
inline bool oneDirectory(const std::filesystem::path &a, const std::filesystem::path &b) {
    std::error_code error;
    const bool one = std::filesystem::equivalent(a, b, error);
    return !error && one;
}

}  // namespace detail

/// Writes what the run of @p recorded in the suite @p suite came to: its reasons on
/// @p err, its log and its record in the directories of @p options and its verdict
/// on @p out. Whether it has a verdict; refused with std::runtime_error, naming the
/// file, where one cannot be written, or that of an earlier run not removed.
inline bool report(const std::string &suite, const RunnerOptions &options, const RecordedCase &recorded,
                   std::ostream &out, std::ostream &err) {
    const CaseResult &result = recorded.ran;
    const std::string &name = result.testCase;
    for (const LogRecord &line : result.end.log()) {
        if (line.kind == LogKind::Error) {
            err << name << ": " << line.component << ": " << line.detail << "\n";
        }
    }
    if (result.end.stopped() != nullptr) {
        err << name << ": the run was stopped\n";
    } else if (const FailedRun *failed = result.end.failed()) {
        err << name << ": " << failed->failure.text() << "\n";
        if (failed->closeFailure) {
            err << name << ": as the adapter was closed: " << failed->closeFailure->text() << "\n";
        }
    }
    const std::filesystem::path logPath = options.logDir / (name + ".log.json");
    if (const std::optional<std::string> log = result.canonicalLog(suite)) {
        detail::written(logPath, *log);
    } else {
        detail::removed(logPath);
    }
    if (options.recordDir) {
        const std::filesystem::path recordPath = *options.recordDir / (name + ".json");
        if (recorded.record) {
            detail::written(recordPath, recorded.record->canonicalText());
        } else if (!detail::oneDirectory(*options.recordDir, options.traceDir)) {
            // In the directory of the traces it is the trace that was not played.
            detail::removed(recordPath);
        }
    }
    const std::optional<Verdict> verdict = result.verdict();
    if (verdict) {
        out << name << " " << verdictName(*verdict) << "\n";
    }
    return verdict.has_value();
}

/// The runner program of @p suite on the command line @p args, the program's
/// name not among them (docs/SCE_TTCN3_LANE.md §4), which prints each test
/// case's verdict on @p out and each reason on @p err: see the header's
/// description. Returns the exit status. It replays recorded traces alone:
/// `--managed` is of the process's own streams, and refused here.
inline int main(const Suite &suite, const std::vector<std::string> &args, std::ostream &out, std::ostream &err) {
    RunnerOptions options;
    try {
        options = RunnerOptions::parse(args);
    } catch (const std::invalid_argument &refused) {
        err << refused.what() << "\n" << USAGE << "\n";
        return 2;
    }
    const TraceSource traces = [&options](const std::string &testCase) {
        return readTrace(options.traceDir, testCase);
    };
    std::vector<RecordedCase> ran;
    try {
        if (options.recordDir) {
            ran = recordSuiteWithTraces(suite, options.world, traces, options.moduleParameters);
        } else {
            for (CaseResult &result : runSuiteWithTraces(suite, options.world, traces, options.moduleParameters)) {
                ran.push_back(RecordedCase{std::move(result), std::nullopt});
            }
        }
    } catch (const Refusals &refused) {
        err << refused.what() << "\n";
        return 2;
    }
    std::vector<std::filesystem::path> dirs{options.logDir};
    if (options.recordDir) {
        dirs.push_back(*options.recordDir);
    }
    for (const std::filesystem::path &dir : dirs) {
        std::error_code made;
        std::filesystem::create_directories(dir, made);
        if (made) {
            err << dir.string() << " is not made: " << made.message() << "\n";
            return 2;
        }
    }
    bool everyVerdict = true;
    for (const RecordedCase &recorded : ran) {
        try {
            everyVerdict = report(suite.name, options, recorded, out, err) && everyVerdict;
        } catch (const std::runtime_error &refused) {
            err << refused.what() << "\n";
            return 2;
        }
    }
    out.flush();
    return everyVerdict ? 0 : 2;
}

namespace detail {

/// A stream buffer that writes through to a C stream, so the program writes
/// its standard output and its standard error through std::ostream without
/// naming the standard library's own stream objects.
class CStreamBuffer : public std::streambuf {
public:
    explicit CStreamBuffer(std::FILE *file) : file_(file) {}

protected:
    int_type overflow(int_type character) override {
        if (traits_type::eq_int_type(character, traits_type::eof())) {
            return traits_type::not_eof(character);
        }
        return std::fputc(character, file_) == EOF ? traits_type::eof() : character;
    }

    std::streamsize xsputn(const char *text, std::streamsize count) override {
        return static_cast<std::streamsize>(std::fwrite(text, 1, static_cast<std::size_t>(count), file_));
    }

    int sync() override {
        return std::fflush(file_) == 0 ? 0 : -1;
    }

private:
    std::FILE *file_;
};

/// The name a diagnostic line on the standard error gives @p level.
inline const char *levelName(LogLevel level) noexcept {
    switch (level) {
    case LogLevel::Trace:
        return "trace";
    case LogLevel::Debug:
        return "debug";
    case LogLevel::Info:
        return "info";
    case LogLevel::Warn:
        return "warning";
    case LogLevel::Error:
        return "error";
    case LogLevel::Critical:
        return "critical";
    case LogLevel::Off:
        break;
    }
    return "off";
}

/// Whether the runner program keeps a diagnostic at @p level: where the
/// configured SCE::Logger keeps one, so the level is chosen as it is for any
/// SCE program (`SPDLOG_LEVEL`, Logger::setLevel), and only the stream changes.
inline bool standardErrorWanted(LogLevel level) noexcept {
    try {
        return Logger::shouldLog(level);
    } catch (...) {
        return false;
    }
}

/// A diagnostic, as one line on the standard error, written whole so that two
/// threads' lines do not interleave inside one.
inline void standardErrorEmit(LogLevel level, std::string message, const SCE::source_location &) {
    const std::string line = std::string("[") + levelName(level) + "] " + message + "\n";
    std::fwrite(line.data(), 1, line.size(), stderr);
}

/// The runner program's sink of every SCE_LOG_* line (docs/adr/0060): the
/// standard error, since the standard output is the contract's
/// (docs/SCE_TTCN3_LANE.md §4), the `<test case> <verdict>` lines and nothing
/// else, which a lane parses.
inline constexpr LogSink STANDARD_ERROR_SINK{&standardErrorWanted, &standardErrorEmit};

}  // namespace detail

/// The runner program of @p suite on the command line of a program's `main`:
/// main() above, which prints on the standard output and the standard error, or on
/// `--managed` the program of a test manager (Managed::main()), which runs a test case
/// it asks for against the system adapter @p adapters makes for it.
///
/// @p adapters is asked once for each such run, when its values are judged and before
/// the test case starts, on the thread of the run. On a system with POSIX descriptors
/// the standard output of the process is its standard error by then, and its standard
/// input is at its end, for it and for each process it starts. On any other the program
/// refuses `--managed`.
///
/// The program is what chooses where SCE's diagnostics go (docs/adr/0060), and
/// it chooses the standard error before any machine runs: SCE::Logger's own
/// sink writes them to the standard output, which here is the contract's
/// alone. A host that calls the stream overload above chooses for itself.
inline int mainWith(const Suite &suite, int argc, char **argv, const AdapterFactory &adapters) {
    installLogSink(&detail::STANDARD_ERROR_SINK);
    std::vector<std::string> args;
    for (int at = 1; at < argc; ++at) {
        args.emplace_back(argv[at]);
    }
    detail::CStreamBuffer standardError(stderr);
    std::ostream err(&standardError);
    if (args == std::vector<std::string>{MANAGED}) {
        const int status = Managed::main(suite, adapters, err);
        err.flush();
        return status;
    }
    detail::CStreamBuffer standardOutput(stdout);
    std::ostream out(&standardOutput);
    const int status = main(suite, args, out, err);
    out.flush();
    err.flush();
    return status;
}

/// mainWith(), of a program with no system adapter: a test manager can have it replay a
/// trace and nothing else.
inline int main(const Suite &suite, int argc, char **argv) {
    return mainWith(suite, argc, argv, AdapterFactory());
}

}  // namespace SCE::Test::Runner

#endif  // SCE_CPP_TEST_RUNNER_H
