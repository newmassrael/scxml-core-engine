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
// It runs whenever cargo is on PATH (local dev and the build machine). Gradle's
// up-to-date check short-circuits it when nothing changed, and cargo's own
// incremental build handles any drift Gradle's input tracking misses. The value
// is that no module generates from a binary older than the sources beside it:
// measured 2026-09-28, a Kotlin test run on a checkout that had never built the
// generator resolved one from PATH three days old, regenerated 682 committed
// files with it, and failed to compile what it wrote.
//
// In CI the conformance jobs download a pre-built artifact into `target/debug`
// and have no Rust toolchain; `onlyIf` evaluates PATH at execution time and
// skips this task, so they generate with the downloaded binary.
//
// The cargo-on-PATH check is inlined inside `onlyIf` on purpose: a top-level
// `fun` or `val` would be a script-level reference that Gradle's configuration
// cache refuses to serialize.
apply(from = rootProject.file("gradle/sce-codegen.gradle.kts"))
val sceCodegenBuildArgs: List<String> by rootProject.extra
val sceCodegenBuiltRelative: String by rootProject.extra
val sceCodegenRelative: String by rootProject.extra

tasks.register<Exec>("buildSceCodegen") {
    group = "code generation"
    description = "Build sce-codegen from this checkout's sources"
    workingDir = rootProject.projectDir
    commandLine(sceCodegenBuildArgs)
    inputs.dir(rootProject.layout.projectDirectory.dir("sce-build/src"))
        .withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.file(rootProject.layout.projectDirectory.file("sce-build/Cargo.toml"))
        .withPathSensitivity(PathSensitivity.RELATIVE)
    outputs.file(rootProject.layout.projectDirectory.file(sceCodegenBuiltRelative))
    onlyIf {
        val path = System.getenv("PATH") ?: return@onlyIf false
        path.split(File.pathSeparator).any { File(it, "cargo").let { c -> c.exists() && c.canExecute() } }
    }
}

// The one task that holds the binary a module generates with to this
// checkout's sources, whether `:buildSceCodegen` just built it or a CI job
// downloaded it: the binary answers `verify-generator --root <checkout>` with
// the digest its own build stamped it with, so no build script holds a copy of
// the comparison, and any answer but yes fails the build before a module
// generates (docs/adr/0111, the amendment of 2026-12-09). An artifact of
// another revision writes code the runtimes beside it were not written for. A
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
        val answer = ByteArrayOutputStream()
        val result = execOperations.exec {
            commandLine(program.absolutePath, "verify-generator", "--root", checkout.get())
            errorOutput = answer
            isIgnoreExitValue = true
        }
        if (result.exitValue != 0) {
            throw GradleException(
                "${program.absolutePath} is not the generator of ${checkout.get()}: the code it " +
                    "would write is not the code this checkout's runtimes are written for. It " +
                    "answered:\n${answer.toString().trim()}\nBuild the generator of that " +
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
