param([switch]$Release)
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $buildArgs = @('ndk', '-t', 'arm64-v8a', '-t', 'x86_64', '--platform', '30', '--link-libcxx-shared', '-o', 'android/app/src/main/jniLibs', 'build', '-p', 'eden', '--lib', '-j', '2')
    if ($Release) { $buildArgs += '--release' }
    & cargo @buildArgs
    if ($LASTEXITCODE -ne 0) { throw 'Native Android build failed' }
    # VLC supplies a newer compatible libc++ runtime for both VLC and Oboe.
    foreach ($abi in @('arm64-v8a', 'x86_64')) {
        Remove-Item -LiteralPath "android/app/src/main/jniLibs/$abi/libc++_shared.so" -ErrorAction SilentlyContinue
    }
    & ./gradlew.bat -p android assembleDebug assembleRelease --no-daemon --max-workers=2
    if ($LASTEXITCODE -ne 0) { throw 'Android APK build failed' }
} finally { Pop-Location }
