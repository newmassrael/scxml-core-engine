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

#include "backends/SpdlogBackend.h"
#include "common/StringUtils.h"
#include <cstdlib>
#include <filesystem>
#include <spdlog/sinks/basic_file_sink.h>
#include <spdlog/sinks/stdout_color_sinks.h>

namespace SCE {

namespace {

/// The level of a sink that takes no message: past `off`, which a message can have.
constexpr spdlog::level::level_enum kTakesNothing = spdlog::level::n_levels;

}  // namespace

SpdlogBackend::SpdlogBackend(const std::string &logDir, bool logToFile) {
    if (logDir.empty() && !logToFile) {
        // Default: console only. The console is the standard error: a library's
        // diagnostics belong there, and the host's standard output is its own.
        logger_ = spdlog::stderr_color_mt("SCE");
        logger_->set_pattern("[%H:%M:%S.%e] [%^%l%$] %v");
    } else {
        // Console + file logging
        std::vector<spdlog::sink_ptr> sinks;

        // Console sink, on the standard error as above
        auto console_sink = std::make_shared<spdlog::sinks::stderr_color_sink_mt>();
        console_sink->set_pattern("[%H:%M:%S.%e] [%^%l%$] %v");
        sinks.push_back(console_sink);

        // File sink (if requested)
        if (logToFile && !logDir.empty()) {
            std::filesystem::create_directories(logDir);
            std::filesystem::path logPath = std::filesystem::path(logDir) / "sce.log";

            auto file_sink = std::make_shared<spdlog::sinks::basic_file_sink_mt>(logPath.string(), true);
            file_sink->set_pattern("[%Y-%m-%d %H:%M:%S.%e] [%l] [%t] %v");
            sinks.push_back(file_sink);
        }

        logger_ = std::make_shared<spdlog::logger>("SCE", sinks.begin(), sinks.end());
        spdlog::register_logger(logger_);
    }

    captureSink_ = std::make_shared<CaptureSinkMt>();
    captureSink_->set_level(kTakesNothing);
    logger_->sinks().push_back(captureSink_);

    // Default log level: off for WASM (JavaScript controls it), debug for native
#ifdef __EMSCRIPTEN__
    logger_->set_level(spdlog::level::off);  // WASM: Start silent, JavaScript enables via setSpdlogLevel()
#else
    logger_->set_level(spdlog::level::debug);  // Native: Default debug level
#endif

    // Check SPDLOG_LEVEL environment variable
    const char *env_level = std::getenv("SPDLOG_LEVEL");
    if (env_level) {
        std::string level_str(env_level);
        lowerAsciiInPlace(level_str);

        if (level_str == "trace") {
            logger_->set_level(spdlog::level::trace);
        } else if (level_str == "debug") {
            logger_->set_level(spdlog::level::debug);
        } else if (level_str == "info") {
            logger_->set_level(spdlog::level::info);
        } else if (level_str == "warn" || level_str == "warning") {
            logger_->set_level(spdlog::level::warn);
        } else if (level_str == "err" || level_str == "error") {
            logger_->set_level(spdlog::level::err);
        } else if (level_str == "critical") {
            logger_->set_level(spdlog::level::critical);
        } else if (level_str == "off") {
            logger_->set_level(spdlog::level::off);
        }
    }
}

void SpdlogBackend::log(LogLevel level, const std::string &message, [[maybe_unused]] const SCE::source_location &loc) {
    if (logger_) {
        logger_->log(convertLevel(level), message);
    }
}

void SpdlogBackend::setLevel(LogLevel level) {
    if (logger_) {
        logger_->set_level(convertLevel(level));
    }
}

bool SpdlogBackend::shouldLog(LogLevel level) const {
    if (!logger_) {
        return false;
    }
    // During capture, allow debug+ messages so SCE_LOG_DEBUG macros generate output
    if (capturing_ && convertLevel(level) >= spdlog::level::debug) {
        return true;
    }
    return logger_->should_log(convertLevel(level));
}

void SpdlogBackend::flush() {
    if (logger_) {
        logger_->flush();
    }
}

void SpdlogBackend::startCapture() {
    if (!logger_) {
        return;
    }

    std::lock_guard<std::mutex> lock(captureMutex_);
    endCapture();

    // A new capture holds nothing of the one before. The pattern is stated each time, since a
    // program may give one to every sink of every logger (`spdlog::set_pattern`).
    captureSink_->clearBuffer();
    captureSink_->set_pattern("[%H:%M:%S.%e] [%l] %v");
    captureSink_->set_level(spdlog::level::debug);

    // Save the current logger level and lower it to debug so that
    // debug messages pass through the logger to reach the capture sink.
    // The other sinks get their level set to the original level first, so
    // console/file output remains unchanged.
    preCaptureLevel_ = logger_->level();
    if (preCaptureLevel_ > spdlog::level::debug) {
        for (const auto &sink : logger_->sinks()) {
            if (sink != captureSink_) {
                sink->set_level(preCaptureLevel_);
            }
        }
        logger_->set_level(spdlog::level::debug);
    }
    capturing_ = true;
}

void SpdlogBackend::stopCapture() {
    if (!logger_) {
        return;
    }
    std::lock_guard<std::mutex> lock(captureMutex_);
    endCapture();
}

void SpdlogBackend::endCapture() {
    if (!capturing_) {
        return;
    }
    capturing_ = false;
    captureSink_->set_level(kTakesNothing);

    // Restore original logger level and reset sink levels to trace (default)
    logger_->set_level(preCaptureLevel_);
    for (const auto &sink : logger_->sinks()) {
        if (sink != captureSink_) {
            sink->set_level(spdlog::level::trace);
        }
    }
}

std::string SpdlogBackend::getCapturedLogs() {
    return captureSink_ ? captureSink_->takeBuffer() : std::string{};
}

spdlog::level::level_enum SpdlogBackend::convertLevel(LogLevel level) const {
    switch (level) {
    case LogLevel::Trace:
        return spdlog::level::trace;
    case LogLevel::Debug:
        return spdlog::level::debug;
    case LogLevel::Info:
        return spdlog::level::info;
    case LogLevel::Warn:
        return spdlog::level::warn;
    case LogLevel::Error:
        return spdlog::level::err;
    case LogLevel::Critical:
        return spdlog::level::critical;
    case LogLevel::Off:
        return spdlog::level::off;
    default:
        return spdlog::level::debug;
    }
}

}  // namespace SCE
