import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("rust")
}

val tauriProperties = Properties().apply {
    val propFile = file("tauri.properties")
    if (propFile.exists()) {
        propFile.inputStream().use { load(it) }
    }
}

val plblsEnv = Properties().apply {
    val envFile = rootProject.file("../../../../../../plbls.env")
    if (envFile.exists()) {
        envFile.inputStream().use { load(it) }
    }
}

fun urlFront(name: String, cle: String): String =
    (System.getenv(name)?.takeIf { it.isNotEmpty() } ?: plblsEnv.getProperty(cle, "")).trim().trimEnd('/')

val playStore = System.getenv("PLBLS_PLAY_STORE") == "1"

android {
    compileSdk = 37
    ndkVersion = "28.2.13676358"
    namespace = "fr.plbls.estompe"
    defaultConfig {
        manifestPlaceholders["usesCleartextTraffic"] = "false"
        applicationId = "fr.plbls.estompe"
        minSdk = 24
        targetSdk = 37
        versionCode = tauriProperties.getProperty("tauri.android.versionCode", "1").toInt()
        versionName = tauriProperties.getProperty("tauri.android.versionName", "1.0")
        buildConfigField("boolean", "PLAY_STORE", "$playStore")
        buildConfigField("String", "KEYCLOAK_ISSUER", "\"${urlFront("VITE_KEYCLOAK_ISSUER", "KEYCLOAK_ISSUER")}\"")
        buildConfigField("String", "API_URL", "\"${urlFront("VITE_API_URL", "API_URL")}\"")
        buildConfigField("String", "WEB_URL", "\"${urlFront("VITE_WEB_URL", "WEB_PUBLIC_URL")}\"")
        buildConfigField("String", "PELLICULE_URL", "\"${urlFront("VITE_PELLICULE_URL", "PELLICULE_PUBLIC_URL")}\"")
    }
    buildTypes {
        getByName("debug") {
            manifestPlaceholders["usesCleartextTraffic"] = "true"
            isDebuggable = true
            isJniDebuggable = true
            isMinifyEnabled = false
            packaging {
                jniLibs.keepDebugSymbols.add("*/arm64-v8a/*.so")
                jniLibs.keepDebugSymbols.add("*/armeabi-v7a/*.so")
                jniLibs.keepDebugSymbols.add("*/x86/*.so")
                jniLibs.keepDebugSymbols.add("*/x86_64/*.so")
            }
        }
        getByName("release") {
            optimization {
               enable = true
            }
            proguardFiles(
                *fileTree(".") {
                  include("**/*.pro")
                  exclude("build/**")
                }.files.toTypedArray()
            )
        }
    }
    if (playStore) {
        sourceSets.getByName("release").manifest.srcFile("src/play/AndroidManifest.xml")
        sourceSets.getByName("release").jniLibs.directories.add("src/play/jniLibs")
        packaging.jniLibs.useLegacyPackaging = true
        packaging.jniLibs.keepDebugSymbols.clear()
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
    buildFeatures {
        buildConfig = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

rust {
    rootDirRel = "../../../"
}

dependencies {
    implementation("androidx.webkit:webkit:1.14.0")
    implementation(platform("com.google.firebase:firebase-bom:34.0.0"))
    implementation("com.google.firebase:firebase-messaging")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.credentials:credentials:1.6.0")
    implementation("androidx.credentials:credentials-play-services-auth:1.6.0")
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-process:2.10.0")
    implementation("com.google.android.gms:play-services-cast-framework:22.1.0")
    implementation("androidx.mediarouter:mediarouter:1.8.1")
    // mode conduite : reconnaissance vocale hors ligne (aucun service Google)
    implementation("com.alphacephei:vosk-android:0.3.75")
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test.ext:junit:1.1.4")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.5.0")
}

apply(from = file("tauri.build.gradle.kts"))

// Push FCM : google-services.json (console Firebase) n'est pas dans le dépôt ; sans lui l'app se construit, sans push.
if (file("google-services.json").exists()) apply(plugin = "com.google.gms.google-services")
