// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The attempts made to send one envelope, which travel with it from the
// router to a transport that queues it and back with it when the transport
// hands it back unsent (docs/adr/0181, D12; the Rust router's `Attempts`,
// backends/rust/mesh/src/outbound/gate.rs). A transport that answers a send at
// once keeps nothing of them; one that takes the envelope into a queue of its
// own (the client of the `https` binding, mesh/transports/HttpsClient.h) keeps
// them with it, so that the router counts the failure of a later hand-back on
// from them toward SCE_MESH.md section 16.7 row 3 rather than as a first one.

#ifndef SCE_CPP_MESH_RETRY_ATTEMPTS_H
#define SCE_CPP_MESH_RETRY_ATTEMPTS_H

#include <chrono>
#include <cstdint>
#include <optional>

namespace SCE::Mesh {

struct RetryAttempts {
    /// The sends of the envelope made and failed before the one it goes with:
    /// 0 for its first.
    std::uint32_t made = 0;
    /// The wait the router chose before the last of them was sent again, from
    /// which the next grows; none while no wait was chosen.
    std::optional<std::chrono::milliseconds> last_backoff;

    bool operator==(const RetryAttempts &other) const {
        return made == other.made && last_backoff == other.last_backoff;
    }

    bool operator!=(const RetryAttempts &other) const {
        return !(*this == other);
    }
};

}  // namespace SCE::Mesh

#endif  // SCE_CPP_MESH_RETRY_ATTEMPTS_H
