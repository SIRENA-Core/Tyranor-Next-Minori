plugins { id("com.android.application") }
val vlcNative by configurations.creating
dependencies { add(vlcNative.name, "org.videolan.android:libvlc-all:3.7.5@aar") { isTransitive = false } }
val stageVlcNative = tasks.register<Sync>("stageVlcNative") {
    from(provider { zipTree(vlcNative.singleFile) }) {
        include("jni/arm64-v8a/*.so", "jni/x86_64/*.so")
        eachFile { path = path.removePrefix("jni/") }
        includeEmptyDirs = false
    }
    into(layout.buildDirectory.dir("generated/vlc-jni"))
}
val stageNotices = tasks.register<Sync>("stageNotices") {
    from(rootDir.resolve("../LICENSE"), rootDir.resolve("../NOTICE"), rootDir.resolve("../docs/third-party.md"))
    into(layout.buildDirectory.dir("generated/notices/licenses"))
}
android {
    namespace = "com.tyranor.next.minori"
    compileSdk = 36
    buildToolsVersion = "36.0.0"
    ndkVersion = "27.3.13750724"
    sourceSets.getByName("main").jniLibs.srcDir(layout.buildDirectory.dir("generated/vlc-jni").get().asFile)
    sourceSets.getByName("main").assets.srcDir(layout.buildDirectory.dir("generated/notices").get().asFile)
    defaultConfig {
        applicationId = "com.tyranor.next.minori"
        minSdk = 30
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0-dev"
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }
    buildTypes { release { isMinifyEnabled = false } }
}
val verifyNative = tasks.register("verifyNative") {
    doLast {
        for (abi in listOf("arm64-v8a", "x86_64")) {
            check(file("src/main/jniLibs/$abi/libminori.so").isFile) {
                "Missing $abi/libminori.so; run tools/build-android.ps1 first"
            }
        }
    }
}
tasks.named("preBuild") { dependsOn(verifyNative, stageVlcNative, stageNotices) }
