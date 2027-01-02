import com.android.build.api.artifact.ScopedArtifact
import com.android.build.api.variant.BuildConfigField
import com.android.build.api.variant.ScopedArtifacts
import groovy.json.JsonSlurper

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.androidx.baselineprofile)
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
val pushRelayUrl = providers.gradleProperty("ORTZI_PUSH_RELAY_URL")
    .orElse(providers.environmentVariable("ORTZI_PUSH_RELAY_URL"))
    .orElse("")
    .get()
    .trim()
val withoutPush = providers.gradleProperty("ortziWithoutPush").isPresent
val googleServicesFile: File? = if (withoutPush) {
    null
} else {
    listOfNotNull(
        file("google-services.json"),
        providers.environmentVariable("ORTZI_GOOGLE_SERVICES_JSON").orNull?.takeIf { it.isNotBlank() }?.let(::file),
        file("${System.getProperty("user.home")}/.config/ortzi/google-services.json"),
    ).firstOrNull { it.isFile }
}

// `-PortziShrunkTest` builds the release for the phone tests on an emulator (`just android-shrunk-test`).
val shrunkTest = providers.gradleProperty("ortziShrunkTest").isPresent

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

    if (shrunkTest) testBuildType = "release"

    buildTypes {
        debug {
            applicationIdSuffix = ".debug"
            buildConfigField("Boolean", "SELF_UPDATE_ENABLED", "false")
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // What phones run. An emulator takes the debug build.
            //noinspection ChromeOsAbiSupport
            ndk.abiFilters += "arm64-v8a"
            buildConfigField("Boolean", "SELF_UPDATE_ENABLED", "true")
            signingConfig = signingConfigs.findByName("release")

            // Where the build that is tested differs from the one that is shipped.
            if (shrunkTest) {
                // It takes the place of the debug build on the emulator, as the recipes expect.
                applicationIdSuffix = ".debug"
                signingConfig = signingConfigs.getByName("debug")
                ndk.abiFilters += "x86_64"
                // The tests start from a phone that looks for no update of its own.
                buildConfigField("Boolean", "SELF_UPDATE_ENABLED", "false")
                // What the tests call must stay in the app: `shrunkTestKeepRules` below writes it.
                proguardFiles(layout.buildDirectory.file("shrunk-test/keep.pro"))
                testProguardFiles("proguard-test-apk.pro")
            }
        }
    }

    sourceSets {
        getByName("main") {
            kotlin.directories.add("src/generated/kotlin")
            // The provider marks, one folder with the desktop app.
            assets.directories.add("../../assets")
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
            // Several JVMs halve the time on a large machine. Each one starts an Android of its own.
            test.maxParallelForks = (Runtime.getRuntime().availableProcessors() / 4).coerceIn(1, 4)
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

// Generates Firebase string resources from google-services.json when present at build time.
// Without the file the task writes an empty <resources/> so builds without Firebase still pass.
abstract class GenerateGoogleServicesRes : DefaultTask() {
    @get:InputFile
    @get:Optional
    abstract val googleServices: RegularFileProperty

    @get:Input
    abstract val appId: Property<String>

    @get:OutputDirectory
    abstract val resDir: DirectoryProperty

    @TaskAction
    fun generate() {
        val valuesDir = resDir.dir("values").get().asFile
        valuesDir.mkdirs()
        val out = valuesDir.resolve("google_services.xml")
        val file = googleServices.orNull?.asFile
        if (file == null || !file.isFile) {
            out.writeText("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources />\n")
            return
        }
        val entries = parseFirebaseStrings(file, appId.get())
        val xml = buildString {
            appendLine("<?xml version=\"1.0\" encoding=\"utf-8\"?>")
            appendLine("<resources>")
            for ((k, v) in entries) {
                val escaped = v.replace("&", "&amp;")
                    .replace("<", "&lt;")
                    .replace(">", "&gt;")
                    .replace("\"", "\\\"")
                    .replace("'", "\\'")
                appendLine("    <string name=\"$k\" translatable=\"false\">$escaped</string>")
            }
            appendLine("</resources>")
        }
        out.writeText(xml)
    }

    companion object {
        @Suppress("UNCHECKED_CAST")
        fun parseFirebaseStrings(file: File, applicationId: String): Map<String, String> {
            val root = JsonSlurper().parse(file) as? Map<String, Any?> ?: return emptyMap()
            val projectInfo = root["project_info"] as? Map<String, Any?> ?: return emptyMap()
            val clients = root["client"] as? List<Map<String, Any?>> ?: return emptyMap()
            val client = clients.firstOrNull { entry ->
                val info = entry["client_info"] as? Map<String, Any?>
                val androidInfo = info?.get("android_client_info") as? Map<String, Any?>
                androidInfo?.get("package_name") == applicationId
            } ?: return emptyMap()
            val clientInfo = client["client_info"] as? Map<String, Any?> ?: return emptyMap()
            val apiKeys = client["api_key"] as? List<Map<String, Any?>> ?: emptyList()
            val apiKey = apiKeys.firstOrNull()?.get("current_key") as? String
            val appId = clientInfo["mobilesdk_app_id"] as? String
            val projectId = projectInfo["project_id"] as? String
            val projectNumber = projectInfo["project_number"] as? String
            val storageBucket = projectInfo["storage_bucket"] as? String
            if (appId.isNullOrBlank() || apiKey.isNullOrBlank() || projectId.isNullOrBlank()) {
                return emptyMap()
            }
            return buildMap {
                put("google_app_id", appId)
                put("google_api_key", apiKey)
                put("google_crash_reporting_api_key", apiKey)
                put("project_id", projectId)
                if (!projectNumber.isNullOrBlank()) put("gcm_defaultSenderId", projectNumber)
                if (!storageBucket.isNullOrBlank()) put("google_storage_bucket", storageBucket)
            }
        }
    }
}

androidComponents.onVariants { variant ->
    val task = tasks.register<CopyChangelog>("${variant.name}Changelog") {
        changelog.set(rootProject.file("../changelog.json"))
    }
    variant.sources.assets?.addGeneratedSourceDirectory(task, CopyChangelog::assets)

    val variantAppId = variant.applicationId.get()
    val hasFirebase = googleServicesFile != null &&
        GenerateGoogleServicesRes.parseFirebaseStrings(googleServicesFile, variantAppId).isNotEmpty()
    val escapedRelay = pushRelayUrl.replace("\\", "\\\\").replace("\"", "\\\"")
    variant.buildConfigFields?.put(
        "PUSH_RELAY_URL",
        BuildConfigField("String", "\"$escapedRelay\"", "Build-time push relay origin"),
    )
    variant.buildConfigFields?.put(
        "PUSH_FIREBASE_CONFIGURED",
        BuildConfigField("Boolean", hasFirebase.toString(), "Whether google-services.json matched this variant"),
    )
    val gsTask = tasks.register<GenerateGoogleServicesRes>("${variant.name}GoogleServicesRes") {
        appId.set(variantAppId)
        if (googleServicesFile != null) {
            googleServices.set(googleServicesFile)
        }
    }
    variant.sources.res?.addGeneratedSourceDirectory(gsTask, GenerateGoogleServicesRes::resDir)
}

baselineProfile {
    // The profile is made by hand (`just android-profile`) and kept in the repository, so that a
    // release build needs no device.
    automaticGenerationDuringBuild = false
}

// The builds that the profile is made from run on the emulator, which is x86_64.
androidComponents.finalizeDsl { app ->
    app.buildTypes.matching { it.name.startsWith("nonMinified") || it.name.startsWith("benchmark") }
        .configureEach {
            ndk.abiFilters += "x86_64"
            signingConfig = app.signingConfigs.getByName("debug")
        }
}

// The keep rules that only the shrunk test build adds (`just android-shrunk-test`): the app code that the
// tests call, as R8's tracer reads it from what the debug tests refer to in the debug app. Rules for the
// bindings and for JNA are left out, so that a product rule which misses one fails the tests.
val r8Tracer = configurations.create("r8Tracer")

abstract class ShrunkTestKeepRules : DefaultTask() {
    @get:Inject abstract val execOperations: ExecOperations
    @get:Classpath abstract val tracer: ConfigurableFileCollection
    @get:Classpath abstract val libraries: ConfigurableFileCollection
    @get:InputFiles abstract val appJars: ListProperty<RegularFile>
    @get:InputFiles abstract val appFolders: ListProperty<Directory>
    @get:InputFiles abstract val testJars: ListProperty<RegularFile>
    @get:InputFiles abstract val testFolders: ListProperty<Directory>
    @get:OutputFile abstract val rules: RegularFileProperty

    @TaskAction
    fun write() {
        fun classes(jars: List<RegularFile>, folders: List<Directory>) = jars.map { it.asFile } +
            folders.flatMap { folder -> folder.asFile.walk().filter { it.extension == "class" }.toList() }
        val arguments = buildList {
            add("--keep-rules")
            libraries.forEach { addAll(listOf("--lib", it.path)) }
            classes(appJars.get(), appFolders.get()).forEach { addAll(listOf("--target", it.path)) }
            classes(testJars.get(), testFolders.get()).forEach { addAll(listOf("--source", it.path)) }
            addAll(listOf("--output", rules.get().asFile.path))
            // The test libraries name classes that Android has not got, on paths that no test takes.
            addAll(listOf("--map-diagnostics:MissingDefinitionsDiagnostic", "error", "info"))
        }
        val list = temporaryDir.resolve("arguments.txt").apply { writeText(arguments.joinToString("\n")) }
        execOperations.javaexec {
            classpath = tracer
            mainClass.set("com.android.tools.r8.tracereferences.TraceReferences")
            args("@${list.path}")
        }
        val product = Regex("""(?m)^-keep[^\n{]*\b(uniffi|com\.sun\.jna)\b[^\n{]*(\{[^}]*\})?\n""")
        val written = rules.get().asFile
        written.writeText(written.readText().replace(product, ""))
    }
}

androidComponents.onVariants(androidComponents.selector().withName("debug")) { variant ->
    // There is none in the shrunk build itself, which tests the release.
    val tests = variant.androidTest ?: return@onVariants
    val platform = androidComponents.sdkComponents.bootClasspath
    val write = tasks.register<ShrunkTestKeepRules>("shrunkTestKeepRules") {
        tracer.from(r8Tracer)
        libraries.from(platform)
        libraries.from(
            platform.map { jars ->
                jars.first().asFile.resolveSibling("optional").listFiles().orEmpty()
                    .filter { it.name.startsWith("android.test.") && it.extension == "jar" }
            },
        )
        rules.set(layout.buildDirectory.file("shrunk-test/keep.pro"))
    }
    variant.artifacts.forScope(ScopedArtifacts.Scope.ALL).use(write)
        .toGet(ScopedArtifact.CLASSES, ShrunkTestKeepRules::appJars, ShrunkTestKeepRules::appFolders)
    tests.artifacts.forScope(ScopedArtifacts.Scope.ALL).use(write)
        .toGet(ScopedArtifact.CLASSES, ShrunkTestKeepRules::testJars, ShrunkTestKeepRules::testFolders)
}

dependencies {
    // R8 as this version of the Android Gradle plugin carries it.
    r8Tracer("com.android.tools.build:builder:${libs.versions.agp.get()}") { isTransitive = false }
    // Installs the baseline profile: the APK comes from GitHub, and no store does it.
    implementation(libs.androidx.profileinstaller)
    baselineProfile(project(":baselineprofile"))
    // The empty activity that the tests draw into, which the debug build has.
    if (shrunkTest) releaseImplementation(libs.compose.ui.test.manifest)

    implementation(platform(libs.compose.bom))
    implementation(libs.compose.foundation)
    implementation(libs.compose.material3)
    implementation(libs.compose.ui)
    implementation(libs.activity.compose)
    implementation(libs.lifecycle.runtime.compose)
    implementation(libs.coroutines.android)
    implementation(platform(libs.firebase.bom))
    implementation(libs.firebase.messaging)
    implementation(libs.play.services.base)
    implementation(libs.androidx.webkit)
    implementation(libs.commonmark)
    implementation(libs.commonmark.ext.gfm.tables)
    implementation(libs.commonmark.ext.gfm.strikethrough)
    implementation(libs.commonmark.ext.task.list.items)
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
