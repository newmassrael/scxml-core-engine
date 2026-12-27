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
//   <runner> --trace-dir <dir> --log-dir <dir> [--world <feature>,...] [--module-parameter <id>=<value>]...
//
// - `--trace-dir`: the directory of the traces, `<test case>.json` each
//   (`schemas/sce-test-trace.v1.schema.json`);
// - `--log-dir`: the directory the logs are written to, `<test case>.log.json`
//   each, the canonical test log's text with nothing after it
//   (`schemas/sce-test-log.v1.schema.json`), made where it is missing;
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
// the standard error, and the next test case is run. A log of it that an earlier
// run left in the directory is removed, so that what the directory holds is of
// this run. The exit status is 0 when every selected test case ran and its log
// was written, whatever its verdict: the verdict is the log's. It is 2 when a test
// case has none, when the command line is not one of the above, when what it asks
// for does not fit the suite (Suite::judged()), each thing of it on a line of the
// standard error, or when a log cannot be written.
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
#include <vector>

#include "common/ILoggerBackend.h"
#include "common/LogSink.h"
#include "common/Logger.h"
#include "common/SourceLocation.h"
#include "test/ModuleParameters.h"
#include "test/Refusal.h"
#include "test/Suite.h"
#include "test/Trace.h"
#include "test/Verdict.h"

namespace SCE::Test::Runner {

/// The program's usage line.
inline constexpr const char *USAGE = "usage: <runner> --trace-dir <dir> --log-dir <dir> "
                                     "[--world <feature>,...] [--module-parameter <id>=<value>]...";

/// What the command line asks of the runner.
struct RunnerOptions {
    /// The directory of the traces, `<test case>.json` each.
    std::filesystem::path traceDir;
    /// The directory the logs are written to, `<test case>.log.json` each.
    std::filesystem::path logDir;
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
            } else if (option == "--trace-dir" || option == "--log-dir" || option == "--world") {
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

/// Writes what the run of @p result in the suite @p suite came to: its reasons on
/// @p err, its log in @p logDir and its verdict on @p out. Whether it has a
/// verdict; refused with std::runtime_error, naming the file, where its log cannot
/// be written, or the one of an earlier run not removed.
inline bool report(const std::string &suite, const std::filesystem::path &logDir, const CaseResult &result,
                   std::ostream &out, std::ostream &err) {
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
    const std::filesystem::path path = logDir / (name + ".log.json");
    const std::optional<std::string> log = result.canonicalLog(suite);
    if (!log) {
        std::error_code removed;
        std::filesystem::remove(path, removed);
        if (removed) {
            throw std::runtime_error(path.string() + " is not removed: " + removed.message());
        }
        return false;
    }
    std::ofstream file(path, std::ios::binary | std::ios::trunc);
    file << *log;
    file.close();
    if (!file) {
        throw std::runtime_error(path.string() + " is not written");
    }
    out << name << " " << verdictName(*result.verdict()) << "\n";
    return true;
}

/// The runner program of @p suite on the command line @p args, the program's
/// name not among them (docs/SCE_TTCN3_LANE.md §4), which prints each test
/// case's verdict on @p out and each reason on @p err: see the header's
/// description. Returns the exit status.
inline int main(const Suite &suite, const std::vector<std::string> &args, std::ostream &out, std::ostream &err) {
    RunnerOptions options;
    try {
        options = RunnerOptions::parse(args);
    } catch (const std::invalid_argument &refused) {
        err << refused.what() << "\n" << USAGE << "\n";
        return 2;
    }
    std::vector<CaseResult> results;
    try {
        results = runSuiteWithTraces(
            suite, options.world,
            [&options](const std::string &testCase) { return readTrace(options.traceDir, testCase); },
            options.moduleParameters);
    } catch (const Refusals &refused) {
        err << refused.what() << "\n";
        return 2;
    }
    std::error_code made;
    std::filesystem::create_directories(options.logDir, made);
    if (made) {
        err << options.logDir.string() << " is not made: " << made.message() << "\n";
        return 2;
    }
    bool everyVerdict = true;
    for (const CaseResult &result : results) {
        try {
            everyVerdict = report(suite.name, options.logDir, result, out, err) && everyVerdict;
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
/// main() above, which prints on the standard output and the standard error.
///
/// The program is what chooses where SCE's diagnostics go (docs/adr/0060), and
/// it chooses the standard error before any machine runs: SCE::Logger's own
/// sink writes them to the standard output, which here is the contract's
/// alone. A host that calls the stream overload above chooses for itself.
inline int main(const Suite &suite, int argc, char **argv) {
    installLogSink(&detail::STANDARD_ERROR_SINK);
    std::vector<std::string> args;
    for (int at = 1; at < argc; ++at) {
        args.emplace_back(argv[at]);
    }
    detail::CStreamBuffer standardOutput(stdout);
    detail::CStreamBuffer standardError(stderr);
    std::ostream out(&standardOutput);
    std::ostream err(&standardError);
    const int status = main(suite, args, out, err);
    out.flush();
    err.flush();
    return status;
}

}  // namespace SCE::Test::Runner

#endif  // SCE_CPP_TEST_RUNNER_H
