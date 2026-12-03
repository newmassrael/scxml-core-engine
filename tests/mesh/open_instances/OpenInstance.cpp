// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The C++ instance of the cross-language test of an instance of an open
// machine (docs/adr/0181, step 7): the router generated for `phone` from
// tests/mesh/open_instances/deploy_<authenticator>.yaml, as the instance `a1`,
// on the libcurl adapter, running the scenario the Rust instance of
// backends/rust/mesh/examples/https_open_instances_cross_language.rs runs,
// against the server that program starts. One source, compiled against the
// router each deployment generates; with SCE_OPEN_INSTANCE_SIGNS for `key`,
// whose requests are signed by the host's crypto.
//
//   open_instance <origin> <token>
//
// `origin` is `http://127.0.0.1:<port>`, where the test's server listens, and
// `token` the one it takes under `bearer`. The deployment names the server
// `http://localhost/api`; the instance carries each exchange to `origin`
// with the `Host` that url names, as a name resolved to that port would be
// carried, so what the client signed (`@target-uri`) is what the server reads.
//
// It prints each event its machine was raised, a line each:
// `raise <event> <data>`. It exits 0 once the scenario ended, 1 when the
// router did not start or a step of the scenario took longer than kStep, and
// 2 on a usage error.

#include "phone_transport.h"

#include "MeshTestUtils.h"
#include "mesh/transports/HttpsClient.h"
#include "mesh/transports/https/CurlHttpsTransport.h"
#if defined(SCE_OPEN_INSTANCE_SIGNS)
#include "host/SodiumCoseCrypto.h"
#endif

#include <chrono>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <mutex>
#include <optional>
#include <string>
#include <utility>
#include <vector>

namespace {

using SCE::Test::Mesh::ReceivedEvent;
using SCE::Test::Mesh::TestSenderEngine;
namespace Https = SCE::Mesh::Https;
using Router = SCE::Generated::phone::TransportRouter<TestSenderEngine>;

/// Where the deployment names the server, before the binding's path, and the
/// `Host` it names.
constexpr const char *kDeployedOrigin = "http://localhost";
constexpr const char *kDeployedHost = "localhost";

/// The instance's id.
constexpr const char *kInstance = "a1";

/// The longest one step of the scenario may take.
constexpr std::chrono::seconds kStep{30};

/// The port the deployment's server is reached through: an exchange to
/// kDeployedOrigin is carried to `origin` instead, under the `Host` the
/// deployment names.
class ToServer final : public SCE::Mesh::HttpsTransport {
public:
    ToServer(SCE::Mesh::HttpsTransport &carrier, std::string origin) : carrier_(carrier), origin_(std::move(origin)) {}

    SCE::Mesh::HttpsExchange exchange(const SCE::Mesh::HttpsRequest &request) override {
        const std::size_t deployed = std::strlen(kDeployedOrigin);
        if (request.url.compare(0, deployed, kDeployedOrigin) != 0) {
            return SCE::Mesh::HttpsExchange::failed(SCE::Mesh::HttpsExchange::Failure::Other,
                                                    "not the deployed server: " + request.url);
        }
        SCE::Mesh::HttpsRequest carried = request;
        carried.url = origin_ + request.url.substr(deployed);
        carried.headers.emplace_back("Host", kDeployedHost);
        return carrier_.exchange(carried);
    }

private:
    SCE::Mesh::HttpsTransport &carrier_;
    std::string origin_;
};

/// The credentials of the instance: the server's token, the installation
/// secret the client drew, kept in memory, and the seed of its key. Each run
/// has a server of its own, which pins the first secret or key it is shown.
class Kept final : public Https::Credentials {
public:
    explicit Kept(std::string token) : token_(std::move(token)) {}

    std::optional<std::string> bearerToken(const Https::CredentialFor &) override {
        return token_;
    }

    std::optional<Https::InstallSecret> loadInstallSecret(const Https::CredentialFor &) override {
        std::lock_guard<std::mutex> lock(mutex_);
        return secret_;
    }

    bool storeInstallSecret(const Https::CredentialFor &, const Https::InstallSecret &secret) override {
        std::lock_guard<std::mutex> lock(mutex_);
        secret_ = secret;
        return true;
    }

    std::optional<Https::Signatures::Bytes> requestKeySeed(const Https::CredentialFor &) override {
        return Https::Signatures::Bytes(32, static_cast<std::uint8_t>(0x43));
    }

private:
    const std::string token_;
    std::mutex mutex_;
    std::optional<Https::InstallSecret> secret_;
};

/// An answer to `service.request.look`.
bool isAnswer(const ReceivedEvent &event) {
    return event.type == "service.response.look";
}

/// The unknown outcome of a request whose incarnation ended (SCE_MESH.md
/// section 16.7 row 20).
bool isUnknown(const ReceivedEvent &event) {
    return event.type == "error.communication" && event.data.find("outcomeUnknown") != std::string::npos;
}

/// How many of `events` `of` holds of.
std::size_t count(const std::vector<ReceivedEvent> &events, bool (*of)(const ReceivedEvent &)) {
    std::size_t counted = 0;
    for (const ReceivedEvent &event : events) {
        if (of(event)) {
            ++counted;
        }
    }
    return counted;
}

/// What the instance waits for after a request: at least `least` events `of`
/// holds of.
auto atLeast(std::size_t least, bool (*of)(const ReceivedEvent &)) {
    return [least, of](const std::vector<ReceivedEvent> &events) { return count(events, of) >= least; };
}

/// Send `event` to the server and wait for `until`; the step's name when it
/// was refused or took longer than kStep, empty when it ended.
template <typename Until> std::string step(TestSenderEngine &sender, const char *event, Until until, const char *what) {
    if (!sender.mesh_send_cb_("#cloud", event, "", "", "")) {
        return std::string(event) + " refused by the router";
    }
    if (!sender.received_.wait_for(until, kStep)) {
        return what;
    }
    return {};
}

}  // namespace

int main(int argc, char **argv) {
    if (argc != 3) {
        std::fputs("usage: open_instance <origin> <token>\n", stderr);
        return 2;
    }
    SCE::Mesh::CurlHttpsTransport curl;
    ToServer transport(curl, argv[1]);
    Kept credentials(argv[2]);
#if defined(SCE_OPEN_INSTANCE_SIGNS)
    SCE::StandardHost::SodiumCoseCrypto crypto;
    Https::ClientHost host(&transport, &credentials, &crypto);
#else
    Https::ClientHost host(&transport, &credentials);
#endif
    host.instance = std::string(kInstance);
    TestSenderEngine sender;
    Router router({&sender}, host);
    if (!router.init()) {
        std::fputs("the router of the instance did not start\n", stderr);
        return 1;
    }
    std::string missed = step(sender, "service.request.look", atLeast(1, isAnswer), "the first answer");
    if (missed.empty()) {
        missed = step(sender, "service.request.wait", atLeast(1, isUnknown),
                      "the unknown outcome of the request left waiting");
    }
    if (missed.empty()) {
        missed = step(sender, "service.request.look", atLeast(2, isAnswer), "the answer under the next incarnation");
    }
    router.shutdown();
    {
        std::lock_guard<std::mutex> lock(sender.received_.m);
        for (const ReceivedEvent &event : sender.received_.events) {
            std::printf("raise %s %s\n", event.type.c_str(), event.data.c_str());
        }
    }
    std::fflush(stdout);
    if (!missed.empty()) {
        std::fprintf(stderr, "waited too long for %s\n", missed.c_str());
        return 1;
    }
    return 0;
}
