plugins {
    id("com.android.application")
}

android {
    namespace = "com.vito.ev"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.vito.ev"
        minSdk = 29
        targetSdk = 36
        versionCode = 1
        versionName = "0.1"
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    implementation("androidx.core:core:1.15.0")
}
