// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What the suites outside Gradle run of a module, and what it was built from.
//
// A Rust suite compiles generated Kotlin against the statechart runtime's jar, hosts a
// Kotlin machine in a world, replays a C ABI's scenario from the JVM. Only Gradle resolves
// what those jars are built with, so the suite takes what this build made of them, and a
// module's build directory holds a jar of whatever tree the checkout held when Gradle last
// ran: a checkout that is used again keeps it. Measured 2026-12-26, a suite compiled the
// generated code of one tree against a runtime of an older one, and was refused for a name
// that runtime did not have yet.
//
// So a module names what the suites run of it, and the classpath that was built for, and
// applies this script after its `plugins {}` block, where both exist:
//
//   extra["sceProducts"] = files(tasks.named("installDist"))
//   extra["sceProductClasspath"] = "runtimeClasspath"
//   apply(from = rootProject.file("gradle/sce-product-record.gradle.kts"))
//
// and `./gradlew :<module>:recordProduct` builds it and writes
// `build/sce-product-record.txt`: every jar by its digest, and every source by its digest,
// those of the module and of each project its classpath reaches. The suites take the jars
// through `sce-repository-tests/src/kotlin_product.rs`, which holds the record to the tree
// the suite stands in, as the generator is held to it by `verify-generator`.
//
// A module that compiles code the generator wrote also names what that writing recorded of
// itself, `sce-codegen materialize --provenance <file>`, and the files beside those that
// decide it:
//
//   extra["sceProductProvenance"] = files(<file>).builtBy(<task that writes it>)
//   extra["sceProductSources"] = listOf("tools/codegen/trees/<tree>.toml")
//
// The record is lines of fields a tab parts, after one that names its form:
//
//   generator <digest>          the generator the provenance names, by its source digest
//   jar       <digest> <path>   what a suite runs, in the order of the classpath
//   under     <directory>       a directory every file of which is a source
//   apart     <directory>       a directory below one of those, none of whose files is
//   source    <digest> <path>   a source as it was read
//
// A path is from the root of the checkout, and absolute where it is outside it: Gradle
// keeps what it fetched in a home of its own.

import groovy.json.JsonSlurper
import java.security.MessageDigest
import org.gradle.api.DefaultTask
import org.gradle.api.artifacts.component.ProjectComponentIdentifier
import org.gradle.api.artifacts.result.ResolvedComponentResult
import org.gradle.api.artifacts.result.ResolvedDependencyResult
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.ListProperty
import org.gradle.api.provider.MapProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.OutputFile
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.api.tasks.UntrackedTask

