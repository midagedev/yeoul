plugins {
    id("com.android.library")
    `maven-publish`
    signing
}

group = "io.github.midagedev"
version = "0.1.1"

/** What Android calls a processor, and what Rust does. */
val targets = mapOf("arm64-v8a" to "aarch64-linux-android", "armeabi-v7a" to "armv7-linux-androideabi", "x86_64" to "x86_64-linux-android")

android {
    namespace = "dev.midage.yeoul"
    compileSdk = 36
    ndkVersion = "28.2.13676358"
    defaultConfig {
        minSdk = 24
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        ndk { abiFilters += targets.keys }
    }
    // For the picture in the README: see docs/scene/README.md.
    sourceSets { named("androidTest") { assets.directories.add(rootDir.resolve("../docs/scene").path) } }
    externalNativeBuild { cmake { path = file("src/main/cpp/CMakeLists.txt") } }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    publishing {
        singleVariant("release") {
            withSourcesJar()
            withJavadocJar()
        }
    }
}

dependencies {
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test:core:1.7.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
}

// A static library needs no linker, so cargo needs nothing of Android's.
val engine = targets.values.map { target ->
    tasks.register<Exec>("cargo-$target") {
        workingDir = rootDir.resolve("../native")
        commandLine("cargo", "rustc", "--release", "--locked", "--lib", "--crate-type", "staticlib", "--target", target)
    }
}
tasks.matching { it.name.startsWith("buildCMake") || it.name.startsWith("configureCMake") }.configureEach { dependsOn(engine) }

// Into a folder. `.github/workflows/maven.yml` gives that to Maven Central.
publishing {
    repositories { maven(layout.buildDirectory.dir("staging")) { name = "staging" } }
    publications.register<MavenPublication>("release") {
        artifactId = "yeoul-android"
        afterEvaluate { from(components["release"]) }
        pom {
            name = "yeoul for Android"
            description = "A terminal view for Android with a Rust engine: Korean and other input methods, scrollback, selection, keyboards and mice."
            url = "https://github.com/midagedev/yeoul"
            licenses {
                license {
                    name = "MIT"
                    url = "https://github.com/midagedev/yeoul/blob/main/LICENSE"
                }
            }
            developers { developer { id = "midagedev" } }
            scm {
                url = "https://github.com/midagedev/yeoul"
                connection = "scm:git:https://github.com/midagedev/yeoul.git"
            }
        }
    }
}
signing {
    val key = System.getenv("SIGNING_KEY")
    if (!key.isNullOrEmpty()) {
        useInMemoryPgpKeys(key, System.getenv("SIGNING_PASSWORD"))
        sign(publishing.publications["release"])
    }
}
