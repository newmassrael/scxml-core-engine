// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#include "dispatchers/IEventDispatcher.h"
#include "dispatchers/StdThreadDispatcher.h"
#include "traffic_light_sm.h"
#include "wrappers/AsyncStateMachine.h"
#include <chrono>
#include <future>
#include <iostream>
#include <memory>
#include <thread>
#include <vector>

using namespace SCE::Generated::traffic_light;
using namespace SCE::Dispatchers;
using namespace SCE::Wrappers;

namespace {

using AsyncTrafficLight = AsyncStateMachine<traffic_light, Event>;

const char *nameOf(State state) {
    switch (state) {
    case State::Red:
        return "Red";
    case State::Green:
        return "Green";
    case State::Yellow:
        return "Yellow";
    default:
        return "Unknown";
    }
}

// The state of a machine whose dispatcher runs, asked from another thread.
//
// The thread running the dispatcher's loop drives the machine, so no other thread
// reads it meanwhile: the read is a task of that loop, as an event is. Tasks run in
// the order they were enqueued, so the answer is the state after every event posted
// before the question, and nobody guesses how long those events take.
State askState(AsyncTrafficLight &light) {
    // Held by the task as well, which may still be in set_value() when the answer
    // is already here.
    const auto answer = std::make_shared<std::promise<State>>();
    std::future<State> state = answer->get_future();
    light.getDispatcher()->enqueue([&light, answer]() { answer->set_value(light.getCurrentState()); });
    return state.get();
}

void show(const char *what, State state, State expected) {
    std::cout << "  " << what << ": " << nameOf(state);
    if (state == expected) {
        std::cout << " ✓\n";
    } else {
        std::cout << " (expected " << nameOf(expected) << ")\n";
    }
}

}  // namespace

int main() {
    std::cout << "=== Async Dispatcher Example ===" << "\n\n";

    // Create dispatcher
    auto dispatcher = StdThreadDispatcher::create();
    dispatcher->start();

    std::cout << "✓ Dispatcher started" << "\n\n";

    // Create async state machine wrapper
    AsyncTrafficLight light(dispatcher);
    if (const auto refused = light.initialize()) {
        std::cerr << "The state machine did not start: " << refused->describe() << "\n";
        dispatcher->stop();
        return 1;
    }

    // Read directly: no thread runs the event loop yet, so this one is alone with
    // the machine.
    std::cout << "✓ State machine initialized" << "\n";
    show("Initial state", light.getCurrentState(), State::Red);

    // Start dispatcher event loop in background thread
    std::cout << "\n✓ Starting event loop thread" << "\n\n";
    std::thread eventLoopThread([dispatcher]() { dispatcher->run(); });

    // Post events asynchronously from main thread. From here on the event loop's
    // thread drives the machine, and its state is asked of that thread.
    std::cout << "--- Posting events from main thread ---" << "\n";

    // Event 1: Red -> Green
    std::cout << "[Main] Posting Timer event (Red -> Green)" << "\n";
    light.postEvent(Event::Timer);
    show("Current state", askState(light), State::Green);

    // Event 2: Green -> Yellow
    std::cout << "\n[Main] Posting Timer event (Green -> Yellow)" << "\n";
    light.postEvent(Event::Timer);
    show("Current state", askState(light), State::Yellow);

    // Event 3: Yellow -> Red
    std::cout << "\n[Main] Posting Timer event (Yellow -> Red)" << "\n";
    light.postEvent(Event::Timer);
    show("Current state", askState(light), State::Red);

    // Test multi-threaded event posting
    std::cout << "\n--- Testing multi-threaded event posting ---" << "\n";
    std::cout << "Spawning 3 threads posting events concurrently..." << "\n";

    std::vector<std::thread> threads;
    for (int i = 0; i < 3; ++i) {
        threads.emplace_back([&light, i]() {
            std::this_thread::sleep_for(std::chrono::milliseconds(50 * i));
            std::cout << "  [Thread " << i << "] Posting Timer event" << "\n";
            light.postEvent(Event::Timer);
        });
    }

    for (auto &t : threads) {
        t.join();
    }

    // Every event was posted before this question, so its answer comes after them.
    show("State after all three", askState(light), State::Red);
    std::cout << "\n✓ All events processed" << "\n";

    // Cleanup
    std::cout << "\n--- Cleanup ---" << "\n";
    std::cout << "Stopping dispatcher..." << "\n";
    dispatcher->stop();
    eventLoopThread.join();

    // Read directly again: the thread that drove the machine has been joined.
    // stop() alone would not do, since the loop finishes the task it is in.
    std::cout << "✓ Dispatcher stopped" << "\n";
    show("Final state", light.getCurrentState(), State::Red);
    std::cout << "\n=== Example Complete ===" << "\n";

    return 0;
}
