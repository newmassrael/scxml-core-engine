// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Kotlin Lua — JNI bridge for Lua 5.4 C API
//
// Thin JNI layer exposing Lua state management and script execution.
// Session isolation and ECMAScript transformation are handled in Kotlin.

#include <jni.h>

extern "C" {
#include "lauxlib.h"
#include "lua.h"
#include "lualib.h"
}

#include <cstring>
#include <string>
#include <vector>

// ---------------------------------------------------------------------------
// Helper: Convert jstring to std::string (handles null)
// ---------------------------------------------------------------------------
static std::string jstringToString(JNIEnv *env, jstring jstr) {
    if (!jstr) {
        return "";
    }
    const char *chars = env->GetStringUTFChars(jstr, nullptr);
    std::string result(chars);
    env->ReleaseStringUTFChars(jstr, chars);
    return result;
}

// ---------------------------------------------------------------------------
// Helper: Create jstring from C string (handles null)
// ---------------------------------------------------------------------------
static jstring toJString(JNIEnv *env, const char *str) {
    return str ? env->NewStringUTF(str) : nullptr;
}

// ---------------------------------------------------------------------------
// Helper: Store/retrieve lua_State pointer as Java long
// ---------------------------------------------------------------------------
static inline lua_State *toState(jlong handle) {
    return reinterpret_cast<lua_State *>(handle);
}

static inline jlong toHandle(lua_State *L) {
    return reinterpret_cast<jlong>(L);
}

// ---------------------------------------------------------------------------
// Helper: call the function below `nargs` arguments in protected mode, with no
// results. Null on success; otherwise the error message, popped.
//
// A Lua error raised outside a protected call has nowhere to go but the panic
// handler, which aborts the process: here, the JVM. The shared globals refuse a
// write of a system variable's name with a Lua error (§scxml-5.10,
// `_scxml_bind_system` in `sce/include/scripting/ecma_semantics.lua`), so every
// write that can meet that refusal goes through here.
// ---------------------------------------------------------------------------
static jstring callProtected(JNIEnv *env, lua_State *L, int nargs) {
    if (lua_pcall(L, nargs, 0, 0) == LUA_OK) {
        return nullptr;
    }
    const char *err = lua_tostring(L, -1);
    jstring result = toJString(env, err ? err : "unknown error");
    lua_pop(L, 1);
    return result;
}

// (name, value): the value is at the top, as `lua_setglobal` takes it.
static int setGlobalOf(lua_State *L) {
    lua_setglobal(L, lua_tostring(L, 1));
    return 0;
}

// JNI package: com.sce.scripting.lua.LuaNative
#define JNI_METHOD(name) Java_com_sce_scripting_lua_LuaNative_##name

