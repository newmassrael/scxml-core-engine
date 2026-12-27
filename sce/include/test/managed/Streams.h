// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The standard streams of a program a test manager started (docs/adr/0247, D11): the
// protocol has the two for itself, and whatever else of the process prints or reads
// does neither to the manager. The Rust sibling is `managed/streams.rs` of the Rust
// runtime.

#ifndef SCE_CPP_TEST_MANAGED_STREAMS_H
#define SCE_CPP_TEST_MANAGED_STREAMS_H

#include <cstddef>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <utility>

// Whether the standard streams of a process are descriptors it can move. A module of
// Emscripten has calls of these names, and no process beside it to start it.
#if (defined(__unix__) || defined(__APPLE__)) && !defined(__EMSCRIPTEN__)
#define SCE_TEST_STREAMS_MOVE 1
#include <array>
#include <cerrno>
#include <csignal>
#include <system_error>

#include <fcntl.h>
#include <pthread.h>
#include <unistd.h>
#else
#define SCE_TEST_STREAMS_MOVE 0
#endif

namespace SCE::Test::Managed {

/// A line was not read. The exception's text is why, for a person.
class NotRead : public std::runtime_error {
public:
    using std::runtime_error::runtime_error;
};

/// A line was not written, so the manager is gone. The exception's text is why, for a
/// person.
class NotWritten : public std::runtime_error {
public:
    using std::runtime_error::runtime_error;
};

/// What the test manager writes. One thread reads it at a time.
class Input {
public:
    virtual ~Input() = default;

    /// The next line, its line feed with it; without one where the input ended in it,
    /// and empty where it had ended. It waits for the line, and throws NotRead where the
    /// input fails.
    virtual std::string line() = 0;

    /// Reads what else is written, to the end of the input or its failure, and keeps
    /// none of it.
    virtual void drain() = 0;
};

/// What the test manager reads. One thread writes it at a time.
class Output {
public:
    virtual ~Output() = default;

    /// Writes @p line, which has its line feed, whole; it waits for the manager to read,
    /// and throws NotWritten where the output fails.
    virtual void write(const std::string &line) = 0;
};

/// The two streams of an exchange. The input is shared with the thread that listens to
/// it, which nothing but the end of the input ends.
struct Streams {
    std::shared_ptr<Input> input;
    std::unique_ptr<Output> output;
};

#if SCE_TEST_STREAMS_MOVE

namespace detail {

/// The words of the system for the error the last call of it left.
inline std::string lastError() {
    return std::generic_category().message(errno);
}

/// A descriptor this process owns.
class Descriptor {
public:
    explicit Descriptor(int number) : number_(number) {}

    ~Descriptor() {
        if (number_ != -1) {
            ::close(number_);
        }
    }

    Descriptor(Descriptor &&other) noexcept : number_(std::exchange(other.number_, -1)) {}

    Descriptor &operator=(Descriptor &&) = delete;

    int number() const {
        return number_;
    }

private:
    int number_;
};

/// The answer of @p call, made again where a signal interrupted it.
template <typename Call> auto uninterrupted(Call &&call) -> decltype(call()) {
    while (true) {
        const auto answer = call();
        if (answer != -1 || errno != EINTR) {
            return answer;
        }
    }
}

/// The input of the protocol, on a descriptor.
class DescriptorInput final : public Input {
public:
    explicit DescriptorInput(Descriptor from) : from_(std::move(from)) {}

    std::string line() override {
        std::string line;
        while (true) {
            const std::size_t feed = held_.find('\n');
            if (feed != std::string::npos) {
                line.append(held_, 0, feed + 1);
                held_.erase(0, feed + 1);
                return line;
            }
            line += std::exchange(held_, std::string());
            if (!more()) {
                return line;
            }
        }
    }

    void drain() override {
        try {
            do {
                held_.clear();
            } while (more());
        } catch (const NotRead &) {
            // Nobody asked for what else there is.
        }
    }

private:
    /// Reads what is there into held_, and waits where nothing is; whether the input
    /// goes on.
    bool more() {
        std::array<char, 4096> read;
        const ssize_t count = uninterrupted([this, &read] { return ::read(from_.number(), read.data(), read.size()); });
        if (count == -1) {
            throw NotRead(lastError());
        }
        held_.append(read.data(), static_cast<std::size_t>(count));
        return count != 0;
    }

