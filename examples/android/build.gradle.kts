plugins {
    id("com.android.application") version "8.13.1"
}

val nativeLibraries = layout.buildDirectory.dir("generated/jniLibs").get().asFile
val impellerCache = System.getenv("IMPELLER_CACHE_DIR")?.let { file(it) }
    ?: file(".impeller_cache")

android {
    namespace = "org.crownos.preferences"
    compileSdk = 35
    defaultConfig {
        applicationId = "org.crownos.preferences"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "1.0"
    }
    buildTypes.getByName("debug") {
        applicationIdSuffix = ".smoke"
    }
    sourceSets["main"].jniLibs.srcDir(nativeLibraries)
}

val rustLibraries by tasks.registering(Exec::class) {
    environment("IMPELLER_CACHE_DIR", impellerCache.absolutePath)
    commandLine(
        "cargo", "ndk", "--platform", "26", "-t", "arm64-v8a", "-t", "x86_64",
        "-o", nativeLibraries.absolutePath, "build", "--locked", "--release"
    )
    doLast {
        for ((abi, arch) in mapOf("arm64-v8a" to "arm64", "x86_64" to "x64")) {
            val source = impellerCache.resolve("android_$arch/lib/libimpeller.so")
            source.copyTo(nativeLibraries.resolve("$abi/libimpeller.so"), overwrite = true)
        }
    }
}

tasks.named("preBuild").configure { dependsOn(rustLibraries) }
