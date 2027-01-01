plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

// Each build of a newer commit must install as an update over the one before it, and "App info"
// must say which build is installed. So the version code is the count of commits, and the version
// name carries the short commit. Without git (a source archive), both fall back.
fun git(vararg args: String): String = runCatching {
    providers.exec {
        commandLine("git", *args)
        isIgnoreExitValue = true
    }.standardOutput.asText.get().trim()
}.getOrDefault("")

val commitCount = git("rev-list", "--count", "HEAD").toIntOrNull() ?: 1
val commitName = git("rev-parse", "--short", "HEAD")

// A release is named by its tag (`-PortziVersion=1.2.3`). Its keystore is the owner's and only the
// release workflow has it: without it `assembleRelease` makes an unsigned APK.
val releaseVersion = providers.gradleProperty("ortziVersion").orNull
val releasesUrl = providers.gradleProperty("ortziReleasesUrl")
    .orElse("https://api.github.com/repos/uesteibar/ortzi/releases?per_page=30")
    .get()
val keystorePath = providers.environmentVariable("ANDROID_KEYSTORE_PATH").orNull

android {
    namespace = "com.uesteibar.ortzi"
    compileSdk = 37

    defaultConfig {
        applicationId = "com.uesteibar.ortzi"
        minSdk = 28
        targetSdk = 37
        versionCode = commitCount
        versionName = releaseVersion
            ?: if (commitName.isEmpty()) "0.1.0" else "0.1.0 ($commitName)"
        buildConfigField("String", "RELEASES_URL", "\"$releasesUrl\"")
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        testInstrumentationRunnerArguments["clearPackageData"] = "true"
    }

    signingConfigs {
        if (keystorePath != null) {
            create("release") {
                storeFile = file(keystorePath)
                storePassword = providers.environmentVariable("ANDROID_KEYSTORE_PASSWORD").orNull
                keyAlias = providers.environmentVariable("ANDROID_KEY_ALIAS").orNull
                keyPassword = providers.environmentVariable("ANDROID_KEY_PASSWORD").orNull
            }
        }
    }

    buildTypes {
        debug {
            applicationIdSuffix = ".debug"
            buildConfigField("Boolean", "SELF_UPDATE_ENABLED", "false")
        }
        release {
            buildConfigField("Boolean", "SELF_UPDATE_ENABLED", "true")
            signingConfig = signingConfigs.findByName("release")
        }
    }

    sourceSets {
        getByName("main") {
            kotlin.directories.add("src/generated/kotlin")
        }
        // What the screen tests of the JVM and of the emulator both use.
        getByName("test") {
            kotlin.directories.add("src/sharedTest/java")
            // The pictures of the emulator tests.
            resources.directories.add("src/androidTest/assets")
        }
        getByName("androidTest") {
            kotlin.directories.add("src/sharedTest/java")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    testOptions {
        execution = "ANDROIDX_TEST_ORCHESTRATOR"
        unitTests.isReturnDefaultValues = true
        unitTests.isIncludeAndroidResources = true
        unitTests.all { test ->
            // The screen tests load the core that cargo built for this machine (`just android-lib`).
            val cargoTarget = providers.environmentVariable("CARGO_TARGET_DIR").getOrElse("target")
            val hostCore = rootProject.file("..").resolve(cargoTarget).resolve("debug")
            test.systemProperty("jna.library.path", hostCore.absolutePath)
            // A changed core must run the tests again, also when no Kotlin file changed.
            test.inputs.files(fileTree(hostCore) { include("libortzi_core.so", "libortzi_core.dylib") })
                .withPropertyName("hostCore")
                .withPathSensitivity(PathSensitivity.NONE)
            test.maxHeapSize = "3g"
        }
    }

    packaging {
        resources.excludes += setOf(
            "/META-INF/{AL2.0,LGPL2.1}",
            "/META-INF/versions/9/OSGI-INF/MANIFEST.MF",
        )
    }

    lint {
        warningsAsErrors = false
        abortOnError = true
    }
}

// The changelog of the repository is in the APK, as the asset `changelog.json`.
abstract class CopyChangelog : DefaultTask() {
    @get:InputFile
    abstract val changelog: RegularFileProperty

    @get:OutputDirectory
    abstract val assets: DirectoryProperty

    @TaskAction
    fun copy() {
        changelog.get().asFile.copyTo(assets.file("changelog.json").get().asFile, overwrite = true)
    }
}

androidComponents.onVariants { variant ->
    val task = tasks.register<CopyChangelog>("${variant.name}Changelog") {
        changelog.set(rootProject.file("../changelog.json"))
    }
    variant.sources.assets?.addGeneratedSourceDirectory(task, CopyChangelog::assets)
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.foundation)
    implementation(libs.compose.material3)
    implementation(libs.compose.ui)
    implementation(libs.activity.compose)
    implementation(libs.lifecycle.runtime.compose)
    implementation(libs.coroutines.android)
    implementation(libs.commonmark)
    implementation(libs.commonmark.ext.gfm.tables)
    implementation(libs.commonmark.ext.gfm.strikethrough)
    implementation(libs.jna.aar) {
        artifact {
            type = "aar"
        }
    }

    testImplementation(libs.junit)
    testImplementation(libs.jna.aar)
    testImplementation(platform(libs.compose.bom))
    testImplementation(libs.compose.ui.test.junit4)
    testImplementation(libs.androidx.test.core)
    testImplementation(libs.androidx.test.ext.junit)
    testImplementation(libs.androidx.test.espresso.core)
    testImplementation(libs.robolectric)

    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.ui.test.junit4)
    androidTestImplementation(libs.androidx.test.ext.junit)
    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.androidx.test.espresso.core)
    androidTestUtil(libs.androidx.test.orchestrator)
    debugImplementation(libs.compose.ui.test.manifest)
}
