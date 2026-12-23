plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.mozilla.rust-android-gradle.rust-android")
}

android {
    namespace = "com.geopoints"
    compileSdk = 34
    ndkVersion = "26.1.10909125"
    defaultConfig {
        applicationId = "com.geopoints"
        minSdk = 29
        targetSdk = 34
        versionCode = 20
        versionName = "0.19.0"
    }
    buildTypes {
        // A release build runs faster than a debug one; signed with the debug key for sideloading.
        release { signingConfig = signingConfigs.getByName("debug") }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
}

cargo {
    module = "../rust"
    libname = "geopoints"
    targets = listOf("arm64", "arm", "x86_64")
    profile = "release"
}

tasks.whenTaskAdded {
    if (name == "javaPreCompileDebug" || name == "javaPreCompileRelease") dependsOn("cargoBuild")
}
