// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

#pragma once

#include <memory>
#include <optional>
#include <string>

namespace SCE {
class IEventRaiser;

namespace W3C {

class W3CHttpTestServer;

/**
 * @brief The BasicHTTP listener a fixture the conformance registry runs under
 * its `http` harness posts to, for as long as this object lives
 *
 * Natively an in-process W3CHttpTestServer, bound to the port
 * `SCE_W3C_HTTP_PORT` names or one the kernel assigns, and stopped when this
 * is destroyed. Under WASM the host's (w3c/wasm_polyfill.js starts it before
 * main()), which answers each POST with the event it made, and the engine's
 * HttpEventTarget raises that event.
 *
 * Either way the event a POST makes is in the sending session's external
 * queue before the `<send>` that posted it returns: the in-process listener
 * raises it before it answers, the host's answer carries it, and the sender
 * waits for the answer (ActionExecutorImpl reads the result of every send it
 * dispatches). So a run that posts is the same run each time it is run, which
 * the interactive suite's replays rely on as much as the W3C runner's verdicts.
 *
 * The one listener of every runner of the W3C fixtures: the W3C runner
 * (W3CTestRunner::runInterpreterFixture) and the interactive suite
 * (ComprehensiveInteractiveTest) each start one per fixture through this.
 */
class BasicHttpFixtureListener {
public:
    /**
     * @brief Start the listener
     *
     * @throws std::runtime_error naming the address when the in-process
     *         listener cannot bind or start
     */
    BasicHttpFixtureListener();
    ~BasicHttpFixtureListener();

    BasicHttpFixtureListener(const BasicHttpFixtureListener &) = delete;
    BasicHttpFixtureListener &operator=(const BasicHttpFixtureListener &) = delete;

    /**
     * @brief The location the machine it serves publishes as its BasicHTTP
     * processor's (StateMachine::setBasicHttpAccessUri), which the fixtures
     * address their sends through
     */
    std::string accessUri() const;

    /**
     * @brief Raise each event the listener makes of a POST on `raiser`'s
     * external queue
     *
     * An event that arrives over BasicHTTP is an external one (test 510 takes
     * an internal event raised after the send first). Under WASM the host's
     * answer is raised by HttpEventTarget, and nothing is installed here.
     */
    void deliverTo(std::shared_ptr<IEventRaiser> raiser);

    /**
     * @brief Why this build runs no BasicHTTP fixture, or nothing when it runs them
     *
     * Under ThreadSanitizer the listener's threads and getaddrinfo cannot run.
     */
    static std::optional<std::string> whyThisBuildServesNone();

private:
#ifndef __EMSCRIPTEN__
    std::unique_ptr<W3CHttpTestServer> server_;
#endif
};

}  // namespace W3C
}  // namespace SCE
