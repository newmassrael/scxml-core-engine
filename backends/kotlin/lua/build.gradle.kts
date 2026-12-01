plugins {
    alias(libs.plugins.kotlin.jvm)
}

group = "com.sce"
version = "1.0.0"

dependencies {
    implementation(project(":sce-kotlin-runtime"))
    implementation(libs.kotlinx.coroutines.core)

    testImplementation(kotlin("test"))
    testImplementation(libs.junit.jupiter)
}

// ---------------------------------------------------------------------------
// Native Library Build (Lua 5.4 + JNI bridge)
//
// Two-step process using separate tasks to satisfy configuration cache:
//   1. cmakeConfigure: runs cmake to generate build files
//   2. buildNativeLib: runs cmake --build to compile
// ---------------------------------------------------------------------------

// The record of every upstream source and the module that reads it
// (docs/adr/0176): the native build takes Lua's tree from them, so they, not
// a source path, are the inputs that name it.
val thirdPartyRecord = rootProject.file("third_party/dependencies.json")
val thirdPartyModule = rootProject.file("cmake/SCEThirdParty.cmake")
// Read at configuration time and carried as a plain string, so no Gradle
// project object leaks into task state — the same rule the codegen binary
// resolution follows for the configuration cache.
val rootProjectDirPath: String = rootProject.projectDir.absolutePath
val nativeSrcDir = file("src/main/cpp")
val nativeBuildDir = layout.buildDirectory.dir("native")
val nativeLibDir = layout.buildDirectory.dir("native/lib")

// The JNI headers of this module's Java toolchain JDK, the one that loads
// the library; the script says why CMake is not asked to find a JDK.
apply(from = rootProject.file("gradle/sce-jni-headers.gradle.kts"))
val sceJniIncludeDirs: Provider<List<String>> by extra
val sceJniJdkVersion: Provider<String> by extra

val cmakeConfigure by tasks.registering(Exec::class) {
    group = "native"
    description = "Configure CMake for Lua JNI library"

    val buildDir = nativeBuildDir.get().asFile
    val libDir = nativeLibDir.get().asFile

    // Resolved here, after the script set the toolchain, and held as plain
    // strings. The JDK is an input: another toolchain JDK means other
    // headers, so the configure reruns instead of keeping a cache that
    // names the old ones.
    val jniIncludeDirs = sceJniIncludeDirs.get()
    inputs.property("jniIncludeDirs", jniIncludeDirs)
    inputs.property("jniJdkVersion", sceJniJdkVersion.get())
    inputs.dir(nativeSrcDir).withPropertyName("jniSources")
    inputs.file(thirdPartyRecord).withPropertyName("thirdPartyRecord")
    inputs.file(thirdPartyModule).withPropertyName("thirdPartyModule")
    outputs.file(nativeBuildDir.map { it.file("CMakeCache.txt") })

    // A configure starts from no cache. One left by another compiler (a
    // build machine's slot is configured by local and by remote-execution
    // compilers in turn) is not reused: CMake deletes it itself and reruns
    // without the -D options below, and failed for want of the source
    // path it then passed (2026-10-21).
    doFirst {
        buildDir.resolve("CMakeCache.txt").delete()
        buildDir.resolve("CMakeFiles").deleteRecursively()
        buildDir.mkdirs()
        libDir.mkdirs()
    }

    workingDir(buildDir)
    commandLine("cmake",
        nativeSrcDir.absolutePath,
        // The repository root, so the native build can reach
        // `cmake/SCEThirdParty.cmake`, the one place that knows where Lua's
        // tree is, and `cmake/SCEBuildLowering.cmake` — the one place that
        // knows how to build and name sce-build's lowering staticlib. Passed
        // rather than walked up to from the CMake file: a relative
        // `../../../../..` is a second copy of this directory's depth, and
        // moving the module would move only one of them.
        "-DSCE_REPO_ROOT=${rootProjectDirPath}",
        "-DCMAKE_LIBRARY_OUTPUT_DIRECTORY=${libDir.absolutePath}",
        "-DCMAKE_BUILD_TYPE=Release",
        "-DSCE_JNI_INCLUDE_DIRS=${jniIncludeDirs.joinToString(";")}")

    onlyIf {
        File("/usr/bin/cmake").exists()
                || System.getenv("PATH")?.split(File.pathSeparator)
                    ?.any { File(it, "cmake").exists() } == true
    }
}

val buildNativeLib by tasks.registering(Exec::class) {
    group = "native"
    description = "Build Lua 5.4 JNI shared library"
    dependsOn(cmakeConfigure)

    // The configure's cache, so a reconfigure that changed it (another
    // JDK's headers) rebuilds the library rather than answering UP-TO-DATE.
    inputs.files(cmakeConfigure).withPropertyName("cmakeCache")
    // Lua's tree is the one the record names by its hash, a committed copy
    // held to that release (docs/adr/0176, D6).
    inputs.file(thirdPartyRecord).withPropertyName("thirdPartyRecord")
    inputs.dir(nativeSrcDir).withPropertyName("jniSources")
    outputs.dir(nativeLibDir).withPropertyName("nativeLib")

    workingDir(nativeBuildDir)
    commandLine("cmake", "--build", ".", "--parallel")

    onlyIf {
        File("/usr/bin/cmake").exists()
                || System.getenv("PATH")?.split(File.pathSeparator)
                    ?.any { File(it, "cmake").exists() } == true
    }
}

// W3C SCXML B.2: Copy canonical json_builtins.lua to resources (Single Source of Truth)
// Shared with C++ (CMake-generated header) and Rust (include_str!) — see ARCHITECTURE.md
val copyJsonBuiltins by tasks.registering(Copy::class) {
    from(rootProject.file("sce/include/scripting/json_builtins.lua"))
    into(layout.buildDirectory.dir("resources/main/scripting"))
}

// W3C SCXML B.2: the ECMAScript operators Lua does not share. Copied from
// the same shared source rather than reimplemented in Kotlin, so `==` and
// `+` cannot mean one thing here and another in the C++ or Rust engine.
val copyEcmaSemantics by tasks.registering(Copy::class) {
    from(rootProject.file("sce/include/scripting/ecma_semantics.lua"))
    into(layout.buildDirectory.dir("resources/main/scripting"))
}

tasks.named("processResources") {
    dependsOn(buildNativeLib, copyJsonBuiltins, copyEcmaSemantics)
}

// Add native lib directory to java.library.path for tests
tasks.test {
    useJUnitPlatform()
    val libDir = nativeLibDir.get().asFile
    systemProperty("java.library.path", libDir.absolutePath)
    dependsOn(buildNativeLib)
}

kotlin {
    jvmToolchain(17)
    compilerOptions {
        allWarningsAsErrors.set(true)
    }
}
