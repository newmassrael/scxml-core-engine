// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

#include "BasicHttpFixtureListener.h"

#include "BasicHttpTestEndpoint.h"
#include "common/TestUtils.h"
#include "core/LogMacros.h"
#include "runtime/IEventRaiser.h"
#include <utility>

#ifndef __EMSCRIPTEN__
#include "W3CHttpTestServer.h"
#endif

namespace SCE {
namespace W3C {

BasicHttpFixtureListener::BasicHttpFixtureListener() {
#ifndef __EMSCRIPTEN__
    server_ = std::make_unique<W3CHttpTestServer>(basicHttpInProcessPort(), basicHttpTestPath());
    server_->startOrThrow();
    SCE_LOG_INFO("BasicHttpFixtureListener: listening at {}", server_->accessUri());
#endif
}

// Out of line, where W3CHttpTestServer is complete; its destructor stops it.
BasicHttpFixtureListener::~BasicHttpFixtureListener() = default;

std::string BasicHttpFixtureListener::accessUri() const {
#ifndef __EMSCRIPTEN__
    return server_->accessUri();
#else
    return basicHttpTestAccessUri();
#endif
}

void BasicHttpFixtureListener::deliverTo(std::shared_ptr<IEventRaiser> raiser) {
#ifndef __EMSCRIPTEN__
    server_->setEventCallback([queue = std::move(raiser)](const std::string &eventName, const std::string &eventData) {
        SCE_LOG_INFO("BasicHttpFixtureListener: raising '{}', made of a BasicHTTP POST, on the external queue",
                     eventName);
        queue->raiseExternalEvent(eventName, eventData);
    });
#else
    (void)raiser;
#endif
}

std::optional<std::string> BasicHttpFixtureListener::whyThisBuildServesNone() {
    if (SCE::Test::Utils::isThreadSanitizerBuild()) {
        return std::string("the listener's threads and getaddrinfo are incompatible with ThreadSanitizer");
    }
    return std::nullopt;
}

}  // namespace W3C
}  // namespace SCE
