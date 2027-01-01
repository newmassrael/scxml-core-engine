// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What a replay gives the child sessions of the machine it drives (docs/adr/0254): the book of the
// hosts its host answers for its children, and the routers it gives them for their sends to Mesh
// peers (SCE_MESH.md, "Child Sessions in Mesh"; docs/adr/0043). The C++ half of the Rust replay's
// `ChildHosts` and `child_mesh::Children`.

#pragma once

#include <cstddef>
#include <deque>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include <nlohmann/json.hpp>

#include "common/ForwardedEvent.h"
#include "static/StaticExecutionEngine.h"

namespace SCE::Scenario {

/// A probe that watches nothing. A caller that measures a machine gives a replay a type of its own
/// (docs/adr/0254, D3): a `MachineScope` stands while the machine runs, a `HostScope` while its host
/// writes down what it was asked, and `afterStep` is told each step that has run.
struct NoProbe {
    struct MachineScope {};

    struct HostScope {};

    void afterStep(const std::string &) {}
};

/// The child hosts a machine's host was asked for, in the order asked, and what each child asked of
/// its host. A child owns nothing of the host it was given, the machine's host does, so each host is
/// opened here and writes into the book the replay reads. The children are kept in a deque, whose
/// elements stay put, because a host holds a reference to its own.
class ChildHostBook {
public:
    class Child {
    public:
        Child(std::string invoke, int start, std::string candidate)
            : invoke_(std::move(invoke)), start_(start), candidate_(std::move(candidate)) {}

        /// The child asked its host for `action`, with `args` in the order the document gives them.
        void call(const std::string &action, nlohmann::json args = nlohmann::json::array()) {
            calls_.push_back({{"action", action}, {"args", std::move(args)}});
        }

    private:
        friend class ChildHostBook;
        std::string invoke_;
        int start_;
        std::string candidate_;
        nlohmann::json calls_ = nlohmann::json::array();
        std::size_t taken_ = 0;
        bool announced_ = false;
    };

    /// The machine's host was asked for the host of a child its `invoke` started: `candidate` is the
    /// stem of the document when the invoke names one of several, and empty for a child written inline.
    Child &open(const std::string &invoke, const std::string &candidate = "") {
        int start = 1;
        for (const auto &child : children_) {
            if (child.invoke_ == invoke) {
                ++start;
            }
        }
        return children_.emplace_back(invoke, start, candidate);
    }

