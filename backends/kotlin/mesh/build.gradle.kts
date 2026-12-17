// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// SCE Mesh for Kotlin hosts — the Kotlin twin of backends/rust/mesh
// (`sce-rust-mesh`): the standard Mesh documents generated from
// `sce:std/mesh` (src/commonMain/kotlin/generated/, the declared tree
// tools/codegen/trees/mesh-kotlin.toml, which this module's build writes before
// it compiles and a release carries: gradle/sce-generated-trees.gradle.kts,
// docs/adr/0097), and the router core that applies them. Transport-free: bytes and the clock come
// from the host (SCE_MESH.md §mesh-6.4).

import java.io.File

plugins {
    alias(libs.plugins.kotlin.multiplatform)
    `maven-publish`
}

group = "com.sce"
version = "1.0.0"

extra["sceTrees"] = listOf("mesh-kotlin")
apply(from = rootProject.file("gradle/sce-generated-trees.gradle.kts"))

// The Rust server machine the cross-language loopback test dials
// (backends/rust/mesh/examples/wss_peer.rs): the Rust core decodes what this
// module's core encodes and the other way round, over one real socket.
//
// Built by cargo at every run, whenever cargo is on PATH: the example's sources
// are the crate's and, through the crate's build script, the standard
// documents, the templates and the generator (docs/adr/0097), which cargo
// watches and Gradle is not told. The check for cargo on PATH is inlined in `onlyIf`
// because a script-level function is something the configuration cache
// refuses to serialise. Without cargo the task is skipped and the test fails
// on the missing binary — a skip would be a cross-language claim nobody made.
val wssPeerTargetDir: String = System.getenv("CARGO_TARGET_DIR") ?: rootProject.file("target").absolutePath
val wssPeer = File(wssPeerTargetDir, "debug/examples/wss_peer")
val buildWssPeer by tasks.registering(Exec::class) {
    workingDir = rootProject.projectDir
    commandLine("cargo", "build", "-p", "sce-rust-mesh", "--features", "wss", "--example", "wss_peer")
    outputs.file(wssPeer)
    outputs.upToDateWhen { false }
    onlyIf {
        val path = System.getenv("PATH") ?: return@onlyIf false
        path.split(File.pathSeparator).any { File(it, "cargo").let { c -> c.exists() && c.canExecute() } }
    }
}

kotlin {
    jvmToolchain(17)
    jvm()
    compilerOptions {
        allWarningsAsErrors.set(true)
    }

    sourceSets {
        val commonMain by getting {
            dependencies {
                // The generated rules and codec call into the forge runtime;
                // the router core meets the engine through the runtime's
                // host-processor surface.
                implementation(project(":sce-forge-runtime-kotlin"))
                implementation(project(":sce-kotlin-runtime"))
            }
        }
        val commonTest by getting {
            dependencies {
                implementation(kotlin("test"))
            }
        }
        // The WebSocket binding's client (SCE_MESH.md §mesh-18): OkHttp is a
        // JVM library, so the adapter is JVM code while the core stays common.
        val jvmMain by getting {
            dependencies {
                implementation(libs.okhttp)
            }
        }
        val jvmTest by getting {
            dependencies {
                implementation(libs.okhttp.mockwebserver)
            }
        }
    }
}

tasks.named<Test>("jvmTest") {
    dependsOn(buildWssPeer)
    systemProperty("sce.mesh.wssPeer", wssPeer.absolutePath)
    // The shared tables under tests/ are named from the repository root.
    systemProperty("sce.repo.root", rootProject.projectDir.absolutePath)
}
