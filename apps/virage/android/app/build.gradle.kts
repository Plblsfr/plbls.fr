import groovy.json.JsonSlurper
import java.util.Properties

plugins {
  id("com.android.application")
}

val plblsEnv = Properties().apply { rootProject.file("../../../plbls.env").inputStream().use(::load) }

fun adresse(cle: String) = providers.environmentVariable(cle).orNull ?: plblsEnv.getProperty(cle)

val version = (JsonSlurper().parse(rootProject.file("../../../.version")) as Map<*, *>)["virage"]?.toString() ?: "0.0.0"

val cle = providers.environmentVariable("VIRAGE_KEYSTORE")

android {
  namespace = "fr.plbls.virage"
  compileSdk = 37
  ndkVersion = "28.2.13676358"
  defaultConfig {
    applicationId = "fr.plbls.virage"
    minSdk = 29
    targetSdk = 37
    versionCode = providers.gradleProperty("versionCode").getOrElse("1").toInt()
    versionName = version
    testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    listOf("KEYCLOAK_ISSUER" to "KEYCLOAK_ISSUER", "ESCALE_URL" to "ESCALE_PUBLIC_URL", "SABLIER_URL" to "SABLIER_PUBLIC_URL", "GEOPF_URL" to "GEOPF_URL").forEach { (nom, source) ->
      buildConfigField("String", nom, "\"${adresse(source)}\"")
    }
    ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
  }
  signingConfigs {
    if (cle.isPresent) {
      create("release") {
        storeFile = file(cle.get())
        storePassword = providers.environmentVariable("VIRAGE_KEYSTORE_PASSWORD").get()
        keyAlias = "virage"
        keyPassword = storePassword
      }
    }
  }
  buildTypes {
    release { signingConfig = signingConfigs.findByName("release") }
  }
  buildFeatures { buildConfig = true }
  compileOptions {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
  }
}

dependencies {
  implementation("androidx.activity:activity-ktx:1.13.0")
  implementation("androidx.car.app:app:1.8.0")
  implementation("androidx.car.app:app-projected:1.8.0")
  implementation("androidx.core:core-ktx:1.20.0")
  implementation("androidx.lifecycle:lifecycle-service:2.11.1")
  implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.11.1")
  implementation("androidx.lifecycle:lifecycle-viewmodel-ktx:2.11.1")
  implementation("io.github.rallista:valhalla-mobile:0.6.6")
  implementation("org.maplibre.gl:android-sdk:13.8.1")
  testImplementation("junit:junit:4.13.2")
  testImplementation("org.json:json:20261213")
  androidTestImplementation("androidx.car.app:app-testing:1.8.0") {
    exclude(group = "org.robolectric")
  }
  androidTestImplementation("androidx.test.ext:junit:1.3.0")
  androidTestImplementation("androidx.test:runner:1.7.0")
}
