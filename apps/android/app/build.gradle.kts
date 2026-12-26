plugins {
    id("com.android.application")
    kotlin("plugin.compose")
}

// CI passes the version (-PappVersion=2026.12.3); versionCode grows with it, which Android needs to accept an update
val appVersion = (findProperty("appVersion") as String?) ?: "2026.1.0"
val parts = appVersion.split(".").map { it.toIntOrNull() ?: 0 }
val code = (parts.getOrElse(0) { 0 } - 2000) * 1000000 + parts.getOrElse(1) { 0 } * 10000 + parts.getOrElse(2) { 0 }

android {
    namespace = "turbonzl.suite"
    compileSdk { version = release(37) { minorApiLevel = 2 } }

    defaultConfig {
        // The id of the app this one replaces (TurboDroid Auto), so that it installs over it and keeps its settings. Never change it, nor the key.
        applicationId = "turbonzl.turbodroidauto.android"
        minSdk = 29
        targetSdk = 36
        versionCode = code
        versionName = appVersion
        // x86_64 is for the emulator; a phone only gets its own (CI passes -Pabis=arm64-v8a for the release)
        ndk { abiFilters += ((findProperty("abis") as String?) ?: "arm64-v8a,x86_64").split(",") }
    }
    buildFeatures { buildConfig = true }

    signingConfigs {
        create("suite") {
            System.getenv("ANDROID_KEYSTORE_PATH")?.let {
                storeFile = file(it)
                storePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("ANDROID_KEY_ALIAS")
                keyPassword = System.getenv("ANDROID_KEY_PASSWORD")
            }
        }
    }
    buildTypes {
        val key = signingConfigs.getByName(if (System.getenv("ANDROID_KEYSTORE_PATH") != null) "suite" else "debug")
        release { signingConfig = key }
        debug { signingConfig = key } // the emulator's: the suite's other apps only answer the real key
    }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
}

dependencies {
    // the design (styles, colours, glass, controls); it brings Compose with it
    implementation(project(":kit"))
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.activity:activity-compose:1.11.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
    // speech recognition on the phone (Apache 2.0)
    implementation("com.alphacephei:vosk-android:0.3.70@aar")
    implementation("net.java.dev.jna:jna:5.17.0@aar")
    // the stronger speech model's engine (Apache 2.0): scripts/get-sherpa.sh puts it there
    implementation(files("libs/sherpa-onnx.aar"))
    // tells whether the phone is connected to a car
    implementation("androidx.car.app:app:1.7.0")
}
