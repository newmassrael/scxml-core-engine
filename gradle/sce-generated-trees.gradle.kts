// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The declared trees a Kotlin module compiles, written by its own build
// (docs/adr/0097, the amendment of 2026-12-17). A module names its trees, then
// applies this script after its `plugins {}` block:
//
//   extra["sceTrees"] = listOf("kotlin-w3c")
//   apply(from = rootProject.file("gradle/sce-generated-trees.gradle.kts"))
//
// Each tree (tools/codegen/trees/<tree>.toml) gets a task that runs
// `sce-codegen materialize <tree> --into <checkout> --replace`, and the
// module's compiles depend on all of them through `materializeSceTrees`. The
// tree is written where its manifest places it, inside the module's own source
// directories, which git ignores: the module compiles what the generator of
// this checkout writes today, and no copy of it is committed to go stale.
//
// Every build runs the tasks, as the Swift test package's build tool plugin
// runs its prebuild command: a tree's inputs are known only by expanding its
// manifest (its sweeps over the fixtures, less the documents the generator
// refuses by name), so they cannot be declared to Gradle ahead of the run.
// What makes an unchanged tree cheap is the action cache: each generation is
// keyed by what it reads, and an action whose inputs did not move is answered
// from the cache without running the generator. `--replace` removes each
// generated file under the tree's roots that its actions no longer write, and
// leaves every file written by hand beside them.
//
// A library's module does the same, with one difference: a release carries its
// trees (tools/codegen/release.toml), beside the `generated-provenance.json` at
// the module's root that says what they were made from, so a module holding that
// file compiles the trees it came with and needs no generator.
//
// The tasks write nothing in two runs, and in a released module:
//
//   - a run given `-Psce.generated.overlay` compiles, in a module the overlay
//     carries a part for, the machines the caller generated for another
//     script-engine language and excludes the in-place ones
//     (gradle/sce-kotlin-suite.gradle.kts), so writing them would be work whose
//     output nothing reads. A module the overlay carries nothing for compiles
//     its own trees, and writes them;
//   - a run given `-Psce.trees.materialize=false` compiles the trees as they
//     stand in the module. A mutation round passes it on every invocation after
//     its first (`scripts/mutate`, the Gradle runner), so that a case which
//     edits a generated file, or a regeneration it declares, is compiled as the
//     case left it rather than written over.
//
// The generator is the one `gradle/sce-codegen.gradle.kts` resolves, held to
// this checkout's sources by the root build's `:verifySceCodegen`, which each
// task depends on. A checkout with no generator fails here, naming the command
// that builds one: there is no committed tree to fall back on.
//
// Only plain strings are captured by the tasks' actions, so the configuration
// cache stores them (a script's value captured in a closure is refused).

apply(from = rootProject.file("gradle/sce-codegen.gradle.kts"))
val sceCodegenAbsoluteOrNull: String? by rootProject.extra
val sceCodegenBuiltRelative: String by rootProject.extra

val sceTreeNames: List<String> = (extra["sceTrees"] as List<*>).map { it as String }
val sceTreeCheckout: String = rootProject.projectDir.absolutePath
val sceTreeCodegen: String =
    sceCodegenAbsoluteOrNull ?: File(sceTreeCheckout, sceCodegenBuiltRelative).absolutePath
val sceTreesOverlaid: Boolean = providers.gradleProperty("sce.generated.overlay").orNull
    ?.let { overlay -> File(overlay, projectDir.relativeTo(rootProject.projectDir).path).isDirectory }
    ?: false
val sceTreesHeld: Boolean =
    sceTreesOverlaid ||
        providers.gradleProperty("sce.trees.materialize").orNull == "false" ||
        File(projectDir, "generated-provenance.json").isFile

// How many generations of a tree run at once where the build has no jobserver to
// give the generator (docs/adr/0097): what the caller says of the machine the
// build runs on, `-Psce.trees.jobs=<N>`, and the generator's own count, one,
// where it says nothing. The tasks below run beside one another and beside the
// compiles, so no count of this build's own would be the machine's.
val sceTreeJobs: List<String> = providers.gradleProperty("sce.trees.jobs").orNull
    ?.let { jobs -> listOf("--jobs", jobs) }
    ?: emptyList()

val materializeSceTrees = tasks.register("materializeSceTrees") {
    group = "code generation"
    description = "Write the declared trees this module compiles into its sources (ADR 0097)"
}

for (tree in sceTreeNames) {
    val taskName = "materialize" +
        tree.split('-').joinToString("") { part -> part.replaceFirstChar(Char::uppercaseChar) }
    val materializeTree = tasks.register<Exec>(taskName) {
        group = "code generation"
        description = "Write the tree $tree into this checkout from its actions (ADR 0097)"
        enabled = !sceTreesHeld
        if (!sceTreesHeld) dependsOn(":verifySceCodegen")
        workingDir = File(sceTreeCheckout)
        commandLine(
            listOf(
                sceTreeCodegen, "--workspace-root", sceTreeCheckout,
                "materialize", tree, "--into", sceTreeCheckout, "--replace",
            ) + sceTreeJobs,
        )
        val program = sceTreeCodegen
        doFirst {
            if (!File(program).canExecute()) {
                throw GradleException(
                    "no sce-codegen at $program to write the tree $tree with, and the tree " +
                        "is not committed (docs/adr/0097). Build the generator of this " +
                        "checkout: `cargo build --bin sce-codegen --features cli -p sce-build`",
                )
            }
        }
    }
    materializeSceTrees.configure { dependsOn(materializeTree) }
}

// Every task that reads the module's Kotlin sources: the compile of each target
// and source set (`compileKotlin`, `compileTestKotlin`, and a multiplatform
// module's `compileKotlinJvm` and `compileCommonMainKotlinMetadata`), and the
// archives of them (`sourcesJar`, `jvmSourcesJar`).
tasks.matching {
    (it.name.startsWith("compile") && "Kotlin" in it.name) ||
        it.name.endsWith("sourcesJar", ignoreCase = true)
}.configureEach {
    dependsOn(materializeSceTrees)
}
