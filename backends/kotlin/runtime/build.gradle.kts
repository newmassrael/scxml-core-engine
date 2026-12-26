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

// The classpath a JVM program that runs on this runtime is started with, for the
// suites outside Gradle (`:sce-kotlin-runtime:recordProduct`, whose record
// `sce-repository-tests/src/kotlin.rs` takes it from, `runtime_classpath`): the
// runtime's own jar, then every jar it needs at run time (the forge runtime,
// kotlinx-coroutines, the Kotlin standard library), each where the resolution
// of `jvmRuntimeClasspath` put it. A suite does not guess where Gradle keeps a
// dependency: the Gradle user home is Gradle's choice (the JVM's `user.home`, not
// `$HOME`, when `GRADLE_USER_HOME` is unset), and the versions are the
// resolution's, not the catalog's.
extra["sceProducts"] = files(tasks.named("jvmJar"), configurations.named("jvmRuntimeClasspath"))
extra["sceProductClasspath"] = "jvmRuntimeClasspath"
apply(from = rootProject.file("gradle/sce-product-record.gradle.kts"))