    Descriptor from_;
    /// What was read and not yet handed on.
    std::string held_;
};

/// Keeps SIGPIPE from this thread while it stands. A write to a manager that is gone
/// raises the signal in the thread that writes, and its default ends the process, whose
/// adapter then closes nothing. The disposition is the process's, which an adapter may
/// have set and a process it starts inherits, so it is left as it is.
class NoBrokenPipe {
public:
    NoBrokenPipe() {
        sigemptyset(&pipe_);
        sigaddset(&pipe_, SIGPIPE);
        sigset_t pending;
        sigpending(&pending);
        before_ = sigismember(&pending, SIGPIPE) == 1;
        pthread_sigmask(SIG_BLOCK, &pipe_, &mask_);
    }

    /// Takes the signal a write raised, which waits for this thread, before the thread
    /// may be sent it again.
    ~NoBrokenPipe() {
        sigset_t pending;
        sigpending(&pending);
        if (!before_ && sigismember(&pending, SIGPIPE) == 1) {
            int taken = 0;
            sigwait(&pipe_, &taken);
        }
        pthread_sigmask(SIG_SETMASK, &mask_, nullptr);
    }

    NoBrokenPipe(const NoBrokenPipe &) = delete;
    NoBrokenPipe &operator=(const NoBrokenPipe &) = delete;

private:
    sigset_t pipe_;
    sigset_t mask_;
    /// One waited before this stood, which is somebody else's.
    bool before_ = false;
};

/// The output of the protocol, on a descriptor.
class DescriptorOutput final : public Output {
public:
    explicit DescriptorOutput(Descriptor to) : to_(std::move(to)) {}

    void write(const std::string &line) override {
        const NoBrokenPipe kept;
        std::size_t written = 0;
        while (written < line.size()) {
            const ssize_t count =
                uninterrupted([&] { return ::write(to_.number(), line.data() + written, line.size() - written); });
            if (count == -1) {
                throw NotWritten(lastError());
            }
            written += static_cast<std::size_t>(count);
        }
    }

private:
    Descriptor to_;
};

/// The descriptor @p number that a call answered, or std::runtime_error with why it
/// answered none.
inline Descriptor opened(int number) {
    if (number == -1) {
        throw std::runtime_error(lastError());
    }
    return Descriptor(number);
}

/// Has the standard descriptor @p standard name what @p at names, for this process and
/// for each it starts.
inline void point(int standard, int at) {
    if (uninterrupted([standard, at] { return ::dup2(at, standard); }) == -1) {
        throw std::runtime_error(lastError());
    }
}

}  // namespace detail

#endif  // SCE_TEST_STREAMS_MOVE

/// Takes the standard input and the standard output of the process for the protocol, on
/// descriptors no process it starts inherits, and leaves it a standard input that is at
/// its end and its standard error for a standard output. Throws std::runtime_error
/// where the system does not do it.
///
/// None where this runtime has no way to move them, which is every system without POSIX
/// descriptors. They are not taken as they are there: whatever a system adapter prints
/// would stand among the frames, and whatever reads the standard input would take the
/// manager's `stop`.
inline std::optional<Streams> takeStandardStreams() {
#if SCE_TEST_STREAMS_MOVE
    // Past the three standard ones, so that neither takes the place of one that is
    // closed.
    detail::Descriptor input = detail::opened(::fcntl(STDIN_FILENO, F_DUPFD_CLOEXEC, STDERR_FILENO + 1));
    detail::Descriptor output = detail::opened(::fcntl(STDOUT_FILENO, F_DUPFD_CLOEXEC, STDERR_FILENO + 1));
    const detail::Descriptor nothing =
        detail::opened(detail::uninterrupted([] { return ::open("/dev/null", O_RDONLY | O_CLOEXEC); }));
    detail::point(STDIN_FILENO, nothing.number());
    detail::point(STDOUT_FILENO, STDERR_FILENO);
    return Streams{std::make_shared<detail::DescriptorInput>(std::move(input)),
                   std::make_unique<detail::DescriptorOutput>(std::move(output))};
#else
    return std::nullopt;
#endif
}

}  // namespace SCE::Test::Managed

#endif  // SCE_CPP_TEST_MANAGED_STREAMS_H
