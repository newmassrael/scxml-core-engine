// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE::QuickJSLimits — the two limits every QuickJS session of this repository is held to
// (docs/adr/0246): how deep its `JSON.parse` reads a text, and how much of the calling
// thread's stack one evaluation may use.
//
// Header-only, because two libraries link QuickJS and neither links the other: the C++
// engine (JSEngine.cpp, PlatformExecutionHelper.cpp) and the JNI bridge of the Kotlin one
// (backends/kotlin/quickjs/src/main/cpp/quickjs_jni.cpp).

#pragma once

#include "common/JsonText.h"
#include "quickjs.h"
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <string_view>

#if defined(__EMSCRIPTEN__)
#include <emscripten/stack.h>
#elif defined(__APPLE__) || defined(__linux__)
#include <pthread.h>
#elif defined(_WIN32)
// The one function asked of Windows, declared as its own header declares it, where a
// pointer-sized integer is `unsigned long` on a 32-bit target: this header brings none of the
// macros `windows.h` defines.
#if defined(_WIN64)
extern "C" __declspec(dllimport) void __stdcall GetCurrentThreadStackLimits(unsigned __int64 *, unsigned __int64 *);
#else
extern "C" __declspec(dllimport) void __stdcall GetCurrentThreadStackLimits(unsigned long *, unsigned long *);
#endif
#endif
#if defined(_MSC_VER) && !defined(__clang__)
#include <intrin.h>
#endif

