// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Kotlin QuickJS — JNI bridge for QuickJS ECMAScript engine
//
// Higher-level JNI layer compared to Lua bridge: since QuickJS is value-based
// (not stack-based), we convert between JSValue and JNI types at the boundary.
// Session isolation and W3C SCXML builtins are handled in Kotlin.

#include "quickjs.h"
#include "scripting/QuickJSLimits.h"
#include <jni.h>

#include <climits>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <string>

// ---------------------------------------------------------------------------
// Session handle: wraps JSRuntime + JSContext pair
// One runtime per session for thread safety (parallel test execution).
// ---------------------------------------------------------------------------
struct QJSSession {
    JSRuntime *rt;
    JSContext *ctx;
    int nextRefId;
    std::string lastError;
};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------
// A runtime measures its stack limit from the thread whose stack it was last
// told about, and a session is entered from whichever thread the machine runs
// on — a coroutine-mode machine runs on `Dispatchers.Default`, and the thread
// that built its engine is another. Left at the creating thread's address, the
// limit is judged against a stack elsewhere in memory, and a trivial expression
// fails with "Maximum call stack size exceeded" for no reason the document
// gave. So every entry says which stack it is on: the caller may be a different
// thread each time, and the answer is the same wherever it stands.
//
// And how much of it is left. A thread of the JVM has 1 MiB in all by default,
// of which its Java frames have taken some, so an engine that allowed itself
// 1 MiB from here ran past the end: a script that recursed without end, or a
// `JSON.stringify` of a value nested by a loop, ended the JVM and no
// `error.execution` was raised (docs/adr/0246, D3).
static inline QJSSession *toSession(jlong handle) {
    auto *session = reinterpret_cast<QJSSession *>(handle);
    if (session != nullptr && session->rt != nullptr) {
        SCE::QuickJSLimits::holdToThreadStack(session->rt);
    }
    return session;
}

static inline jlong toHandle(QJSSession *session) {
    return reinterpret_cast<jlong>(session);
}

static std::string jstringToString(JNIEnv *env, jstring jstr) {
    if (!jstr) {
        return "";
    }
    const char *chars = env->GetStringUTFChars(jstr, nullptr);
    std::string result(chars);
    env->ReleaseStringUTFChars(jstr, chars);
    return result;
}

static jstring toJString(JNIEnv *env, const char *str) {
    return str ? env->NewStringUTF(str) : nullptr;
}

// Extract error message from pending exception (clears it)
static std::string getExceptionMessage(JSContext *ctx) {
    JSValue exc = JS_GetException(ctx);
    const char *str = JS_ToCString(ctx, exc);
    std::string msg = str ? str : "unknown error";
    JS_FreeCString(ctx, str);

    // Append stack trace if available
    if (JS_IsObject(exc)) {
        JSValue stack = JS_GetPropertyStr(ctx, exc, "stack");
        if (!JS_IsUndefined(stack)) {
            const char *stackStr = JS_ToCString(ctx, stack);
            if (stackStr && strlen(stackStr) > 0) {
                msg += "\n";
                msg += stackStr;
            }
            JS_FreeCString(ctx, stackStr);
        }
        JS_FreeValue(ctx, stack);
    }

    JS_FreeValue(ctx, exc);
    return msg;
}

// Set global `name` to `value`, which this takes ownership of. Null on
// success; the error message when the global object refuses the write.
//
// A system variable's name is refused (§scxml-5.10: its accessor's setter
// throws, `SYSTEM_VARIABLES_SETUP` in QuickJSScriptEngine.kt), and a refusal
// left as a pending exception would be lost: the write would have done
// nothing and said nothing.
static jstring setGlobalValue(JNIEnv *env, QJSSession *session, const std::string &name, JSValue value) {
    JSValue global = JS_GetGlobalObject(session->ctx);
    // JS_SetPropertyStr takes ownership of the JSValue, and throws on a
    // refused write (JS_PROP_THROW).
    int status = JS_SetPropertyStr(session->ctx, global, name.c_str(), value);
    JS_FreeValue(session->ctx, global);
    if (status < 0) {
        std::string err = getExceptionMessage(session->ctx);
        return toJString(env, err.c_str());
    }
    return nullptr;
}

