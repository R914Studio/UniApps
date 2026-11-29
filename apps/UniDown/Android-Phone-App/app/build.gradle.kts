import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
    id("com.chaquo.python")
}

android {
    namespace = "com.r914studio.unidown"
    compileSdk = 35

    defaultConfig {
        // Its own id, so the phone and tablet versions can be installed side by side.
        applicationId = "com.r914studio.unidown.phone"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "1.0.0"
        // Chaquopy's Python 3.13 runs on 64-bit Android: phones (arm64) and the emulator.
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            // Signed with the debug key so the APK installs straight away (sideloading).
            signingConfig = signingConfigs.getByName("debug")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true }
    testOptions { unitTests.isReturnDefaultValues = true }
}

kotlin {
    compilerOptions { jvmTarget.set(JvmTarget.JVM_17) }
}

// --------------------------------------------------------------------------
// The Python engine. Like the iPad app, it is the web version's extractors
// (Web-App/app) plus the iPad's bridge (iPad-App/python/unidown_bridge.py),
// copied in at build time, and the latest yt-dlp / gallery-dl from PyPI.
// --------------------------------------------------------------------------
val engineDir = layout.buildDirectory.dir("python-engine")
val packagesDir = layout.buildDirectory.dir("python-packages")

val copyEngine by tasks.registering(Copy::class) {
    from("../../Web-App/app") {
        include("__init__.py", "extractors.py", "web_media.py")
        into("app")
    }
    from("../../iPad-App/python") { include("unidown_bridge.py") }
    into(engineDir)
}

// Downloads the pure-Python packages for Python 3.13 with the PC's own Python
// (any 3.x); nothing is installed. Runs when the folder is missing and on
// every release build, so each APK gets the newest yt-dlp.
val fetchPackages by tasks.registering(Exec::class) {
    val out = packagesDir.get().asFile
    val release = gradle.startParameter.taskNames.any { it.contains("Release", ignoreCase = true) }
    onlyIf { release || !out.resolve("yt_dlp").isDirectory }
    workingDir = rootProject.projectDir
    commandLine(
        (findProperty("hostPython") as String?) ?: "python",
        "scripts/fetch_packages.py", "../iPad-App/python/requirements-ios.txt", out.absolutePath,
    )
}

tasks.named("preBuild") { dependsOn(copyEngine, fetchPackages) }
tasks.configureEach {
    if (name.endsWith("PythonSources") || name.endsWith("PythonRequirements")) dependsOn(copyEngine, fetchPackages)
}

chaquopy {
    defaultConfig {
        version = "3.13"
        // No pip or host Python 3.13 needed: the packages come pre-fetched.
        pyc {
            src = false
        }
    }
    sourceSets {
        getByName("main") {
            srcDir("src/main/python")
            srcDir(engineDir)
            srcDir(packagesDir)
        }
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2024.12.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.7")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.9.0")
    implementation("io.coil-kt:coil-compose:2.7.0")
    // YouTube's player challenges run in Android's JavaScript sandbox (V8),
    // as the iPad runs them in JavaScriptCore.
    implementation("androidx.javascriptengine:javascriptengine:1.1.1")
    implementation("com.google.guava:listenablefuture:1.0")

    testImplementation("junit:junit:4.13.2")
}