namespace SCE::QuickJSLimits {

/// The most stack one evaluation may use, wherever it runs: QuickJS's own default.
inline constexpr std::size_t MAX_STACK = 1024 * 1024;

/// What an evaluation may use on a platform that does not say where a thread's stack ends.
inline constexpr std::size_t STACK_WHERE_NONE_IS_KNOWN = 256 * 1024;

/// The most of a stack that is kept from the engine: a thread's guard pages lie at the end of
/// it (a thread of the JVM has some 20 pages it may touch and must not end in), and QuickJS
/// asks how much is left at a call and not in the native functions between two calls.
inline constexpr std::size_t MOST_KEPT = 128 * 1024;

namespace detail {

/// The lowest address of the calling thread's stack; 0 where the platform does not say.
inline std::uintptr_t endOfThreadStack() {
#if defined(__EMSCRIPTEN__)
    return emscripten_stack_get_end();
#elif defined(__APPLE__)
    const pthread_t self = pthread_self();
    return reinterpret_cast<std::uintptr_t>(pthread_get_stackaddr_np(self)) - pthread_get_stacksize_np(self);
#elif defined(__linux__)
    pthread_attr_t attributes;
    if (pthread_getattr_np(pthread_self(), &attributes) != 0) {
        return 0;
    }
    void *lowest = nullptr;
    std::size_t size = 0;
    const bool known = pthread_attr_getstack(&attributes, &lowest, &size) == 0;
    pthread_attr_destroy(&attributes);
    return known ? reinterpret_cast<std::uintptr_t>(lowest) : 0;
#elif defined(_WIN64)
    unsigned __int64 low = 0;
    unsigned __int64 high = 0;
    GetCurrentThreadStackLimits(&low, &high);
    return static_cast<std::uintptr_t>(low);
#elif defined(_WIN32)
    unsigned long low = 0;
    unsigned long high = 0;
    GetCurrentThreadStackLimits(&low, &high);
    return static_cast<std::uintptr_t>(low);
#else
    return 0;
#endif
}

/// The address the caller's frame stands at, as QuickJS itself takes it. Not the address of a
/// local, which a sanitizer may keep on the heap.
inline std::uintptr_t here() {
#if defined(_MSC_VER) && !defined(__clang__)
    return reinterpret_cast<std::uintptr_t>(_AddressOfReturnAddress());
#else
    return reinterpret_cast<std::uintptr_t>(__builtin_frame_address(0));
#endif
}

/// `JSON.parse` as every session has it: the engine's own, @p func_data's one value, asked
/// only for a text that nests no deeper than any runtime reads one.
///
/// A deeper text is a RangeError and not the SyntaxError of a text that is no JSON, because it
/// is JSON: what is refused is how much of it there is, as an engine refuses what is past its
/// resources (docs/adr/0246, D1). ToString of the argument is taken once, here, so an object
/// whose conversion has an effect has it once, and what was judged is what is read.
inline ::JSValue boundedJsonParse(JSContext *ctx, ::JSValue thisValue, int argc, ::JSValue *argv, int /*magic*/,
                                  ::JSValue *func_data) {
    ::JSValue text = JS_ToString(ctx, argc > 0 ? argv[0] : JS_UNDEFINED);
    if (JS_IsException(text)) {
        return text;
    }
    std::size_t length = 0;
    const char *bytes = JS_ToCStringLen(ctx, &length, text);
    if (bytes == nullptr) {
        JS_FreeValue(ctx, text);
        return JS_EXCEPTION;
    }
    const bool tooDeep = JsonText::nestsTooDeep(std::string_view(bytes, length));
    JS_FreeCString(ctx, bytes);
    if (tooDeep) {
        JS_FreeValue(ctx, text);
        return JS_ThrowRangeError(ctx,
                                  "JSON.parse: the text is nested deeper than the %u levels a JSON text is read to",
                                  static_cast<unsigned int>(JsonText::MAX_DEPTH));
    }
    ::JSValue arguments[2] = {text, argc > 1 ? argv[1] : JS_UNDEFINED};
    ::JSValue read = JS_Call(ctx, func_data[0], thisValue, 2, arguments);
    JS_FreeValue(ctx, text);
    return read;
}

}  // namespace detail

/// Hold @p runtime to the stack the calling thread has: at most MAX_STACK of it, and no more
/// than is left between here and its end but for a reserve, of MOST_KEPT or a quarter of what
/// is left where that is less.
///
/// QuickJS compares the address it stands at with one it was given, and with nothing the
/// platform says. Given more than the thread has, a recursion of a script ends the process
/// where the engine would have thrown its RangeError (docs/adr/0246, D3). So it is asked on
/// the thread that evaluates, and again on each entry where that thread may be another.
///
/// The wasm build of this repository compiles that comparison out of QuickJS (`__wasi__`,
/// sce/CMakeLists.txt), so nothing there is held to the allowance.
inline void holdToThreadStack(JSRuntime *runtime) {
    // Asked of the platform once for each thread: a thread's stack does not move.
    thread_local const std::uintptr_t end = detail::endOfThreadStack();
    const std::uintptr_t at = detail::here();
    std::size_t allowance = STACK_WHERE_NONE_IS_KNOWN;
    if (end != 0) {
        const std::size_t left = at > end ? static_cast<std::size_t>(at - end) : 0;
        allowance = std::min(MAX_STACK, left - std::min(MOST_KEPT, left / 4));
    }
    JS_UpdateStackTop(runtime);
    // An allowance of 0 is no limit to QuickJS, and a thread with nothing left has the
    // smallest one.
    JS_SetMaxStackSize(runtime, std::max<std::size_t>(allowance, 1));
}

/// Put the bounded `JSON.parse` in the place of @p ctx's own: whether it was put there.
///
/// Called while the session is made and before any text of its document runs, so the function
/// a script reads, keeps or replaces is this one. The property keeps the attributes the
/// language gives it, and the function its name and its `length`.
[[nodiscard]] inline bool boundJsonParse(JSContext *ctx) {
    ::JSValue global = JS_GetGlobalObject(ctx);
    ::JSValue json = JS_GetPropertyStr(ctx, global, "JSON");
    JS_FreeValue(ctx, global);
    if (!JS_IsObject(json)) {
        JS_FreeValue(ctx, json);
        return false;
    }
    ::JSValue parse = JS_GetPropertyStr(ctx, json, "parse");
    bool bounded = false;
    if (JS_IsFunction(ctx, parse)) {
        ::JSValue wrapper = JS_NewCFunctionData2(ctx, detail::boundedJsonParse, "parse", 2, 0, 1, &parse);
        bounded = !JS_IsException(wrapper) &&
                  JS_DefinePropertyValueStr(ctx, json, "parse", wrapper, JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE) > 0;
    }
    JS_FreeValue(ctx, parse);
    JS_FreeValue(ctx, json);
    return bounded;
}

}  // namespace SCE::QuickJSLimits
