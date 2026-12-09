# Tyranor Next Minori

源自 [luoyily/ReMinori](https://github.com/luoyily/ReMinori) 的 Rust Minori 引擎，由 SIRENA-Core 独立维护，并为 Tyranor Next 提供 Android 外置宿主。本项目保留原提交历史、LICENSE 和作者署名；后续直接修改源码，不依赖上游更新、不维护补丁同步链路。

**当前是 0.1.0-dev 开发版本，尚未完整通关验收。** Windows / WASM 与 Android 双 ABI 构建、单测和 CI 已通过。MuMu Android 15 / x86_64 已验证中日文正文、OP 完整播放、存读档、设置保留和前后台恢复；中文连续快进至 `b005.sc`，约 13 分钟运行未见崩溃。结尾视频、二周目视频跳过、完整结局与 ARM64 真机尚未验证，不应宣传为全部兼容。详见 [开发状态](docs/development-status.md) 与 [验收记录](docs/validation.md)。

## 构建

需要 Rust stable、Android SDK 36 / build-tools 36.0.0、NDK 27.3、JDK 17。Rust targets：aarch64-linux-android、x86_64-linux-android、wasm32-unknown-unknown；cargo-ndk 4.1.2。工具与缓存建议放 D 盘，工作区内 target 与 Gradle build 目录不入库。

```powershell
cargo test --workspace --locked -j 2
cargo build -p eden --locked -j 2
# Android 原生库与 APK 串行构建
./tools/build-android.ps1
# 原生库也使用 release 优化
./tools/build-android.ps1 -Release
```

APK 位于 android/app/build/outputs/apk/。debug 使用本机调试签名；release 不签名。项目不生成正式签名密钥、不自动发 Release、不打 tag。

包名 com.tyranor.next.minori，Android 11+，arm64-v8a / x86_64。只通过 TYN 的 Intent 启动，无桌面启动图标。游戏资源由用户自备，直接读取传入目录，不复制整套游戏、不写游戏目录。

[启动契约与主 App 接入说明](docs/tyn-integration.md) · [原 ReMinori 文档](docs/ReMinori-README.md) · [变更记录](CHANGELOG.md) · [署名与许可](NOTICE)

本项目使用 AGPL-3.0（见 LICENSE）。不包含或分发任何游戏资源。
