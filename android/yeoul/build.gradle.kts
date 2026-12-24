plugins { id("com.android.library") }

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
    externalNativeBuild { cmake { path = file("src/main/cpp/CMakeLists.txt") } }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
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
