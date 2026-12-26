// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The causal route's rule, called through the functions generated from the
// standard Mesh documents when the library is built (sce/CMakeLists.txt, the
// tree `mesh-cpp`). Every core generates the same documents,
// so the rule is one implementation on every core rather than a C++ copy the
// others were held to (docs/adr/0085, section 3.2, "One rule on every core").
//
// What remains here is the conversion between the runtime's CausalEntry and
// CausalKnown and the records the documents declare. The bound of a vector is
// the documents' own: a generated list is held to its declared bound on every
// backend, so a raise or a cut past it is the rule's failure, passed on here.

#include "mesh/CausalRules.h"

#include "causal_admit.h"
#include "causal_cut.h"
#include "causal_lacks.h"
#include "causal_partner.h"
#include "causal_raise.h"

#include <utility>

namespace SCE::Mesh {

namespace {

namespace gen = ::SCE::Generated;
using GenEntry = gen::CausalEntry::CausalEntryPayload;
using GenKnown = gen::CausalKnown::CausalKnownPayload;
using GenId = gen::EnvelopeId::EnvelopeIdPayload;
using ::SCE::Forge::AlgorithmResult;
using ::SCE::Forge::Span;

GenEntry toGenerated(const CausalEntry &entry) {
    GenEntry g;
    g.hi = entry.hi;
    g.lo = entry.lo;
    g.seq = entry.seq;
    return g;
}

std::vector<GenEntry> toGenerated(Span<const CausalEntry> vector) {
    std::vector<GenEntry> out;
    out.reserve(vector.size());
    for (const auto &entry : vector) {
        out.push_back(toGenerated(entry));
    }
    return out;
}

std::vector<GenKnown> toGenerated(Span<const CausalKnown> known) {
    std::vector<GenKnown> out;
    out.reserve(known.size());
    for (const auto &mark : known) {
        GenKnown g;
        g.holderHi = mark.holderHi;
        g.holderLo = mark.holderLo;
        g.hi = mark.hi;
        g.lo = mark.lo;
        g.seq = mark.seq;
        out.push_back(g);
    }
    return out;
}

/// The identity of the replica `entry` names, as the rules hold one.
GenId idOf(const CausalEntry &entry) {
    GenId g;
    g.hi = entry.hi;
    g.lo = entry.lo;
    return g;
}

/// What a rule that answers a vector answered, as the runtime holds it: the
/// vector, or the rule's failure (a vector past the bound of a view is its
/// `CapacityExceeded`). `Vector` is the list of the bound the rule states.
template <typename Vector> AlgorithmResult<std::vector<CausalEntry>> entries(const AlgorithmResult<Vector> &answered) {
    if (!answered.ok()) {
        return AlgorithmResult<std::vector<CausalEntry>>::failure(answered.error());
    }
    const auto &vector = answered.value();
    std::vector<CausalEntry> out;
    out.reserve(vector.size());
    for (const auto &g : vector) {
        CausalEntry entry;
        entry.hi = g.hi;
        entry.lo = g.lo;
        entry.seq = g.seq;
        out.push_back(entry);
    }
    return AlgorithmResult<std::vector<CausalEntry>>::success(std::move(out));
}

}  // namespace

AlgorithmResult<CausalAdmission> causalAdmit(Span<const CausalEntry> delivered, const CausalEntry &dot,
                                             Span<const CausalEntry> context) {
    const auto admitted =
        gen::CausalAdmit::causal_admit(toGenerated(delivered), toGenerated(dot), toGenerated(context));
    if (!admitted.ok()) {
        return AlgorithmResult<CausalAdmission>::failure(admitted.error());
    }
    // The runtime's enum declares the document's values over its carrier, as
    // PatternKind mirrors pattern_kind.scxml, so the conversion is the number.
    return AlgorithmResult<CausalAdmission>::success(
        static_cast<CausalAdmission>(gen::CausalAdmission::to_underlying(admitted.value())));
}

AlgorithmResult<std::vector<CausalEntry>> causalRaise(Span<const CausalEntry> vector, Span<const CausalEntry> other) {
    return entries(gen::CausalRaise::causal_raise(toGenerated(vector), toGenerated(other)));
}

bool causalLacks(Span<const CausalEntry> vector, const CausalEntry &dot) {
    return gen::CausalLacks::causal_lacks(toGenerated(vector), toGenerated(dot));
}

AlgorithmResult<std::vector<CausalEntry>> causalCut(std::uint32_t members, Span<const CausalKnown> known) {
    return entries(gen::CausalCut::causal_cut(members, toGenerated(known)));
}

std::optional<CausalEntry> causalPartner(Span<const CausalEntry> members, const CausalEntry &own,
                                         const CausalEntry &last) {
    std::vector<GenId> ids;
    ids.reserve(members.size());
    for (const auto &member : members) {
        ids.push_back(idOf(member));
    }
    const auto chosen = gen::CausalPartner::causal_partner(ids, idOf(own), idOf(last));
    if (chosen.empty()) {
        return std::nullopt;
    }
    CausalEntry partner;
    partner.hi = chosen[0].hi;
    partner.lo = chosen[0].lo;
    return partner;
}

}  // namespace SCE::Mesh
