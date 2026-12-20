import org.gradle.api.DefaultTask
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.OutputFile
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction

plugins {
    alias(libs.plugins.kotlin.multiplatform)
    `maven-publish`
}

group = "com.sce"
version = "1.0.0"

kotlin {
    jvmToolchain(17)
    jvm()
    compilerOptions {
        allWarningsAsErrors.set(true)
    }

    sourceSets {
        // What generated Kotlin names is exported, not only used: a machine's public
        // `snapshot` is a coroutines `StateFlow`, and a `sce-static` machine checks
        // its integer operations with the forge runtime's `SceChecked` and receives a
        // failure as its `AlgorithmFailure`. A project that depends on this runtime
        // alone compiles every generated machine;
        // `the_kotlin_runtime_exports_what_generated_kotlin_names` holds this list to
        // what the templates and the committed generated trees reference.
        val commonMain by getting {
            dependencies {
                api(libs.kotlinx.coroutines.core)
                api(project(":sce-forge-runtime-kotlin"))
            }
        }
        val commonTest by getting {
            dependencies {
                implementation(kotlin("test"))
                implementation(libs.kotlinx.coroutines.test)
            }
        }
    }
}

// The classpath a JVM program that runs on this runtime is started with: the
// runtime's own jar, then every jar it needs at run time (the forge runtime,
// kotlinx-coroutines, the Kotlin standard library), each where the resolution
// of `jvmRuntimeClasspath` put it. A suite outside Gradle reads this report
// (`sce-build/tests/common/kotlin.rs`, `runtime_classpath`) rather than guess
// where Gradle keeps a dependency: the Gradle user home is Gradle's choice (the
// JVM's `user.home`, not `$HOME`, when `GRADLE_USER_HOME` is unset), and the
// versions are the resolution's, not the catalog's.
//
// One absolute path a line, in classpath order. The paths are the input, not
// only the jars' content, so a cache that moves writes the report again.
abstract class WriteRuntimeClasspath : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.ABSOLUTE)
    abstract val classpath: ConfigurableFileCollection

    @get:OutputFile
    abstract val report: RegularFileProperty

    @TaskAction
    fun write() {
        report.get().asFile.writeText(classpath.files.joinToString("") { it.absolutePath + "\n" })
    }
}

tasks.register<WriteRuntimeClasspath>("writeJvmRuntimeClasspath") {
    description = "Write the JVM runtime classpath of this runtime, its own jar first, " +
        "to build/jvm-runtime-classpath.txt"
    classpath.from(tasks.named("jvmJar"), configurations.named("jvmRuntimeClasspath"))
    report.set(layout.buildDirectory.file("jvm-runtime-classpath.txt"))
}
