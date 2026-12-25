// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

/**
 * @brief How deep a script reads a text, and how deep a value leaves its engine
 *
 * docs/adr/0246. A JSON text is read to 64 containers by every reader of every
 * runtime, and two ways past that bound started in a document: an author's own
 * `JSON.parse` of a text somebody sent, and a value a script nested itself,
 * copied out of the engine by recursion. Each ended the process, so a case here
 * that loses its bound is not a failed assertion but a test program that dies.
 *
 * The engines are named rather than reached through `ScriptEngineProvider`, for
 * the reason `ScriptLanguageSeamTest` gives: the provider is a compile-time
 * choice, so one of them would be compiled by every build and run by none.
 */

#include "common/JsonText.h"
#include "events/EventDispatcherImpl.h"
#include "events/EventSchedulerImpl.h"
#include "events/EventTargetFactoryImpl.h"
#include "runtime/EventRaiserImpl.h"
#include "runtime/StateMachine.h"
#include "scripting/IScriptEngine.h"
#include "scripting/ScriptSource.h"
#include <algorithm>
#include <chrono>
#include <cstdint>
#include <fstream>
#include <gtest/gtest.h>
#include <memory>
#include <nlohmann/json.hpp>
#include <string>
#include <thread>
#include <utility>
#include <variant>
#include <vector>

#ifdef SCE_ENABLE_LUA
#include "scripting/LuaEngine.h"
#endif
#ifdef SCE_ENABLE_QUICKJS
#include "scripting/JSEngine.h"
#include "scripting/QuickJSLimits.h"
#if defined(__linux__) || defined(__APPLE__)
#include <pthread.h>
#endif
#endif

namespace {

#ifdef SCE_ENABLE_QUICKJS
/// Whether QuickJS asks how much of its stack is left. The wasm build compiles that
/// question out (`__wasi__`, sce/CMakeLists.txt), so a recursion past the stack ends the
/// module there and is no case of this suite (docs/adr/0246, "What is left").
#ifdef __EMSCRIPTEN__
constexpr bool ASKS_ITS_STACK = false;
#else
constexpr bool ASKS_ITS_STACK = true;
#endif
#endif

/// How many containers @p value nests.
std::uint32_t depthOf(const ::ScriptValue &value) {
    std::uint32_t inside = 0;
    if (const auto *array = std::get_if<std::shared_ptr<::ScriptArray>>(&value)) {
        for (const auto &element : (*array)->elements) {
            inside = std::max(inside, depthOf(element));
        }
        return inside + 1;
    }
    if (const auto *object = std::get_if<std::shared_ptr<::ScriptObject>>(&value)) {
        for (const auto &member : (*object)->properties) {
            inside = std::max(inside, depthOf(member.second));
        }
        return inside + 1;
    }
    return 0;
}

/// A session of @p engine for one case, ended with it.
class Session {
public:
    Session(SCE::IScriptEngine &engine, std::string id) : engine_(engine), id_(std::move(id)) {
        EXPECT_TRUE(engine_.createSession(id_, ""));
    }

    ~Session() {
        engine_.destroySession(id_);
    }

    Session(const Session &) = delete;
    Session &operator=(const Session &) = delete;

    SCE::ScriptResult run(const std::string &script) {
        return engine_.executeScript(id_, SCE::ScriptSource::ecmascript(script)).get();
    }

    SCE::ScriptResult value(const std::string &expression) {
        return engine_.evaluateExpression(id_, SCE::ScriptSource::ecmascript(expression)).get();
    }

