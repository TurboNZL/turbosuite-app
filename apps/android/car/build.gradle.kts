// TurboDroid Auto: only what the car sees. It has no screen of its own and decides nothing; TurboSuite does (same key, same version).
plugins {
    id("com.android.application")
}

// CI passes the version (-PappVersion=2026.12.3); versionCode grows with it, which Android needs to accept an update
val appVersion = (findProperty("appVersion") as String?) ?: "2026.1.0"
val parts = appVersion.split(".").map { it.toIntOrNull() ?: 0 }
val code = (parts.getOrElse(0) { 0 } - 2000) * 1000000 + parts.getOrElse(1) { 0 } * 10000 + parts.getOrElse(2) { 0 }

android {
    namespace = "turbonzl.droidauto"
    compileSdk { version = release(37) { minorApiLevel = 2 } }

    defaultConfig {
        applicationId = "turbonzl.turbodroidauto.car"
        minSdk = 29
        targetSdk = 36
        versionCode = code
        versionName = appVersion
    }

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