    /// The children asked for or called since this was last called, oldest asked first, each as a
    /// scenario's `child_hosts` writes it: the invoke, the start of that invoke, the candidate's
    /// document stem where the invoke names one, and the calls made in this step alone. A child asked
    /// for earlier that called nothing since has no entry.
    nlohmann::json take() {
        nlohmann::json fresh = nlohmann::json::array();
        for (auto &child : children_) {
            nlohmann::json calls = nlohmann::json::array();
            for (; child.taken_ < child.calls_.size(); ++child.taken_) {
                calls.push_back(child.calls_[child.taken_]);
            }
            if (child.announced_ && calls.empty()) {
                continue;
            }
            child.announced_ = true;
            nlohmann::json entry = {{"invoke", child.invoke_}, {"start", child.start_}};
            if (!child.candidate_.empty()) {
                entry["candidate"] = child.candidate_;
            }
            entry["host_calls"] = std::move(calls);
            fresh.push_back(std::move(entry));
        }
        return fresh;
    }

private:
    std::deque<Child> children_;
};

/// The routers a replay gives the child sessions of the machine it drives. A child that sends to a
/// Mesh peer is given a router of its own by its parent, which asks the factory its host registered;
/// a replay is the host, so it registers one (`factory()`) whose routers write down what each child
/// sent, told by the path of invoke ids that started it and how many children that path had started,
/// and hold what a step's `invoke` delivers to the child until its parent applies it. A router answers
/// for the child's own children in turn, so a grandchild is told by `<invoke>/<invoke>`.
template <typename Probe = NoProbe> class ChildRouters {
public:
    /// Children whose sends are written into `sent`, beside the machine's own.
    explicit ChildRouters(std::shared_ptr<nlohmann::json> sent) : book_(std::make_shared<Book>()) {
        book_->sent = std::move(sent);
    }

    /// The factory a replay registers on the machine: every child is given a router, whichever invoke
    /// starts it and from whatever document.
    ::SCE::Static::ChildMeshRouters factory() const {
        return [book = book_](const std::string &invokeId, const std::string &) { return start(book, invokeId); };
    }

    /// Run `registration`, the registration of this factory on a machine a restore handed the replay,
    /// as the asks for the routers of the sessions that restore resumed (docs/adr/0045): each is the
    /// session its path was running when the machine was saved, so its sends keep the start they were
    /// told by, and what a step delivers to the path reaches it.
    template <typename Registration> void resuming(Registration registration) {
        book_->resuming = true;
        registration();
        book_->resuming = false;
    }

    /// Hand `event`, with `data` as its `_event.data`, to the running child of `path`, as its parent
    /// would be handed it: the parent applies it the next time it drives the child. False when no child
    /// of `path` is running, which a step that names one fails on.
    bool deliver(const std::string &path, const std::string &event, const std::string &data) const {
        const auto running = book_->running.find(path);
        if (running == book_->running.end()) {
            return false;
        }
        running->second->push_back(::SCE::Common::ForwardedEvent{event, data, std::nullopt, "", "", "external", ""});
        return true;
    }

private:
    /// What a child's router holds for it until its parent applies it.
    using Inbox = std::shared_ptr<std::vector<::SCE::Common::ForwardedEvent>>;

    /// The list every send is written into, the starts of each path, and the inbox of the session each
    /// path is running.
    struct Book {
        std::shared_ptr<nlohmann::json> sent;
        std::map<std::string, int> starts;
        std::map<std::string, Inbox> running;
        bool resuming = false;
    };

    /// The router of one start of one child.
    class Recording : public ::SCE::Static::IChildMeshRouter {
    public:
        Recording(std::shared_ptr<Book> book, std::string path, int number, Inbox inbox)
            : book_(std::move(book)), path_(std::move(path)), number_(number), inbox_(std::move(inbox)) {}

        /// Written down as the machine's own sends are, with the child's path and start; the peer is
        /// not there, so nothing answers.
        bool send(const std::string &target, const std::string &eventName, const std::string &data, const std::string &,
                  const std::string &) override {
            [[maybe_unused]] const typename Probe::HostScope recording{};
            nlohmann::json entry = {{"target", target}, {"event", eventName}};
            if (!data.empty()) {
                entry["data"] = nlohmann::json::parse(data);
            }
            entry["invoke"] = path_;
            entry["start"] = number_;
            book_->sent->push_back(std::move(entry));
            return true;
        }

        std::vector<::SCE::Common::ForwardedEvent> takeCalls() override {
            return std::exchange(*inbox_, {});
        }

        /// The path is no longer running this session: a step that names it fails until the path starts
        /// a child again.
        void detach() override {
            const auto running = book_->running.find(path_);
            if (running != book_->running.end() && running->second == inbox_) {
                book_->running.erase(running);
            }
        }

        std::shared_ptr<::SCE::Static::IChildMeshRouter> childRouter(const std::string &invokeId,
                                                                     const std::string &) override {
            return start(book_, path_ + "/" + invokeId);
        }

    private:
        std::shared_ptr<Book> book_;
        std::string path_;
        int number_;
        Inbox inbox_;
    };

    /// A router for `path`: a new start of it, or, while `resuming`, the session it is running given a
    /// router again. Either way it is now the session the path is running.
    static std::shared_ptr<::SCE::Static::IChildMeshRouter> start(const std::shared_ptr<Book> &book,
                                                                  const std::string &path) {
        [[maybe_unused]] const typename Probe::HostScope recording{};
        auto inbox = std::make_shared<std::vector<::SCE::Common::ForwardedEvent>>();
        const bool resumed = book->resuming && book->running.count(path) != 0;
        int &starts = book->starts[path];
        if (!resumed) {
            ++starts;
        }
        book->running[path] = inbox;
        return std::make_shared<Recording>(book, path, starts, std::move(inbox));
    }

    std::shared_ptr<Book> book_;
};

}  // namespace SCE::Scenario