    SCE::ScriptResult variable(const std::string &name) {
        return engine_.getVariable(id_, name).get();
    }

private:
    SCE::IScriptEngine &engine_;
    std::string id_;
};

/// Whether @p result is the refusal of a value that stays in its engine.
void expectItStays(const SCE::ScriptResult &result, const std::string &what) {
    EXPECT_FALSE(result.isSuccess()) << what << " left the engine";
    EXPECT_NE(result.getErrorMessage().find(SCE::JsonText::valueNestsTooDeep()), std::string::npos)
        << what << " was refused for another reason: " << result.getErrorMessage();
}

// A value leaves the engine at the bound and not one container past it, whether
// arrays or objects nest it, and one that holds itself does not leave at all.
// The session goes on: the value is the engine's still, and what is refused is
// the one evaluation that would have copied it.
void expectAValueLeavesToTheBound(SCE::IScriptEngine &engine, const std::string &prefix) {
    Session session(engine, prefix + "_leaves_to_the_bound");
    ASSERT_TRUE(session
                    .run("var atTheBound = []; var pastIt = [[]]; var objects = {}; var pastObjects = {a: {}};"
                         "for (var i = 1; i < 64; i++) {"
                         "  atTheBound = [atTheBound]; pastIt = [pastIt];"
                         "  objects = {a: objects}; pastObjects = {a: pastObjects};"
                         "}"
                         "var ring = {}; ring.self = ring; 0;")
                    .isSuccess());

    for (const char *deepest : {"atTheBound", "objects"}) {
        const auto evaluated = session.value(deepest);
        ASSERT_TRUE(evaluated.isSuccess()) << deepest << ": " << evaluated.getErrorMessage();
        EXPECT_EQ(depthOf(evaluated.getInternalValue()), SCE::JsonText::MAX_DEPTH) << deepest;
        const auto read = session.variable(deepest);
        ASSERT_TRUE(read.isSuccess()) << deepest << ": " << read.getErrorMessage();
        EXPECT_EQ(depthOf(read.getInternalValue()), SCE::JsonText::MAX_DEPTH) << deepest;
    }
    for (const char *kept : {"pastIt", "pastObjects", "ring"}) {
        expectItStays(session.value(kept), std::string("the value of ") + kept);
        expectItStays(session.variable(kept), std::string("the variable ") + kept);
    }

    const auto after = session.value("ring.self === ring");
    ASSERT_TRUE(after.isSuccess()) << after.getErrorMessage();
    EXPECT_TRUE(after.getValue<bool>()) << "the session lost the value it was refused a copy of";
}

// A script's completion value is nobody's in a document, so a script that ran
// is a success whether or not it can be copied. `a.self = a` completes with an
// object that holds itself, and copying it had no end.
void expectAScriptThatRanIsASuccess(SCE::IScriptEngine &engine, const std::string &prefix) {
    Session session(engine, prefix + "_script_that_ran");
    const auto ran = session.run("var ring = {}; ring.self = ring;");
    ASSERT_TRUE(ran.isSuccess()) << ran.getErrorMessage();
    EXPECT_TRUE(std::holds_alternative<::ScriptUndefined>(ran.getInternalValue()));

    const auto answered = session.run("[1, [2]];");
    ASSERT_TRUE(answered.isSuccess()) << answered.getErrorMessage();
}

// A function the host registered is called with a copy of each argument. One
// that is not copied is refused into the script that made the call, which may
// catch it, and the host is not called.
void expectAHostIsNotCalledWithAValueThatStays(SCE::IScriptEngine &engine, const std::string &prefix) {
    int calls = 0;
    ASSERT_TRUE(engine.registerGlobalFunction("tellTheHost", [&calls](const std::vector<::ScriptValue> &) {
        ++calls;
        return ::ScriptValue(static_cast<int64_t>(1));
    }));
    {
        Session session(engine, prefix + "_host_is_not_called");
        ASSERT_TRUE(session.run("var ring = {}; ring.self = ring; 0;").isSuccess());
        EXPECT_FALSE(session.value("tellTheHost(ring)").isSuccess());
        EXPECT_EQ(calls, 0) << "the host was handed a value its engine kept";
        EXPECT_TRUE(session.value("tellTheHost([1])").isSuccess());
        EXPECT_EQ(calls, 1);
    }
}

// The same refusal where a document meets it: the `<param>` whose value stays
// in the engine is one that could not be read, which is error.execution, and
// the `<script>` before it is no error at all.
//
// The machine is given a dispatcher, since without one every `<send>` is an
// error.execution, whatever its arguments were: a value that left as nothing
// would then reach `refused` too, where it sends `carried` now.
void expectTheDocumentMeetsErrorExecution(SCE::IScriptEngine &engine) {
    auto machine = std::make_shared<SCE::StateMachine>(engine);
    auto scheduler = std::make_shared<SCE::EventSchedulerImpl>(
        [](const SCE::EventDescriptor &event, std::shared_ptr<SCE::IEventTarget> target, const std::string &) -> bool {
            try {
                return target->send(event).get().isSuccess;
            } catch (...) {
                return false;
            }
        });
    auto raiser = std::make_shared<SCE::EventRaiserImpl>();
    raiser->setScheduler(scheduler);
    raiser->setImmediateMode(false);
    machine->setEventRaiser(raiser);
    machine->setEventDispatcher(
        std::make_shared<SCE::EventDispatcherImpl>(scheduler, std::make_shared<SCE::EventTargetFactoryImpl>(raiser)));
    ASSERT_TRUE(machine->loadSCXMLFromString(R"(<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="ecmascript" initial="carrying">
    <datamodel>
        <data id="ring" expr="[1]"/>
        <data id="scriptRan" expr="false"/>
    </datamodel>
    <state id="carrying">
        <onentry>
            <script>ring[0] = ring;</script>
            <assign location="scriptRan" expr="true"/>
            <send event="carried">
                <param name="ring" expr="ring"/>
            </send>
        </onentry>
        <transition event="error.execution" cond="scriptRan" target="refused"/>
        <transition event="*" target="otherwise"/>
    </state>
    <state id="refused"/>
    <state id="otherwise"/>
</scxml>)"));
    ASSERT_TRUE(machine->start());
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(5);
    while (machine->getCurrentState() == "carrying" && std::chrono::steady_clock::now() < deadline) {
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
        raiser->processQueuedEvents();
    }
    EXPECT_EQ(machine->getCurrentState(), "refused");
}

}  // namespace

#ifdef SCE_ENABLE_QUICKJS
TEST(AValueLeavesItsEngineToABound, QuickJsCopiesAValueToTheBound) {
    auto &engine = SCE::JSEngine::instance();
    ASSERT_TRUE(engine.initialize());
    expectAValueLeavesToTheBound(engine, "quickjs");
}

TEST(AValueLeavesItsEngineToABound, QuickJsAnswersAScriptThatRanWithASuccess) {
    auto &engine = SCE::JSEngine::instance();
    ASSERT_TRUE(engine.initialize());
    expectAScriptThatRanIsASuccess(engine, "quickjs");
}

TEST(AValueLeavesItsEngineToABound, QuickJsCallsNoHostWithAValueItKeeps) {
    auto &engine = SCE::JSEngine::instance();
    ASSERT_TRUE(engine.initialize());
    expectAHostIsNotCalledWithAValueThatStays(engine, "quickjs");
}

TEST(AValueLeavesItsEngineToABound, ADocumentOnQuickJsMeetsErrorExecution) {
    auto &engine = SCE::JSEngine::instance();
    ASSERT_TRUE(engine.initialize());
    expectTheDocumentMeetsErrorExecution(engine);
}

// The shared table: what an author's JSON.parse answers by how deep its text
// nests. The Kotlin engines that run the author's ECMAScript read the same one.
TEST(AValueLeavesItsEngineToABound, QuickJsReadsJsonToTheBound) {
    std::ifstream file(SCE_JSON_TEXT_DEPTH_CASES_PATH);
    ASSERT_TRUE(file.is_open()) << "cannot read the shared table at " << SCE_JSON_TEXT_DEPTH_CASES_PATH;
    nlohmann::json table;
    file >> table;
    const auto &cases = table.at("cases");
    ASSERT_GE(cases.size(), 22u) << "the table is not the one this measures";

    auto &engine = SCE::JSEngine::instance();
    ASSERT_TRUE(engine.initialize());
    int number = 0;
    for (const auto &row : cases) {
        if (!ASKS_ITS_STACK && row.value("asksTheStack", false)) {
            continue;
        }
        const auto why = row.at("why").get<std::string>();
        const auto setup = row.at("setup").get<std::string>();
        Session session(engine, "json_text_depth_" + std::to_string(number++));
        if (!setup.empty()) {
            const auto ran = session.run(setup);
            ASSERT_TRUE(ran.isSuccess()) << why << ": " << ran.getErrorMessage();
        }
        const auto answered = session.value(row.at("source").get<std::string>());
        const auto &expect = row.at("expect");
        if (expect.contains("fails")) {
            EXPECT_FALSE(answered.isSuccess()) << why;
            continue;
        }
        ASSERT_TRUE(answered.isSuccess()) << why << ": " << answered.getErrorMessage();
        if (expect.contains("number")) {
            EXPECT_EQ(answered.getValue<double>(), expect.at("number").get<double>()) << why;
        } else if (expect.contains("bool")) {
            EXPECT_EQ(answered.getValue<bool>(), expect.at("bool").get<bool>()) << why;
        } else {
            EXPECT_EQ(answered.getValue<std::string>(), expect.at("string").get<std::string>()) << why;
        }
    }
}

namespace {

/// What a recursion with no end answers on a runtime held to the stack of the
/// thread this runs on: the name of the error it caught, in *@p answer.
void *recurseWithoutEnd(void *answer) {
    JSRuntime *runtime = JS_NewRuntime();
    SCE::QuickJSLimits::holdToThreadStack(runtime);
    JSContext *context = JS_NewContext(runtime);
    const std::string script = "(function () {"
                               "  try { return (function deeper() { return 1 + deeper(); })(); }"
                               "  catch (e) { return e.name; }"
                               "})()";
    ::JSValue value = JS_Eval(context, script.c_str(), script.size(), "<recursion>", JS_EVAL_TYPE_GLOBAL);
    if (const char *text = JS_ToCString(context, value)) {
        *static_cast<std::string *>(answer) = text;
        JS_FreeCString(context, text);
    }
    JS_FreeValue(context, value);
    JS_FreeContext(context);
    JS_FreeRuntime(runtime);
    return nullptr;
}

}  // namespace

// QuickJS allows itself 1 MiB of a stack it does not measure. On a thread of
// 512 KiB, which is what macOS gives a thread nobody sized, a recursion ends the
// process before the engine would have refused it.
TEST(AValueLeavesItsEngineToABound, QuickJsRefusesARecursionPastTheStackItsThreadHas) {
    if constexpr (!ASKS_ITS_STACK) {
        GTEST_SKIP() << "WASM: QuickJS is compiled without the check of its stack";
    }
    std::string answer;
#if defined(__linux__) || defined(__APPLE__)
    pthread_attr_t attributes;
    ASSERT_EQ(pthread_attr_init(&attributes), 0);
    ASSERT_EQ(pthread_attr_setstacksize(&attributes, 512 * 1024), 0);
    pthread_t thread;
    ASSERT_EQ(pthread_create(&thread, &attributes, recurseWithoutEnd, &answer), 0);
    ASSERT_EQ(pthread_join(thread, nullptr), 0);
    pthread_attr_destroy(&attributes);
#else
    // A thread nobody sized, whose whole stack is the engine's allowance on Windows.
    std::thread(recurseWithoutEnd, &answer).join();
#endif
    EXPECT_EQ(answer, "RangeError");
}
#endif

// The Lua engine hands a host no table at all, so the case about a host's
// argument has nothing to refuse there.
#ifdef SCE_ENABLE_LUA
TEST(AValueLeavesItsEngineToABoundOnLuaEngine, LuaCopiesAValueToTheBound) {
    auto &engine = SCE::LuaEngine::instance();
    ASSERT_TRUE(engine.initialize());
    expectAValueLeavesToTheBound(engine, "lua");
}

TEST(AValueLeavesItsEngineToABoundOnLuaEngine, LuaAnswersAScriptThatRanWithASuccess) {
    auto &engine = SCE::LuaEngine::instance();
    ASSERT_TRUE(engine.initialize());
    expectAScriptThatRanIsASuccess(engine, "lua");

    // A chunk this engine is handed in its own language may return a value.
    // Both ways a chunk is run answer for it: the first run, and the one after.
    Session session(engine, "lua_chunk_that_returns");
    const auto chunk = SCE::ScriptSource::lua("ring = {} ring[1] = ring return ring", "ring");
    for (const char *run : {"first", "second"}) {
        const auto ran = engine.executeScript("lua_chunk_that_returns", chunk).get();
        ASSERT_TRUE(ran.isSuccess()) << run << ": " << ran.getErrorMessage();
        EXPECT_TRUE(std::holds_alternative<::ScriptUndefined>(ran.getInternalValue())) << run;
    }
}

TEST(AValueLeavesItsEngineToABoundOnLuaEngine, ADocumentOnLuaMeetsErrorExecution) {
    auto &engine = SCE::LuaEngine::instance();
    ASSERT_TRUE(engine.initialize());
    expectTheDocumentMeetsErrorExecution(engine);
}
#endif
