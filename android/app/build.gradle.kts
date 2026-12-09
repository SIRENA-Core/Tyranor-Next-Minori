plugins { id("com.android.application") }
android {
    namespace = "com.tyranor.next.minori"
    compileSdk = 36
    buildToolsVersion = "36.0.0"
    ndkVersion = "27.3.13750724"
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
tasks.named("preBuild") { dependsOn(verifyNative) }
