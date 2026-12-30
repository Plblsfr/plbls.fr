import groovy.json.JsonSlurper
import java.util.Properties

plugins {
  id("com.android.application")
}

val plblsEnv = Properties().apply { rootProject.file("../../../plbls.env").inputStream().use(::load) }

fun reglage(cle: String): String = providers.environmentVariable(cle).orNull ?: plblsEnv.getProperty(cle) ?: error("$cle : absente de plbls.env")

val version = (JsonSlurper().parse(rootProject.file("../../../.version")) as Map<*, *>)["taniere-app"]?.toString() ?: "0.0.0"

val cle = providers.environmentVariable("TANIERE_KEYSTORE")

android {
  namespace = "fr.plbls.taniere"
  compileSdk = 37
  defaultConfig {
    applicationId = "fr.plbls.taniere"
    minSdk = 30
    targetSdk = 37
    versionCode = providers.gradleProperty("versionCode").getOrElse("1").toInt()
    versionName = version
    listOf("TANIERE_URL", "GATEWAY_URL", "KEYCLOAK_ISSUER").forEach { buildConfigField("String", it, "\"${reglage(it)}\"") }
    listOf("TANIERE_APPLI_ATTENTE_SECONDES", "TANIERE_APPLI_VERROU_SECONDES").forEach { buildConfigField("long", it, "${reglage(it).toLong()}L") }
  }
  signingConfigs {
    if (cle.isPresent) {
      create("release") {
        storeFile = file(cle.get())
        storePassword = providers.environmentVariable("TANIERE_KEYSTORE_PASSWORD").get()
        keyAlias = "taniere"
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
  implementation("androidx.core:core-ktx:1.20.0")
  implementation("androidx.webkit:webkit:1.18.0")
  testImplementation("junit:junit:4.13.2")
}