// JNI package: com.sce.scripting.quickjs.QuickJSNative
#define JNI_METHOD(name) Java_com_sce_scripting_quickjs_QuickJSNative_##name

extern "C" {

// === Context Lifecycle ===

JNIEXPORT jlong JNICALL JNI_METHOD(createContext)(JNIEnv *, jclass) {
    auto *session = new QJSSession();
    session->rt = JS_NewRuntime();
    if (!session->rt) {
        delete session;
        return 0;
    }

    // W3C SCXML tests are lightweight; 32MB memory limit is generous
    JS_SetMemoryLimit(session->rt, 32 * 1024 * 1024);
    SCE::QuickJSLimits::holdToThreadStack(session->rt);

    session->ctx = JS_NewContext(session->rt);
    if (!session->ctx) {
        JS_FreeRuntime(session->rt);
        delete session;
        return 0;
    }

    // Before any script of a document, so the function a document reads, keeps
    // or replaces is the bounded one. A session without it is not created
    // (docs/adr/0096).
    if (!SCE::QuickJSLimits::boundJsonParse(session->ctx)) {
        JS_FreeContext(session->ctx);
        JS_FreeRuntime(session->rt);
        delete session;
        return 0;
    }

    session->nextRefId = 1;
    return toHandle(session);
}

JNIEXPORT void JNICALL JNI_METHOD(destroyContext)(JNIEnv *, jclass, jlong handle) {
    auto *session = toSession(handle);
    if (!session) {
        return;
    }
    if (session->ctx) {
        JS_FreeContext(session->ctx);
    }
    if (session->rt) {
        JS_FreeRuntime(session->rt);
    }
    delete session;
}

// === Script Execution ===

// Execute JS code as script. Returns null on success, error message on failure.
JNIEXPORT jstring JNICALL JNI_METHOD(eval)(JNIEnv *env, jclass, jlong handle, jstring code) {
    auto *session = toSession(handle);
    if (!session) {
        return toJString(env, "error: null context");
    }

    std::string js = jstringToString(env, code);
    JSValue result = JS_Eval(session->ctx, js.c_str(), js.length(), "<eval>", JS_EVAL_TYPE_GLOBAL);

    if (JS_IsException(result)) {
        std::string err = getExceptionMessage(session->ctx);
        return toJString(env, err.c_str());
    }

    JS_FreeValue(session->ctx, result);
    return nullptr;  // success
}

// Evaluate expression and return typed result string.
//
// Encoding protocol:
//   "U"         — undefined
//   "N"         — null
//   "T"         — true
//   "F"         — false
//   "I" + int   — integer (decimal, fits in int64)
//   "D" + float — double (%.17g format, or ECMAScript's `NaN` /
//                 `Infinity` / `-Infinity`, which is what the Kotlin
//                 decoder's `toDoubleOrNull()` accepts)
//   "S" + str   — string (rest of string is the value)
//   "R" + id    — reference (stored in JS __sce_refs[id])
//   null        — error (call getLastError)
JNIEXPORT jstring JNICALL JNI_METHOD(evalExpression)(JNIEnv *env, jclass, jlong handle, jstring code) {
    auto *session = toSession(handle);
    if (!session) {
        return nullptr;
    }

    std::string js = jstringToString(env, code);
    JSValue result = JS_Eval(session->ctx, js.c_str(), js.length(), "<expr>", JS_EVAL_TYPE_GLOBAL);

    if (JS_IsException(result)) {
        session->lastError = getExceptionMessage(session->ctx);
        return nullptr;
    }

    JSContext *ctx = session->ctx;
    std::string encoded;

    if (JS_IsUndefined(result)) {
        encoded = "U";
    } else if (JS_IsNull(result)) {
        encoded = "N";
    } else if (JS_IsBool(result)) {
        encoded = JS_ToBool(ctx, result) ? "T" : "F";
    } else if (JS_IsNumber(result)) {
        int tag = JS_VALUE_GET_TAG(result);
        if (tag == JS_TAG_INT) {
            // 32-bit integer path
            int32_t ival = JS_VALUE_GET_INT(result);
            encoded = "I" + std::to_string(ival);
        } else {
            // Float64 path — check if representable as integer
            double dval;
            JS_ToFloat64(ctx, &dval, result);
            if (!std::isnan(dval) && !std::isinf(dval) && dval == std::floor(dval) && dval >= -9007199254740992.0 &&
                dval <= 9007199254740992.0) {
                encoded = "I" + std::to_string(static_cast<int64_t>(dval));
            } else if (std::isnan(dval)) {
                // §scxml-B-2: the data model is ECMAScript, so a non-finite
                // number is spelled the way ECMAScript spells it. `%.17g`
                // answers `nan` / `inf`, and the Kotlin side parses this field
                // with `String.toDoubleOrNull()`, which accepts `NaN` and
                // `Infinity` and rejects the C spellings — so a value that
                // crossed as `inf` decoded to null and reached the document as
                // `undefined`. Found 2026-08-21 by an `<invoke>`
                // `<param expr="1/0"/>`, which arrived collapsed on this
                // engine while every other channel delivered it.
                encoded = "DNaN";
            } else if (std::isinf(dval)) {
                encoded = dval > 0 ? "DInfinity" : "D-Infinity";
            } else {
                char buf[64];
                snprintf(buf, sizeof(buf), "%.17g", dval);
                encoded = std::string("D") + buf;
            }
        }
    } else if (JS_IsString(result)) {
        const char *str = JS_ToCString(ctx, result);
        encoded = "S";
        if (str) {
            encoded += str;
        }
        JS_FreeCString(ctx, str);
    } else {
        // Object, array, function, BigInt, Symbol → store as reference
        JSValue global = JS_GetGlobalObject(ctx);
        JSValue refs = JS_GetPropertyStr(ctx, global, "__sce_refs");
        if (JS_IsObject(refs)) {
            int refId = session->nextRefId++;
            // JS_SetPropertyUint32 takes ownership of the value
            JS_SetPropertyUint32(ctx, refs, static_cast<uint32_t>(refId), JS_DupValue(ctx, result));
            encoded = "R" + std::to_string(refId);
        } else {
            // Registry missing or corrupted — encode as "undefined"
            session->lastError = "__sce_refs registry is not an object";
            encoded = "U";
        }
        JS_FreeValue(ctx, refs);
        JS_FreeValue(ctx, global);
    }

    JS_FreeValue(ctx, result);
    return env->NewStringUTF(encoded.c_str());
}

// Evaluate condition expression, return boolean directly.
// Returns -1 on error, 0 for false, 1 for true.
JNIEXPORT jint JNICALL JNI_METHOD(evalToBoolean)(JNIEnv *env, jclass, jlong handle, jstring code) {
    auto *session = toSession(handle);
    if (!session) {
        return -1;
    }

    std::string js = jstringToString(env, code);
    JSValue result = JS_Eval(session->ctx, js.c_str(), js.length(), "<cond>", JS_EVAL_TYPE_GLOBAL);

    if (JS_IsException(result)) {
        session->lastError = getExceptionMessage(session->ctx);
        return -1;
    }

    int boolResult = JS_ToBool(session->ctx, result);
    JS_FreeValue(session->ctx, result);
    return boolResult;
}

// === Global Variable Setters ===
//
// Each returns null on success and the error message when the global object
// refuses the write (`setGlobalValue`).

JNIEXPORT jstring JNICALL JNI_METHOD(setGlobalString)(JNIEnv *env, jclass, jlong handle, jstring name, jstring value) {
    auto *session = toSession(handle);
    if (!session) {
        return toJString(env, "error: null context");
    }

    std::string n = jstringToString(env, name);
    std::string v = jstringToString(env, value);
    return setGlobalValue(env, session, n, JS_NewString(session->ctx, v.c_str()));
}

JNIEXPORT jstring JNICALL JNI_METHOD(setGlobalInt)(JNIEnv *env, jclass, jlong handle, jstring name, jlong value) {
    auto *session = toSession(handle);
    if (!session) {
        return toJString(env, "error: null context");
    }

    std::string n = jstringToString(env, name);
    return setGlobalValue(env, session, n, JS_NewInt64(session->ctx, static_cast<int64_t>(value)));
}

JNIEXPORT jstring JNICALL JNI_METHOD(setGlobalDouble)(JNIEnv *env, jclass, jlong handle, jstring name, jdouble value) {
    auto *session = toSession(handle);
    if (!session) {
        return toJString(env, "error: null context");
    }

    std::string n = jstringToString(env, name);
    return setGlobalValue(env, session, n, JS_NewFloat64(session->ctx, value));
}

JNIEXPORT jstring JNICALL JNI_METHOD(setGlobalBoolean)(JNIEnv *env, jclass, jlong handle, jstring name,
                                                       jboolean value) {
    auto *session = toSession(handle);
    if (!session) {
        return toJString(env, "error: null context");
    }

    std::string n = jstringToString(env, name);
    return setGlobalValue(env, session, n, JS_NewBool(session->ctx, value));
}

// Does the global object carry this name?
//
// The adapter used to answer that from a Kotlin-side set of names it
// maintained itself, and the set could only ever list what the adapter had
// been told about. A `<script>` block reaches the engine through `eval` and
// tells the adapter nothing, so a variable a document declared in a script
// was invisible: reading it back through `expr=` raised a ReferenceError the
// adapter invented while the engine held the value all along. Measured
// 2026-08-14 against `tests/ecmascript/ecma262_semantics.json` — three of 58
// cases, every one of them a bare name declared in its setup script.
//
// A property lookup rather than `typeof x !== 'undefined'`: the two differ
// for a variable declared and left undefined, and the question here is
// whether the name EXISTS.
JNIEXPORT jboolean JNICALL JNI_METHOD(hasGlobal)(JNIEnv *env, jclass, jlong handle, jstring name) {
    auto *session = toSession(handle);
    if (!session) {
        return JNI_FALSE;
    }

    std::string n = jstringToString(env, name);

    JSValue global = JS_GetGlobalObject(session->ctx);
    JSAtom atom = JS_NewAtom(session->ctx, n.c_str());
    int has = JS_HasProperty(session->ctx, global, atom);
    JS_FreeAtom(session->ctx, atom);
    JS_FreeValue(session->ctx, global);

    if (has < 0) {
        // A lookup that threw leaves the exception pending, and the next
        // evaluation in this context would report it as its own.
        JS_FreeValue(session->ctx, JS_GetException(session->ctx));
        return JNI_FALSE;
    }
    return has > 0 ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jstring JNICALL JNI_METHOD(setGlobalNull)(JNIEnv *env, jclass, jlong handle, jstring name) {
    auto *session = toSession(handle);
    if (!session) {
        return toJString(env, "error: null context");
    }

    std::string n = jstringToString(env, name);
    return setGlobalValue(env, session, n, JS_NULL);
}

JNIEXPORT jstring JNICALL JNI_METHOD(setGlobalUndefined)(JNIEnv *env, jclass, jlong handle, jstring name) {
    auto *session = toSession(handle);
    if (!session) {
        return toJString(env, "error: null context");
    }

    std::string n = jstringToString(env, name);
    return setGlobalValue(env, session, n, JS_UNDEFINED);
}

// === Error Handling ===

JNIEXPORT jstring JNICALL JNI_METHOD(getLastError)(JNIEnv *env, jclass, jlong handle) {
    auto *session = toSession(handle);
    if (!session) {
        return toJString(env, "null context");
    }

    if (!session->lastError.empty()) {
        jstring msg = toJString(env, session->lastError.c_str());
        session->lastError.clear();
        return msg;
    }
    return nullptr;
}

}  // extern "C"
