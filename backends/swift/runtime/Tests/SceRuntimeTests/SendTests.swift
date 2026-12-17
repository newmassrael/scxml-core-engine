// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import Foundation
import Testing

@testable import SceRuntime

// A <send> delay is read as one CSS2 time on every engine (ARCHITECTURE.md,
// "Durations (Single Source of Truth)"). The cases live in
// tests/durations/css2_time.json, read here where they are, so this reader is
// measured against the same table as every other engine's.
@Test func aDelayIsReadAsTheOneCSS2TimeEveryEngineReads() throws {
    let cases = try sharedCases("durations/css2_time.json")
    #expect(cases.count >= 20, "the table lost cases: \(cases.count)")
    for c in cases {
        let name = try #require(c["name"] as? String)
        let text = try #require(c["text"] as? String)
        let got = parseDelayToUs(text)
        if c["us"] is NSNull || c["us"] == nil {
            #expect(got == nil, "\(name): read \(text.debugDescription) as \(got ?? 0) us, the table says it is not a time")
        } else {
            let us = try #require((c["us"] as? NSNumber)?.uint64Value, "\(name)")
            #expect(got == us, "\(name): read \(text.debugDescription) as \(got.map(String.init) ?? "nothing"), the table says \(us)")
        }
    }
}

// A delay below a millisecond is held as its microseconds, and the scheduler's
// clock, which reads microseconds, waits exactly that long; a Duration finer than
// a microsecond waits the next whole one and never none (ARCHITECTURE.md,
// "Durations").
@Test func aDelayIsWaitedToItsMicrosecond() {
    #expect(parseDelayToUs("0.3ms") == 300)
    #expect(delayTicksUs(.microseconds(300)) == 300)
    #expect(delayTicksUs(.microseconds(1500)) == 1500)
    #expect(delayTicksUs(.microseconds(2000)) == 2000)
    #expect(delayTicksUs(.nanoseconds(1)) == 1)
    #expect(delayTicksUs(.nanoseconds(1001)) == 2)
    #expect(delayTicksUs(.zero) == 0)
}

// MeshPeer holds to tests/mesh/mesh_target_cases.json, the table the C++ core's
// SendHelper::isMeshTarget, the build and the other runtimes read too.
@Test func aMeshPeerIsNamedAsTheSharedTableNamesIt() throws {
    let cases = try sharedCases("mesh/mesh_target_cases.json")
    // A floor: an empty table would pass every assertion below.
    #expect(cases.count >= 10, "the table lost cases: \(cases.count)")
    for c in cases {
        let target = try #require(c["target"] as? String)
        let peer = c["peer"] as? String
        #expect(meshPeer(target) == peer, "meshPeer(\(target.debugDescription))")
        #expect(isMeshTarget(target) == (peer != nil), "isMeshTarget(\(target.debugDescription))")
    }
}

// A target that names a session by its id is read by one function in every lane
// (docs/adr/0214, the amendment of 2026-12-09), held here to
// tests/send_target/session_target_cases.json, the table every lane's classifier
// reads. Red if a location is decoded other than as RFC 3986's octets read as
// UTF-8, if a location naming no session is taken for some session, or if a
// written id is decoded.
@Test func aSessionTargetIsReadAsEveryLaneReadsIt() throws {
    let cases = try sharedCases("send_target/session_target_cases.json")
    // A floor: an empty table would pass every assertion below.
    #expect(cases.count >= 20, "the table lost cases: \(cases.count)")
    let kinds: [String: SendTargetKind] = ["self": .selfExternal, "session": .session, "unreachable": .unreachable]
    for c in cases {
        let name = try #require(c["name"] as? String)
        let target = try #require(c["target"] as? String)
        let own = try #require(c["own"] as? String)
        let written = try #require(c["kind"] as? String)
        let kind = try #require(kinds[written], "\(name)")
        let want = SendTarget(kind: kind, id: c["id"] as? String ?? "")
        #expect(classifyTarget(target, ownSessionID: own) == want, "\(name): \(target.debugDescription)")
    }
}

@Test(arguments: [
    ("http://host/x", true), ("https://host/x", true), ("HTTP://host/x", false),
    ("ftp://host/x", false), ("#_parent", false), ("", false), ("undefined", false),
    ("http:/host", false),
])
func aBasicHttpSendPostsOnlyToAnHttpUrl(target: String, want: Bool) {
    #expect(isHTTPURL(target) == want, "\(target.debugDescription)")
}

@Test(arguments: [
    ("", SendTarget(kind: .unreachable)),
    ("undefined", SendTarget(kind: .unreachable)),
    ("!bad", SendTarget(kind: .unsupported)),
    ("#_internal", SendTarget(kind: .internalQueue)),
    ("#_parent", SendTarget(kind: .parent)),
    ("#_scxml_other", SendTarget(kind: .session, id: "other")),
    ("#_scxml_me", SendTarget(kind: .selfExternal)),
    ("#_scxml_", SendTarget(kind: .selfExternal)),
    ("sce://scxml/other", SendTarget(kind: .session, id: "other")),
    ("sce://scxml/me", SendTarget(kind: .selfExternal)),
    ("#_child1", SendTarget(kind: .invocation, id: "child1")),
    ("#peer", SendTarget(kind: .mesh)),
    ("bogus", SendTarget(kind: .unsupported)),
    ("http://host/x", SendTarget(kind: .unsupported)),
])
func aTargetIsRoutedWhereTheTableSaysItGoes(target: String, want: SendTarget) {
    #expect(classifyTarget(target, ownSessionID: "me") == want, "\(target.debugDescription)")
}

@Test func theInvokeTargetsAreTheOnesThatAreNotReserved() {
    #expect(isChildInvokeTarget("#_worker"))
    #expect(!isChildInvokeTarget("#_parent"))
    #expect(!isChildInvokeTarget("#_internal"))
    #expect(!isChildInvokeTarget("#_scxml_abc"))
    #expect(!isChildInvokeTarget("worker"))
    #expect(extractInvokeID("#_worker") == "worker")
    #expect(extractInvokeID("worker") == "worker")
}

@Test func aBasicHttpSendNeedsItsTarget() throws {
    #expect(isSupportedSendType(""))
    #expect(isSupportedSendType(scxmlEventProcessorType))
    #expect(isSupportedSendType(basicHTTPEventProcessorType))
    #expect(!isSupportedSendType("http://example.com/other"))
    #expect(throws: SendArgumentError.self) {
        try validateBasicHTTPSend(sendType: basicHTTPEventProcessorType, target: "", targetExpr: "")
    }
    try validateBasicHTTPSend(sendType: basicHTTPEventProcessorType, target: "http://x", targetExpr: "")
    try validateBasicHTTPSend(sendType: basicHTTPEventProcessorType, target: "", targetExpr: "t")
    try validateBasicHTTPSend(sendType: "", target: "", targetExpr: "")
    #expect(isHTTPTarget("https://x"))
    #expect(!isHTTPTarget("ftp://x"))
    #expect(throws: SendArgumentError.self) { try validateTarget("!no") }
    try validateTarget("#_parent")
}
