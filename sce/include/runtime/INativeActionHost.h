// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

#pragma once

#include "SCXMLTypes.h"
#include "runtime/ActionRealization.h"

#include <memory>
#include <optional>
#include <string>
#include <vector>

namespace SCE {

/**
 * @brief The host a machine's `<sce:action>`s are performed by (§scxml-G-7)
 *
 * A generated machine names its host operations as an interface the host
 * implements, and cannot be constructed without one. The Interpreter loads a
 * document at run time, so it has no interface to generate: the host is this
 * one, and it is told the operation by name with the argument values the
 * document computed.
 *
 * It has to be installed before the machine starts: an `<onentry>` of the
 * initial state performs its actions during `start()`, so a host installed
 * afterwards arrives one action too late. An action nobody performs — no host
 * installed, or `performNativeAction` answering false — is not silently
 * dropped: the machine raises `error.execution`, the rule §scxml-6.4.1 gives
 * an `<invoke>` of a type it does not implement.
 *
 * Arguments are `bool`, integers, reals and strings — what the host reads off
 * an event's typed payload — and `null`, the absent value of an argument the
 * document declares `optional<T>` (docs/adr/0055, step 10): the host is handed
 * `ScriptNull` where a generated host is handed its language's absent optional.
 * An argument that evaluates to anything else (an array, an object,
 * `undefined`) is no value a host operation takes, and raises `error.execution`
 * before the host is called.
 *
 * A child session started by an `<invoke>` is given its own host by this one
 * (`hostForChild`), as a generated parent's host interface answers one for
 * each child that declares `<sce:action>`s.
 *
 * A host also says what it does with the duties of a machine (`realization`,
 * docs/adr/0038): whether the operations a document marks `effect="duty"` are
 * performed or only recorded. A document that states a duty is not started with
 * a host that simulates unless the caller said so by name.
 *
 * And it answers the inputs of a machine (`inputValue`, docs/adr/0172, D4): a
 * value the host holds and the document reads, asked by name once as each turn
 * opens, where a generated machine's host interface has a method per input.
 */
class INativeActionHost {
public:
    virtual ~INativeActionHost() = default;

    /**
     * @brief What this host does with the duties of a machine (docs/adr/0038)
     *
     * An `<sce:action effect="duty">` is an operation the machine's correctness
     * depends on the host performing. The host states in its own type whether it
     * does:
     *
     *  - `Performs`: its `performNativeAction` does what the operation's name
     *    says. This is a statement the host's author makes about the body, in a
     *    line a reviewer can find; SCE cannot read the body, and an empty body
     *    under `Performs` is that author's false statement.
     *  - `Simulates`: it records, drops or fakes the operations, as a test double
     *    does. `StateMachine::start()` refuses a document that states a duty when
     *    the host installed through `setNativeActionHost` simulates; a caller
     *    that means to drive the machine with a double installs it through
     *    `setSimulatedNativeActionHost`.
     *
     * The same two words and the same refusal are the generated hosts' in every
     * backend, so the Interpreter and the generated engines refuse the same
     * hosts. The member has no default: a host that does not say has not decided.
     * A document with no duty takes either answer.
     */
    virtual ActionRealization realization() const = 0;

    /**
     * @brief Perform the host operation `name`
     * @param name The operation, as the document's `<sce:action name>` spells it
     * @param args Each `<sce:arg>`'s value, in document order
     * @return true when the host performed it; false when it provides no such
     *         operation, which raises `error.execution`
     */
    virtual bool performNativeAction(const std::string &name, const std::vector<ScriptValue> &args) = 0;

    /**
     * @brief What the host holds now for the input `name` (docs/adr/0172, D4)
     *
     * An input is a value the host keeps and the machine reads, declared by
     * `<data sce:direction="in">` in a `sce-static` document. A turn asks the
     * host for every input the document declares once, as the turn opens, and
     * every read of the turn sees that answer: an action the turn performs, which
     * may change what the host holds, does not change what the turn reads.
     *
     * An input is a fixed-width integer, `bool` or an enum. The host answers an
     * integer as `int64_t` (a `uint64` past `INT64_MAX` as the text of its
     * digits), a `bool` as `bool`, and an enum value as the name its variant
     * declares. A value outside the input's type is refused where it is read, as
     * the expression that reads it failing, which raises `error.execution`.
     *
     * The default answers none, the answer of a host that holds no such input: an
     * expression that reads it fails, and raises `error.execution`.
     *
     * @param name The input, as the document's `<data id>` names it
     * @return The value, or none
     */
    virtual std::optional<ScriptValue> inputValue(const std::string &name) {
        (void)name;
        return std::nullopt;
    }

    /**
     * @brief The host a child session of an `<invoke>` is built with (§scxml-6.4.1)
     *
     * A child that declares `<sce:action>`s takes its host before it runs: its
     * first `<onentry>` may already perform one. So the machine asks for it each
     * time the invocation starts — when the state is entered, and again when a
     * snapshot restores it — and installs the answer on the child before the
     * child starts, as a generated parent builds its child with the host the
     * operation `actions_for_<invoke>` answers.
     *
     * The default answers none, which leaves the child without a host: an action
     * it performs raises `error.execution`, as it does in a machine nobody
     * installed a host on.
     *
     * @param invokeId The `<invoke>`'s id, the one its `done.invoke` event carries
     * @param document The stem of the document the child was loaded from — the
     *        last path segment of its `src` (or evaluated `srcexpr`) without
     *        extension, which tells the candidates of one `<invoke>` apart — and
     *        empty when the child came inline as `<content>`
     * @return The child's host, or nullptr for none
     */
    virtual std::shared_ptr<INativeActionHost> hostForChild(const std::string &invokeId, const std::string &document) {
        (void)invokeId;
        (void)document;
        return nullptr;
    }
};

}  // namespace SCE
