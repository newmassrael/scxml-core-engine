// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The step server a world simulation (backends/rust/world) hosts a generated Kotlin
// machine with: one JVM process that wraps one machine on a manual clock and speaks a
// line-delimited JSON protocol on stdin and stdout (see com/sce/world/StepServer.kt and
// the module documentation of `sce_rust_world::external`).
//
// A MODULE OF ITS OWN rather than a source set of `:sce-kotlin-tests`. That module
// compiles every generated integration machine and forge helper (about 190 directories);
// a world test needs one machine, and the JVM it starts is
// paid for once per actor per test, so what it loads is what it waits for. The machines
// compiled here are the generated ones of that module's tree, written by the same actions
// (see `selectHostedMachines` below).
//
// A copy of the standard shared record list may be a device that holds the list through the
// peer core (ADR 0079): the server then runs the core beside the machine, through the Kotlin
// binding of its C ABI, and loads the core's shared library from the path the world gives.
//
// Built with `./gradlew :sce-kotlin-world:recordProduct`, which installs the distribution and
// records what it was built from; the world tests take its jars by that record
// (gradle/sce-product-record.gradle.kts).

import org.gradle.api.DefaultTask
import org.gradle.api.GradleException
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.provider.ListProperty
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.TaskAction
import org.gradle.api.tasks.UntrackedTask

plugins {
    alias(libs.plugins.kotlin.jvm)
    application
}

group = "com.sce"
version = "1.0.0"

dependencies {
    implementation(project(":sce-kotlin-runtime"))
    // A `datamodel="sce-static"` machine checks its integer operations with the forge
    // runtime's `SceChecked` (docs/SCE_ACCEPTED_SUBSET.md §2.15).
    implementation(project(":sce-forge-runtime-kotlin"))
    implementation(libs.kotlinx.coroutines.core)
    implementation(libs.kotlinx.serialization.json)
    // The peer core a device holds a shared list through, reached through its C ABI with the
    // binding every Kotlin host of the core shares (`HostedDevice`, Device.kt).
    implementation(project(":sce-kotlin-peer"))
}

// The machines this server can host, by the directory their generated source has under
// `com/sce/integration/static_datamodel`. Each needs a row in `Machines.kt`, so a name
// listed here and not there is code nothing reaches, and a row there with no name here
// does not compile.
val hostedMachines = listOf("todo_peer", "record_list")

// The machines are the kotlin-static-datamodel tree's
// (tools/codegen/trees/kotlin-static-datamodel.toml), which is not committed
// (docs/adr/0097, the amendment of 2026-12-17): this module writes the tree into its own
// build directory, from its actions, and compiles the part of it the hosted machines need.
// The tree is the one `:sce-kotlin-tests` compiles, written by the same actions, so a
// machine regenerated there is the machine this module hosts, and there is no second tree
// to drift.
apply(from = rootProject.file("gradle/sce-codegen.gradle.kts"))
val sceCodegenAbsoluteOrNull: String? by rootProject.extra
val sceCodegenBuiltRelative: String by rootProject.extra
val checkout: String = rootProject.projectDir.absolutePath
val codegen: String = sceCodegenAbsoluteOrNull ?: File(checkout, sceCodegenBuiltRelative).absolutePath
val hostedTree = layout.buildDirectory.dir("sce-tree")

// What the generator says the tree was made from: itself and every file it read.
val hostedTreeProvenance = layout.buildDirectory.file("sce-tree-provenance.json")

// Every build writes the tree, as the suites' builds write theirs
// (gradle/sce-generated-trees.gradle.kts says why); an action whose inputs did not move is
// answered by the action cache without running the generator. How many run at once is what the
// caller says of the machine, as it is there.
val hostedTreeJobs: List<String> = providers.gradleProperty("sce.trees.jobs").orNull
    ?.let { jobs -> listOf("--jobs", jobs) }
    ?: emptyList()
