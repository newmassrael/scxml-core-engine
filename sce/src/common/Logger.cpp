// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// This file is part of SCE (SCXML Core Engine).
//
// Dual Licensed:
// 1. AGPL-3.0 + Linking Exception: Free for unmodified use (see LICENSE-EXCEPTION.md)
// 2. Commercial: For modifications (contact newmassrael@gmail.com)
//
// Commercial License:
//   Pricing: contact newmassrael@gmail.com
//   Contact: https://github.com/newmassrael
//
// Full terms: https://github.com/newmassrael/scxml-core-engine/blob/main/LICENSE

#include "common/Logger.h"

#ifdef SCE_USE_SPDLOG
#include "backends/SpdlogBackend.h"
#else
#include "backends/DefaultBackend.h"
#endif

#include <algorithm>
#include <atomic>
#include <mutex>
#include <utility>

namespace SCE {

// Static member initialization
std::unique_ptr<ILoggerBackend> Logger::backend_;

// Mutex for thread-safe backend initialization
static std::mutex backend_mutex;

// The backend `initialize()` and a first use make: the standard error, no file.
static std::unique_ptr<ILoggerBackend> makeDefaultBackend() {
#ifdef SCE_USE_SPDLOG
    return std::make_unique<SpdlogBackend>();
#else
    return std::make_unique<DefaultBackend>();
#endif
}

void Logger::setBackend(std::unique_ptr<ILoggerBackend> backend) {
    {
        std::lock_guard<std::mutex> lock(backend_mutex);
        backend_ = std::move(backend);
    }
    installLogSink(&sink());
}

void Logger::initialize() {
    {
        std::lock_guard<std::mutex> lock(backend_mutex);
        if (!backend_) {
            backend_ = makeDefaultBackend();
        }
    }
    installLogSink(&sink());
}

void Logger::initialize([[maybe_unused]] const std::string &logDir, [[maybe_unused]] bool logToFile) {
    {
        std::lock_guard<std::mutex> lock(backend_mutex);
        if (!backend_) {
#ifdef SCE_USE_SPDLOG
            backend_ = std::make_unique<SpdlogBackend>(logDir, logToFile);
#else
            // DefaultBackend doesn't support file logging
            backend_ = std::make_unique<DefaultBackend>();
#endif
        }
    }
    installLogSink(&sink());
}

void Logger::setLevel(LogLevel level) {
    ensureBackend();
    backend_->setLevel(level);
    installLogSink(&sink());
}

bool Logger::shouldLog(LogLevel level) {
    ensureBackend();
    return backend_->shouldLog(level);
}

const LogSink &Logger::sink() noexcept {
    // Constant-initialized: two function addresses, no guard, ready before any code
    // runs, which is what installLogSink asks of a sink.
    static constexpr LogSink loggerSink{&Logger::sinkWanted, &Logger::sinkEmit};
    return loggerSink;
}

// The sink is installed from every SCE source file that logs, by the SinkInit object
// common/LogToLogger.h defines in it, and not from a static initializer of this file
// alone: a static library links an object file only when something refers to it, and
// once SCE_LOG_* stopped calling the Logger, nothing in a program that only logs
// through the macros would. The object of a file that logs is linked exactly when its
// code is used, and its SinkInit runs before any function of that file
// ([basic.start.dynamic]). The compare-exchange keeps a sink the program installed
// first: a SinkInit is not the program choosing a sink, only SCE making sure there is
// one.
Logger::SinkInit::SinkInit() noexcept {
    const LogSink *none = nullptr;
    detail::LogSinkSlot::installed.compare_exchange_strong(none, &Logger::sink(), std::memory_order_relaxed);
}

bool Logger::sinkWanted(LogLevel level) noexcept {
    // A backend made on first use can fail to be made; then nothing is wanted.
    try {
        return shouldLog(level);
    } catch (...) {
        return false;
    }
}

void Logger::sinkEmit(LogLevel level, std::string message, const SCE::source_location &where) {
    logAt(level, message, where);
}

void Logger::logAt(LogLevel level, const std::string &message, const SCE::source_location &loc) {
    ensureBackend();
    std::string enhanced_message = extractCleanFunctionName(loc) + "() - " + message;
    backend_->log(level, enhanced_message, loc);
}

void Logger::trace(const std::string &message, const SCE::source_location &loc) {
    logAt(LogLevel::Trace, message, loc);
}

void Logger::debug(const std::string &message, const SCE::source_location &loc) {
    logAt(LogLevel::Debug, message, loc);
}

void Logger::info(const std::string &message, const SCE::source_location &loc) {
    logAt(LogLevel::Info, message, loc);
}

void Logger::warn(const std::string &message, const SCE::source_location &loc) {
    logAt(LogLevel::Warn, message, loc);
}

void Logger::error(const std::string &message, const SCE::source_location &loc) {
    logAt(LogLevel::Error, message, loc);
}

void Logger::flush() {
    ensureBackend();
    backend_->flush();
}

void Logger::startCapture() {
    ensureBackend();
    backend_->startCapture();
}

void Logger::stopCapture() {
    ensureBackend();
    backend_->stopCapture();
}

std::string Logger::getCapturedLogs() {
    ensureBackend();
    return backend_->getCapturedLogs();
}

void Logger::ensureBackend() {
    if (!backend_) {
        // The default backend, made on first use. The sink is left as it is: a direct
        // call such as `Logger::info` is not the program choosing where SCE_LOG_* goes.
        std::lock_guard<std::mutex> lock(backend_mutex);
        if (!backend_) {
            backend_ = makeDefaultBackend();
        }
    }
}

std::string Logger::extractCleanFunctionName(const SCE::source_location &loc) {
    std::string full_name = loc.function_name();

    // `SCE::source_location` is filled from `__builtin_FUNCTION()`, which names
    // the function alone, with no signature to strip. A signature (as a
    // pretty-function spelling gives) is reduced to its qualified name below.
    size_t paren_pos = full_name.find('(');
    if (paren_pos == std::string::npos) {
        return full_name.empty() ? "UnknownFunction" : full_name;
    }

    // Work backwards from the opening parenthesis
    size_t name_end = paren_pos;
    while (name_end > 0 && (std::isspace(full_name[name_end - 1]) || full_name[name_end - 1] == ')')) {
        name_end--;
    }

    // Find the start of the qualified function name
    size_t name_start = 0;
    size_t space_pos = std::string::npos;

    // Find the last space that's not inside template parameters
    int angle_bracket_count = 0;
    int paren_count = 0;
    for (size_t i = 0; i < name_end; i++) {
        char c = full_name[i];
        if (c == '<') {
            angle_bracket_count++;
        } else if (c == '>') {
            angle_bracket_count--;
        } else if (c == '(') {
            paren_count++;
        } else if (c == ')') {
            paren_count--;
        } else if (c == ' ' && angle_bracket_count == 0 && paren_count == 0) {
            space_pos = i;
        }
    }

    if (space_pos != std::string::npos) {
        name_start = space_pos + 1;
    }

    // Extract the qualified function name
    std::string qualified_name = full_name.substr(name_start, name_end - name_start);

    // Clean up any remaining artifacts
    while (!qualified_name.empty() &&
           (std::isspace(qualified_name[0]) || qualified_name[0] == '*' || qualified_name[0] == '&')) {
        qualified_name = qualified_name.substr(1);
    }

    // Remove template parameters if they exist
    std::string result;
    int angle_count = 0;
    for (char c : qualified_name) {
        if (c == '<') {
            angle_count++;
        } else if (c == '>') {
            angle_count--;
        } else if (angle_count == 0) {
            result += c;
        }
    }

    // Remove trailing whitespace
    while (!result.empty() && std::isspace(result.back())) {
        result.pop_back();
    }

    return result.empty() ? "UnknownFunction" : result;
}

}  // namespace SCE
