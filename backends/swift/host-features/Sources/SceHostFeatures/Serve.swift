// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import SceRuntime

/// Registers `host` as the invoker of every standard type on `engine`.
///
/// A start is answered with its completion (a failure is a completion whose error is a
/// code) or its refusal, or not at all when the host holds it. The cancel the engine
/// delivers when a state exits or a deadline passes reaches the host too.
public func serve<Policy: StatePolicy>(
    _ host: ReferenceHost, on engine: Engine<Policy>
) throws(HostRegistrationError) {
    for operation in ReferenceHost.types {
        try engine.registerInvoker(operation) { event in
            switch event {
            case .cancel(let cancel):
                host.cancel(cancel.invokeID)
                return nil
            case .start(let start):
                var params: HostParams = [:]
                for (name, values) in start.params {
                    if let first = values.first {
                        params[name] = first
                    }
                }
                // docs/adr/0107, D4, and docs/adr/0150, D6: the invocation's identity, its
                // root's incarnation among it, which a restore starts it again under.
                let invocation = Invocation(
                    sessionID: start.sessionID, id: start.invokeID, start: start.start, incarnation: start.incarnation)
                // docs/adr/0150, D6: a start a restore makes again reaches the host as one.
                let outcome =
                    start.restarted
                    ? host.restart(operation: operation, invocation: invocation, params: params)
                    : host.start(operation: operation, invocation: invocation, params: params)
                switch outcome {
                case .done(let data)?:
                    return .done(data)
                case .refuse(let reason)?:
                    return .refused(reason)
                case .hold?, nil:
                    return nil
                }
            }
        }
    }
}
