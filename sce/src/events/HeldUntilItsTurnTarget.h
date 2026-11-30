// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

#pragma once

#include "events/IEventTarget.h"
#include "runtime/EventRaiserImpl.h"

#include <future>
#include <memory>
#include <string>
#include <utility>
#include <vector>

namespace SCE {

/**
 * @brief The target of a delayed send, reached in a turn of the sending session whose
 *        reading is past the moment the send came due (docs/adr/0172, D3)
 *
 * A generated engine keeps a delayed send in its own scheduler until a turn of the
 * session that made it pops it, and a turn pops only what was due at the reading it
 * opened with: a send that comes due while the turn runs is delivered, to whatever
 * target it names, by the next turn (Rust's `Engine::tick_in_turn` and
 * `deliver_routed`). The Interpreter's scheduler releases on threads of its own, at
 * any moment; this decorator, which every entry the sending session arms is wrapped
 * in, hands a release that comes due past the reading of the turn its sender is
 * running to the sender's raiser to hold (`EventRaiserImpl::holdUntilItsTurn`), and
 * reaches `inner` at once otherwise. The sender's next turn delivers what it held
 * (`EventRaiserImpl::openTurnAt`). An entry with no due moment (one armed with no
 * delay) is never held.
 */
class HeldUntilItsTurnTarget : public IEventTarget {
public:
    /**
     * @param inner The target the send reaches
     * @param sender The raiser of the session that made the send, which holds it
     */
    HeldUntilItsTurnTarget(std::shared_ptr<IEventTarget> inner, std::weak_ptr<IEventRaiser> sender)
        : inner_(std::move(inner)), sender_(std::move(sender)) {}

    std::future<SendResult> send(const EventDescriptor &event) override {
        if (event.dueAt) {
            if (const auto raiser = std::dynamic_pointer_cast<EventRaiserImpl>(sender_.lock())) {
                EventRaiserImpl::HeldDelivery held;
                held.name = event.eventName;
                held.data = event.payload();
                held.sendId = event.sendId;
                held.target = event.target;
                held.dueAt = *event.dueAt;
                held.deliver = [inner = inner_, event] { (void)inner->send(event); };
                if (raiser->holdUntilItsTurn(std::move(held))) {
                    std::promise<SendResult> heldResult;
                    heldResult.set_value(SendResult::success(event.sendId));
                    return heldResult.get_future();
                }
            }
        }
        return inner_->send(event);
    }

    std::string getTargetType() const override {
        return inner_->getTargetType();
    }

    bool canHandle(const std::string &targetUri) const override {
        return inner_->canHandle(targetUri);
    }

    std::vector<std::string> validate() const override {
        return inner_->validate();
    }

    std::string getDebugInfo() const override {
        return "HeldUntilItsTurn(" + inner_->getDebugInfo() + ")";
    }

private:
    std::shared_ptr<IEventTarget> inner_;
    std::weak_ptr<IEventRaiser> sender_;
};

}  // namespace SCE