// Untracked, so it writes the record on every run: what it reads beside the jars is the
// sources, which the tasks that build the jars track, and a record kept from an earlier run
// would name them as they were then.
@UntrackedTask(because = "it reads the sources of the products, which the tasks that build them track")
abstract class RecordProduct : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.ABSOLUTE)
    abstract val products: ConfigurableFileCollection

    // The module, and through its dependencies every project the products are built from.
    @get:Input
    abstract val module: Property<ResolvedComponentResult>

    // The directory of each project of the build, by its path.
    @get:Input
    abstract val directories: MapProperty<String, String>

    @get:InputFiles
    @get:PathSensitive(PathSensitivity.ABSOLUTE)
    abstract val provenance: ConfigurableFileCollection

    @get:Input
    abstract val namedSources: ListProperty<String>

    @get:Input
    abstract val checkout: Property<String>

    @get:OutputFile
    abstract val record: RegularFileProperty

    @TaskAction
    fun write() {
        val root = File(checkout.get())

        // What decides every module's build, then each project's own build and sources. A
        // source set of tests is no part of a jar, by the name every plugin gives one
        // (`test`, `jvmTest`); any other directory of `src` is taken for one that is.
        val files = sortedSetOf("settings.gradle.kts", "build.gradle.kts", "gradle.properties")
        val under = sortedSetOf("gradle")
        val apart = sortedSetOf<String>()
        for (path in projects(module.get())) {
            val directory = directories.get().getValue(path)
            files.add("$directory/build.gradle.kts")
            under.add("$directory/src")
            File(root, "$directory/src").listFiles().orEmpty()
                .filter { it.isDirectory && it.name.endsWith("test", ignoreCase = true) }
                .forEach { apart.add("$directory/src/${it.name}") }
        }
        files.addAll(namedSources.get())

        val sources = sortedMapOf<String, String>()
        for (path in files) {
            sources[path] = digest(File(root, path))
        }
        for (directory in under) {
            File(root, directory).walkTopDown()
                .onEnter { it.relativeTo(root).invariantSeparatorsPath !in apart }
                .filter { it.isFile }
                .forEach { sources[it.relativeTo(root).invariantSeparatorsPath] = digest(it) }
        }

        // What the generator read, by the digest it read: `<sha256>/<size>`.
        val generators = sortedSetOf<String>()
        for (file in provenance.files) {
            val made = JsonSlurper().parse(file) as Map<*, *>
            generators.add((made["generator"] as Map<*, *>)["source"] as String)
            for (tree in made["trees"] as List<*>) {
                for (read in ((tree as Map<*, *>)["inputs"] as Map<*, *>).entries) {
                    sources[read.key as String] = (read.value as String).substringBefore('/')
                }
            }
        }

        val jars = products.files.flatMap { product ->
            if (product.isDirectory) {
                product.walkTopDown().filter { it.isFile && it.extension == "jar" }.sorted().toList()
            } else {
                listOf(product)
            }
        }

        val lines = mutableListOf("sce-product-record 1")
        generators.mapTo(lines) { "generator\t$it" }
        jars.mapTo(lines) { "jar\t${digest(it)}\t${place(it, root)}" }
        under.mapTo(lines) { "under\t$it" }
        apart.mapTo(lines) { "apart\t$it" }
        sources.entries.mapTo(lines) { "source\t${it.value}\t${it.key}" }
        record.get().asFile.writeText(lines.joinToString("") { it + "\n" })
    }

    // The projects `component` is built from, itself among them, by their paths.
    private fun projects(component: ResolvedComponentResult): Set<String> {
        val found = sortedSetOf<String>()
        val reached = mutableSetOf(component)
        val pending = ArrayDeque(listOf(component))
        while (pending.isNotEmpty()) {
            val next = pending.removeFirst()
            (next.id as? ProjectComponentIdentifier)?.let { found.add(it.projectPath) }
            for (dependency in next.dependencies) {
                val selected = (dependency as? ResolvedDependencyResult)?.selected ?: continue
                if (reached.add(selected)) {
                    pending.addLast(selected)
                }
            }
        }
        return found
    }

    private fun place(file: File, root: File): String =
        if (file.startsWith(root)) {
            file.relativeTo(root).invariantSeparatorsPath
        } else {
            file.absolutePath
        }

    private fun digest(file: File): String =
        MessageDigest.getInstance("SHA-256").digest(file.readBytes())
            .joinToString("") { byte -> "%02x".format(byte) }
}

// Read here, where `extra` is the module's: in a task's own block it is the task's.
val sceProductJars: Any = extra["sceProducts"]!!
val sceProductClasspathName: String = extra["sceProductClasspath"] as String
val sceProductProvenance: Any? =
    if (extra.has("sceProductProvenance")) extra["sceProductProvenance"] else null
val sceProductNamedSources: List<String> =
    if (extra.has("sceProductSources")) {
        (extra["sceProductSources"] as List<*>).map { it as String }
    } else {
        emptyList()
    }

tasks.register<RecordProduct>("recordProduct") {
    group = "build"
    description = "Build what the suites outside Gradle run of this module, " +
        "and record what it was built from"
    products.from(sceProductJars)
    module.set(
        configurations.named(sceProductClasspathName)
            .flatMap { it.incoming.resolutionResult.rootComponent },
    )
    directories.set(
        rootProject.allprojects.associate {
            it.path to it.projectDir.relativeTo(rootProject.projectDir).invariantSeparatorsPath
        },
    )
    sceProductProvenance?.let { provenance.from(it) }
    namedSources.set(sceProductNamedSources)
    checkout.set(rootProject.projectDir.absolutePath)
    record.set(layout.buildDirectory.file("sce-product-record.txt"))
}