extern "C" {

// === State Lifecycle ===

JNIEXPORT jlong JNICALL JNI_METHOD(newState)(JNIEnv *, jclass) {
    lua_State *L = luaL_newstate();
    if (L) {
        luaL_openlibs(L);
    }
    return toHandle(L);
}

JNIEXPORT void JNICALL JNI_METHOD(closeState)(JNIEnv *, jclass, jlong handle) {
    lua_State *L = toState(handle);
    if (L) {
        lua_close(L);
    }
}

// === Script Execution ===

JNIEXPORT jstring JNICALL JNI_METHOD(doString)(JNIEnv *env, jclass, jlong handle, jstring code) {
    lua_State *L = toState(handle);
    if (!L) {
        return toJString(env, "error: null state");
    }

    std::string luaCode = jstringToString(env, code);
    int status = luaL_dostring(L, luaCode.c_str());

    if (status != LUA_OK) {
        const char *err = lua_tostring(L, -1);
        jstring result = toJString(env, err ? err : "unknown error");
        lua_pop(L, 1);
        return result;
    }
    return nullptr;  // success
}

JNIEXPORT jint JNICALL JNI_METHOD(loadAndCall)(JNIEnv *env, jclass, jlong handle, jstring code, jint nresults) {
    lua_State *L = toState(handle);
    if (!L) {
        return -1;
    }

    std::string luaCode = jstringToString(env, code);
    int status = luaL_loadstring(L, luaCode.c_str());
    if (status != LUA_OK) {
        return status;
    }

    return lua_pcall(L, 0, nresults, 0);
}

// === Stack Operations ===

JNIEXPORT jint JNICALL JNI_METHOD(getTop)(JNIEnv *, jclass, jlong handle) {
    return lua_gettop(toState(handle));
}

JNIEXPORT void JNICALL JNI_METHOD(setTop)(JNIEnv *, jclass, jlong handle, jint index) {
    lua_settop(toState(handle), index);
}

JNIEXPORT void JNICALL JNI_METHOD(pop)(JNIEnv *, jclass, jlong handle, jint n) {
    lua_pop(toState(handle), n);
}

// Lua answers for no more slots than it was asked for: twenty at a call into it,
// which a value nested a few containers deep outgrows. False where the stack
// cannot hold `n` more, and nothing has been raised.
JNIEXPORT jboolean JNICALL JNI_METHOD(checkStack)(JNIEnv *, jclass, jlong handle, jint n) {
    return lua_checkstack(toState(handle), n) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jint JNICALL JNI_METHOD(type)(JNIEnv *, jclass, jlong handle, jint index) {
    return lua_type(toState(handle), index);
}

// === Push Operations ===

JNIEXPORT void JNICALL JNI_METHOD(pushNil)(JNIEnv *, jclass, jlong handle) {
    lua_pushnil(toState(handle));
}

JNIEXPORT void JNICALL JNI_METHOD(pushBoolean)(JNIEnv *, jclass, jlong handle, jboolean val) {
    lua_pushboolean(toState(handle), val ? 1 : 0);
}

JNIEXPORT void JNICALL JNI_METHOD(pushInteger)(JNIEnv *, jclass, jlong handle, jlong val) {
    lua_pushinteger(toState(handle), static_cast<lua_Integer>(val));
}

JNIEXPORT void JNICALL JNI_METHOD(pushNumber)(JNIEnv *, jclass, jlong handle, jdouble val) {
    lua_pushnumber(toState(handle), static_cast<lua_Number>(val));
}

JNIEXPORT void JNICALL JNI_METHOD(pushString)(JNIEnv *env, jclass, jlong handle, jstring val) {
    lua_State *L = toState(handle);
    std::string s = jstringToString(env, val);
    lua_pushstring(L, s.c_str());
}

JNIEXPORT void JNICALL JNI_METHOD(pushValue)(JNIEnv *, jclass, jlong handle, jint index) {
    lua_pushvalue(toState(handle), index);
}

// === Get Operations ===

JNIEXPORT jboolean JNICALL JNI_METHOD(toBoolean)(JNIEnv *, jclass, jlong handle, jint index) {
    return lua_toboolean(toState(handle), index) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jlong JNICALL JNI_METHOD(toInteger)(JNIEnv *, jclass, jlong handle, jint index) {
    return static_cast<jlong>(lua_tointeger(toState(handle), index));
}

JNIEXPORT jdouble JNICALL JNI_METHOD(toNumber)(JNIEnv *, jclass, jlong handle, jint index) {
    return static_cast<jdouble>(lua_tonumber(toState(handle), index));
}

JNIEXPORT jstring JNICALL JNI_METHOD(toJString)(JNIEnv *env, jclass, jlong handle, jint index) {
    const char *str = lua_tostring(toState(handle), index);
    return toJString(env, str);
}

JNIEXPORT jboolean JNICALL JNI_METHOD(isInteger)(JNIEnv *, jclass, jlong handle, jint index) {
    return lua_isinteger(toState(handle), index) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jboolean JNICALL JNI_METHOD(isNumber)(JNIEnv *, jclass, jlong handle, jint index) {
    return lua_isnumber(toState(handle), index) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jboolean JNICALL JNI_METHOD(isString)(JNIEnv *, jclass, jlong handle, jint index) {
    return lua_isstring(toState(handle), index) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jboolean JNICALL JNI_METHOD(isTable)(JNIEnv *, jclass, jlong handle, jint index) {
    return lua_istable(toState(handle), index) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jboolean JNICALL JNI_METHOD(isNil)(JNIEnv *, jclass, jlong handle, jint index) {
    return lua_isnil(toState(handle), index) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jboolean JNICALL JNI_METHOD(isBoolean)(JNIEnv *, jclass, jlong handle, jint index) {
    return lua_isboolean(toState(handle), index) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jboolean JNICALL JNI_METHOD(isFunction)(JNIEnv *, jclass, jlong handle, jint index) {
    return lua_isfunction(toState(handle), index) ? JNI_TRUE : JNI_FALSE;
}

// === Table Operations ===

JNIEXPORT void JNICALL JNI_METHOD(createTable)(JNIEnv *, jclass, jlong handle, jint narr, jint nrec) {
    lua_createtable(toState(handle), narr, nrec);
}

JNIEXPORT void JNICALL JNI_METHOD(setTable)(JNIEnv *, jclass, jlong handle, jint index) {
    lua_settable(toState(handle), index);
}

JNIEXPORT void JNICALL JNI_METHOD(getTable)(JNIEnv *, jclass, jlong handle, jint index) {
    lua_gettable(toState(handle), index);
}

JNIEXPORT void JNICALL JNI_METHOD(setField)(JNIEnv *env, jclass, jlong handle, jint index, jstring key) {
    std::string k = jstringToString(env, key);
    lua_setfield(toState(handle), index, k.c_str());
}

JNIEXPORT void JNICALL JNI_METHOD(getField)(JNIEnv *env, jclass, jlong handle, jint index, jstring key) {
    std::string k = jstringToString(env, key);
    lua_getfield(toState(handle), index, k.c_str());
}

JNIEXPORT void JNICALL JNI_METHOD(rawSetI)(JNIEnv *, jclass, jlong handle, jint index, jlong n) {
    lua_rawseti(toState(handle), index, static_cast<lua_Integer>(n));
}

JNIEXPORT void JNICALL JNI_METHOD(rawGetI)(JNIEnv *, jclass, jlong handle, jint index, jlong n) {
    lua_rawgeti(toState(handle), index, static_cast<lua_Integer>(n));
}

JNIEXPORT jlong JNICALL JNI_METHOD(rawLen)(JNIEnv *, jclass, jlong handle, jint index) {
    return static_cast<jlong>(lua_rawlen(toState(handle), index));
}

JNIEXPORT jint JNICALL JNI_METHOD(next)(JNIEnv *, jclass, jlong handle, jint index) {
    return lua_next(toState(handle), index);
}

// === Global Variables ===

// Set global `name` to the value at the top of the stack, and pop it. In a
// protected call, so a write the shared globals refuse is returned as its
// message instead of panicking the JVM; the C++ engine's `setDocumentGlobal`
// is the same call.
JNIEXPORT jstring JNICALL JNI_METHOD(setGlobal)(JNIEnv *env, jclass, jlong handle, jstring name) {
    lua_State *L = toState(handle);
    std::string n = jstringToString(env, name);
    lua_pushcfunction(L, setGlobalOf);  // value, set
    lua_insert(L, -2);                  // set, value
    lua_pushstring(L, n.c_str());       // set, value, name
    lua_insert(L, -2);                  // set, name, value
    return callProtected(env, L, 2);
}

// §scxml-5.10: bind the value at the top of the stack as system variable
// `name`, and pop it. Through `_scxml_bind_system`, which binds a read-only
// view and is the one way a system variable is set; the C++ engine's
// `bindSystemVariable` is the same call. If the shared file was never loaded
// the global is nil, and the call fails here rather than binding nothing.
JNIEXPORT jstring JNICALL JNI_METHOD(bindSystemVariable)(JNIEnv *env, jclass, jlong handle, jstring name) {
    lua_State *L = toState(handle);
    std::string n = jstringToString(env, name);
    lua_getglobal(L, "_scxml_bind_system");  // value, bind
    lua_insert(L, -2);                       // bind, value
    lua_pushstring(L, n.c_str());            // bind, value, name
    lua_insert(L, -2);                       // bind, name, value
    return callProtected(env, L, 2);
}

JNIEXPORT jint JNICALL JNI_METHOD(getGlobal)(JNIEnv *env, jclass, jlong handle, jstring name) {
    std::string n = jstringToString(env, name);
    return lua_getglobal(toState(handle), n.c_str());
}

// Every string key of the global table, in one crossing.
//
// The JVM half of `forEachGlobalName` in `sce/src/scripting/LuaEngine.cpp`,
// and it COLLECTS rather than visits for the reason the boundary imposes: a
// callback per global would cross JNI once per name, and the caller wants the
// whole set at once anyway — it compares this reading against the one taken
// when the session was made.
//
// `lua_next` is the only way to enumerate a table and it is fragile in one
// specific way: `lua_tostring` on a NUMBER key rewrites that key in place and
// the traversal then loses its position. So the type is checked BEFORE the key
// is read, which also happens to be the filter this wants — a global whose
// name is not a string is not a name any datamodel can spell.
JNIEXPORT jobjectArray JNICALL JNI_METHOD(globalNames)(JNIEnv *env, jclass, jlong handle) {
    lua_State *L = toState(handle);
    std::vector<std::string> names;

    lua_pushglobaltable(L);
    lua_pushnil(L);
    while (lua_next(L, -2) != 0) {
        if (lua_type(L, -2) == LUA_TSTRING) {
            names.emplace_back(lua_tostring(L, -2));
        }
        lua_pop(L, 1);  // the value; the key stays for the next step
    }
    lua_pop(L, 1);  // the global table

    jclass stringClass = env->FindClass("java/lang/String");
    if (!stringClass) {
        return nullptr;
    }
    jobjectArray out = env->NewObjectArray(static_cast<jsize>(names.size()), stringClass, nullptr);
    if (!out) {
        return nullptr;
    }
    for (jsize i = 0; i < static_cast<jsize>(names.size()); ++i) {
        jstring name = env->NewStringUTF(names[static_cast<size_t>(i)].c_str());
        env->SetObjectArrayElement(out, i, name);
        env->DeleteLocalRef(name);
    }
    return out;
}

// === Error Handling ===

JNIEXPORT jstring JNICALL JNI_METHOD(getError)(JNIEnv *env, jclass, jlong handle) {
    lua_State *L = toState(handle);
    if (lua_gettop(L) > 0 && lua_isstring(L, -1)) {
        const char *err = lua_tostring(L, -1);
        return toJString(env, err);
    }
    return nullptr;
}

// === GC ===

JNIEXPORT void JNICALL JNI_METHOD(gc)(JNIEnv *, jclass, jlong handle) {
    lua_gc(toState(handle), LUA_GCCOLLECT, 0);
}

// === Registry Operations (for Lua callback closures) ===

JNIEXPORT jint JNICALL JNI_METHOD(ref)(JNIEnv *, jclass, jlong handle, jint t) {
    return luaL_ref(toState(handle), t);
}

JNIEXPORT void JNICALL JNI_METHOD(unref)(JNIEnv *, jclass, jlong handle, jint t, jint refVal) {
    luaL_unref(toState(handle), t, refVal);
}

// LUA_REGISTRYINDEX constant for Kotlin side
JNIEXPORT jint JNICALL JNI_METHOD(registryIndex)(JNIEnv *, jclass) {
    return LUA_REGISTRYINDEX;
}

// === Metatable Operations ===

JNIEXPORT jint JNICALL JNI_METHOD(newMetatable)(JNIEnv *env, jclass, jlong handle, jstring name) {
    std::string n = jstringToString(env, name);
    return luaL_newmetatable(toState(handle), n.c_str());
}

JNIEXPORT void JNICALL JNI_METHOD(setMetatable)(JNIEnv *, jclass, jlong handle, jint index) {
    lua_setmetatable(toState(handle), index);
}

JNIEXPORT jboolean JNICALL JNI_METHOD(getMetatable)(JNIEnv *, jclass, jlong handle, jint index) {
    if (lua_getmetatable(toState(handle), index)) {
        lua_pop(toState(handle), 1);
        return JNI_TRUE;
    }
    return JNI_FALSE;
}

// === Lua Type Constants ===

JNIEXPORT jint JNICALL JNI_METHOD(typeNone)(JNIEnv *, jclass) {
    return LUA_TNONE;
}

JNIEXPORT jint JNICALL JNI_METHOD(typeNil)(JNIEnv *, jclass) {
    return LUA_TNIL;
}

JNIEXPORT jint JNICALL JNI_METHOD(typeBoolean)(JNIEnv *, jclass) {
    return LUA_TBOOLEAN;
}

JNIEXPORT jint JNICALL JNI_METHOD(typeNumber)(JNIEnv *, jclass) {
    return LUA_TNUMBER;
}

JNIEXPORT jint JNICALL JNI_METHOD(typeString)(JNIEnv *, jclass) {
    return LUA_TSTRING;
}

JNIEXPORT jint JNICALL JNI_METHOD(typeTable)(JNIEnv *, jclass) {
    return LUA_TTABLE;
}

JNIEXPORT jint JNICALL JNI_METHOD(typeFunction)(JNIEnv *, jclass) {
    return LUA_TFUNCTION;
}

}  // extern "C"
