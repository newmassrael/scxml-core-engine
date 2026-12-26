// Root build file — intentionally minimal. Kotlin allWarningsAsErrors is
// configured per-module via kotlin { compilerOptions { } } blocks.

import java.io.ByteArrayOutputStream
import javax.inject.Inject
import org.gradle.api.DefaultTask
import org.gradle.api.GradleException
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.api.tasks.UntrackedTask
import org.gradle.process.ExecOperations

// The one task that builds `sce-codegen` from this checkout's sources, for
// every module that generates with it. A module depends on `:verifySceCodegen`
// below, which depends on this, rather than registering its own, so two modules
// in one build never race two cargo builds of the same binary.
//
// It runs where cargo is on PATH (local dev and the build machine) and the
// generator cargo's place holds is not this checkout's: none is there, or the
// one there does not answer yes to `verify-generator --root <checkout>`. The
// answer is the generator's own, by the digest its build stamped it with, so a
// file being there is never enough, and no input list here says a second time
// what the generator is built from. The value is that no module generates from
// a binary older than the sources beside it: measured 2026-09-28, a Kotlin test
// run on a checkout that had never built the generator resolved one from PATH
// three days old, regenerated 682 committed files with it, and failed to compile
// what it wrote.
//
// A yes is taken however the generator was built. Cargo compiles its library
// again for another profile, package selection or feature set, though the
// sources are the same, so a cargo asked here whatever is in place compiles it
// once more for a run that built it another way. In a workspace-tests job of
// hosted run 51852823632 that library took this task 258 s.
//
// In CI the conformance jobs download a pre-built artifact into `target/debug`
// and have no Rust toolchain; PATH is read when the task is about to run, which
// skips it, so they generate with the downloaded binary.
//
// Both skips are the task type's own, over its own state: a top-level `fun` or
// `val` would be a script-level reference that Gradle's configuration cache
// refuses to serialize.
apply(from = rootProject.file("gradle/sce-codegen.gradle.kts"))
val sceCodegenBuildArgs: List<String> by rootProject.extra
val sceCodegenBuiltRelative: String by rootProject.extra
val sceCodegenRelative: String by rootProject.extra

// What `program` answers when it is asked whether it was built from the sources
// of `checkout`: yes by its exit status, and else its words.
class SceCodegenAnswer(operations: ExecOperations, program: File, checkout: String) {
    private val said = ByteArrayOutputStream()
    private val result = operations.exec {
        commandLine(program.absolutePath, "verify-generator", "--root", checkout)
        errorOutput = said
        isIgnoreExitValue = true
    }

    val yes: Boolean get() = result.exitValue == 0
    val words: String get() = said.toString().trim()
}

abstract class BuildSceCodegen : Exec() {
    @get:Internal
    abstract val built: RegularFileProperty

    @get:Internal
    abstract val checkout: Property<String>

    @get:Inject
    abstract val execOperations: ExecOperations

    init {
        onlyIf("cargo is on PATH") {
            val path = System.getenv("PATH") ?: return@onlyIf false
            path.split(File.pathSeparator).any { File(it, "cargo").let { c -> c.exists() && c.canExecute() } }
        }
        onlyIf("no generator built from this checkout's sources is in cargo's place") {
            !holdsTheCheckoutsGenerator()
        }
        // Asked above, so Gradle has nothing to compare: a run that comes here
        // has no generator it may keep.
        outputs.upToDateWhen { false }
    }

    private fun holdsTheCheckoutsGenerator(): Boolean {
        val program = built.get().asFile
        if (!program.isFile) {
            return false
        }
        val answer = try {
            SceCodegenAnswer(execOperations, program, checkout.get())
        } catch (unasked: GradleException) {
            logger.lifecycle(
                "$program could not be asked whether it was built from this checkout's " +
                    "sources, so cargo builds it: ${unasked.message}",
            )
            return false
        }
        if (answer.yes) {
            logger.lifecycle(
                "$program answers that it was built from this checkout's sources, so cargo " +
                    "is not asked to build it",
            )
        } else {
            logger.lifecycle(
                "$program was not built from this checkout's sources, so cargo builds it: " +
                    answer.words,
            )
        }
        return answer.yes
    }
}

tasks.register<BuildSceCodegen>("buildSceCodegen") {
    group = "code generation"
    description = "Build sce-codegen from this checkout's sources, where it is not built from them already"
    workingDir = rootProject.projectDir
    commandLine(sceCodegenBuildArgs)
    built.set(rootProject.layout.projectDirectory.file(sceCodegenBuiltRelative))
    checkout.set(rootProject.projectDir.absolutePath)
    outputs.file(built)
}

// The one task that holds the binary a module generates with to this
// checkout's sources, whether `:buildSceCodegen` just built it, left it as it
// was or a CI job downloaded it: the binary answers `verify-generator --root
// <checkout>` with the digest its own build stamped it with, so no build script
// holds a copy of the comparison, and any answer but yes fails the build before
// a module generates (docs/adr/0111, the amendment of 2026-12-09). An artifact
// of another revision writes code the runtimes beside it were not written for. A
// module's generating task depends on this task, never on `:buildSceCodegen`
// alone.
//
// It asks the binary the modules run (`sceCodegenRelative`), and is skipped
// only when there is none, where a module either degrades to the committed
// trees or reports the missing binary itself. It is untracked, so it asks on
// every run: the answer reads the generator's sources, which Gradle does not
// track. The binary is a declared input file and the skip is the task's own
// predicate over that property, the form the configuration cache stores (a
// task's state, never a script's value captured in a closure).
@UntrackedTask(because = "the answer reads the generator's sources, which Gradle does not track")
abstract class VerifySceCodegen : DefaultTask() {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.ABSOLUTE)
    abstract val codegen: RegularFileProperty

    @get:Input
    abstract val checkout: Property<String>

    @get:Inject
    abstract val execOperations: ExecOperations

    init {
        onlyIf("the generator the modules run exists") { codegen.get().asFile.isFile }
    }

    @TaskAction
    fun verify() {
        val program = codegen.get().asFile
        val answer = SceCodegenAnswer(execOperations, program, checkout.get())
        if (!answer.yes) {
            throw GradleException(
                "${program.absolutePath} is not the generator of ${checkout.get()}: the code it " +
                    "would write is not the code this checkout's runtimes are written for. It " +
                    "answered:\n${answer.words}\nBuild the generator of that " +
                    "checkout: `cargo build --bin sce-codegen --features cli -p sce-build`",
            )
        }
    }
}

tasks.register<VerifySceCodegen>("verifySceCodegen") {
    group = "code generation"
    description = "Refuse an sce-codegen that was not built from this checkout's sources"
    dependsOn("buildSceCodegen")
    codegen.set(rootProject.layout.projectDirectory.file(sceCodegenRelative))
    checkout.set(rootProject.projectDir.absolutePath)
}