val materializeHostedTree by tasks.registering(Exec::class) {
    group = "code generation"
    description = "Write the kotlin-static-datamodel tree into this module's build directory"
    dependsOn(":verifySceCodegen")
    val program = codegen
    val into = hostedTree.get().asFile.absolutePath
    val made = hostedTreeProvenance.get().asFile.absolutePath
    workingDir = File(checkout)
    commandLine(
        listOf(
            program, "--workspace-root", checkout,
            "materialize", "kotlin-static-datamodel", "--into", into, "--replace",
            "--provenance", made,
        ) + hostedTreeJobs,
    )
    doFirst {
        // One file holds the trees of one generator: the generator refuses to add to a record
        // that an earlier one began, and this one is begun by every build.
        File(made).delete()
        if (!File(program).canExecute()) {
            throw GradleException(
                "no sce-codegen at $program to write the hosted machines with, and they are " +
                    "not committed (docs/adr/0097). Build the generator of this checkout: " +
                    "`cargo build --bin sce-codegen --features cli -p sce-build`",
            )
        }
    }
}

// The hosted machines and the algorithms they call, copied out of the tree into one
// directory this module compiles, so a machine it does not host is not compiled with the
// ones it does.
//
// A generated machine imports the algorithms it calls as `com.sce.generated.<name>.*`, and
// an algorithm imports the record schemas and algorithms it is built on the same way. The
// closure of those imports is read off the sources the tree holds, after it is written, so
// a machine that gains an algorithm is compiled with it the day it is regenerated, and no
// list here is one more place to remember.
@UntrackedTask(because = "it reads a tree its task before it writes on every build")
abstract class SelectHostedMachines : DefaultTask() {
    @get:Input
    abstract val machines: ListProperty<String>

    // The package root `com/sce` of the written tree.
    @get:Internal
    abstract val packages: DirectoryProperty

    @get:OutputDirectory
    abstract val into: DirectoryProperty

    @TaskAction
    fun select() {
        val root = packages.get().asFile
        val machineTree = File(root, "integration/static_datamodel")
        val out = into.get().asFile
        out.deleteRecursively()
        out.mkdirs()
        val pattern = Regex("""^import com\.sce\.generated\.(\w+)\.\*""")
        fun importedAlgorithms(directory: File): Set<String> {
            if (!directory.isDirectory) {
                throw GradleException(
                    "the kotlin-static-datamodel tree holds no machine at $directory: name a " +
                        "machine it writes in hostedMachines, or remove the name",
                )
            }
            return directory.walkTopDown()
                .filter { it.isFile && it.extension == "kt" }
                .flatMap { it.readLines().asSequence() }
                .mapNotNull { pattern.find(it)?.groupValues?.get(1) }
                .toSet()
        }
        val found = sortedSetOf<String>()
        var frontier: Set<String> =
            machines.get().flatMap { importedAlgorithms(File(machineTree, it)) }.toSet()
        while (frontier.isNotEmpty()) {
            found += frontier
            frontier = frontier
                .flatMap { importedAlgorithms(File(root, "generated/$it")) }
                .filter { it !in found }
                .toSet()
        }
        for (machine in machines.get()) {
            File(machineTree, machine)
                .copyRecursively(File(out, "integration/static_datamodel/$machine"), overwrite = true)
        }
        for (algorithm in found) {
            File(root, "generated/$algorithm")
                .copyRecursively(File(out, "generated/$algorithm"), overwrite = true)
        }
    }
}

val selectHostedMachines by tasks.registering(SelectHostedMachines::class) {
    dependsOn(materializeHostedTree)
    machines.set(hostedMachines)
    packages.set(hostedTree.map { it.dir("backends/kotlin/tests/src/main/kotlin/com/sce") })
    into.set(layout.buildDirectory.dir("generated/hosted"))
}

sourceSets["main"].kotlin.srcDir(selectHostedMachines.map { it.into })

application {
    mainClass.set("com.sce.world.MainKt")
}

// What the world tests run: the distribution, by the sources of this module and of the
// projects it is built on, and by the generator and what it read to write the machines.
extra["sceProducts"] = files(tasks.named("installDist"))
extra["sceProductClasspath"] = "runtimeClasspath"
extra["sceProductProvenance"] = files(hostedTreeProvenance).builtBy(materializeHostedTree)
extra["sceProductSources"] = listOf("tools/codegen/trees/kotlin-static-datamodel.toml")
apply(from = rootProject.file("gradle/sce-product-record.gradle.kts"))

kotlin {
    jvmToolchain(17)
    compilerOptions {
        allWarningsAsErrors.set(true)
    }
}
