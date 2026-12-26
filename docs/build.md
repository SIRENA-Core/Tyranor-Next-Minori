# 本地构建与检查

[按改动选择检查](../AGENTS.md#6-按改动范围检查与交付) · [设备验收](porting-guide.md#4-构建检查与设备验收) · [CI 配置](../.github/workflows/build.yml)

以下命令从仓库根目录在 Windows 上用 PowerShell 7 执行。按需选择命令，逐条确认退出码为 0。16 GB 内存预算下串行执行 Cargo、Gradle 和设备测试。文档检查只需 Git 和 Python 3。

## 文档与样本表

```powershell
python tools/check-samples-order.py
git diff --check
git diff --cached --check
git status --short
```

检查样本总数、年份与组内日期升序、版本列有值。脚本无法核实名称、渠道、日期来源或实测范围。逐一检查改动的相对链接、标题锚点、源码路径和命令参数，别漏掉未跟踪的新文档。

## Rust 与跨平台检查

使用 Rust stable 和 Windows 原生编译工具链。WASM 构建需已安装 `wasm32-unknown-unknown` target。

```powershell
cargo test --workspace --locked -j 2
cargo build -p eden --locked -j 2
cargo build -p eden-web --target wasm32-unknown-unknown --locked -j 2
```

核对各测试组的失败数和跳过项。Windows 与 WASM 编译分别检查桌面程序和浏览器后端，不能证明运行时画面或设备兼容。

## 启动契约测试

JDK 17 的 `javac` 与 `java` 需在 PATH。测试以合成目录为输入，无需 Android SDK。保留三条测试输出，分别检查身份推导、新旧请求解析，以及存档目录、迁移和回退；Windows 上测不到只读目录，由 CI 的 Linux 任务补测。

```powershell
javac -encoding UTF-8 -d target/profile-tests -sourcepath android/app/src/main/java android/tests/MinoriProfileTest.java android/tests/MinoriLaunchRequestTest.java android/tests/MinoriSaveDirTest.java
java -cp target/profile-tests MinoriProfileTest target/profile-fixtures
java -cp target/profile-tests com.tyranor.next.minori.MinoriLaunchRequestTest
java -cp target/profile-tests MinoriSaveDirTest target/save-dir-fixtures
```

检查设置合并还要跑 Rust 测试，见 [launch_settings.rs](../crates/game/src/launch_settings.rs)。JVM 测试不覆盖系统权限、后台进程或 TYN 扫描。

## Android 双架构构建

使用 JDK 17、Rust stable（`aarch64-linux-android`、`x86_64-linux-android`）、cargo-ndk 4.1.2、SDK platform 36、build-tools 36.0.0、NDK 27.3.13750724。用仓库 wrapper（Gradle 9.5.1、AGP 9.2.1）。工程关闭 SDK 自动下载，先配置 `ANDROID_HOME`。仅缺组件时用已配置的 SDK 命令行工具和 Rust 工具链安装对应项。

```powershell
sdkmanager 'ndk;27.3.13750724' 'platforms;android-36' 'build-tools;36.0.0'
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk --version 4.1.2 --locked -j 2
```

构建时在当前会话指定 NDK。

```powershell
$env:ANDROID_NDK_HOME = Join-Path $env:ANDROID_HOME 'ndk/27.3.13750724'
./tools/build-android.ps1 -Release
```

[构建脚本](../tools/build-android.ps1)的 `-Release` 只控制 Rust 优化。脚本先生成 `android/app/src/main/jniLibs/<ABI>/libminori.so`，移除 cargo-ndk 提供的重复 libc++，再由 Gradle 打包 Debug 和 Release。[应用配置](../android/app/build.gradle.kts)的 `verifyNative` 要求两套库齐全，`stageVlcNative` 从 LibVLC AAR 提取原生库，`stageNotices` 收集许可文件。

只有两套原生库与当前源码、依赖、工具链一致，且只改 Java 或 Android 资源时，才可复用库并单跑 `./gradlew.bat -p android assembleDebug --no-daemon --max-workers=2`。缺库或版本存疑时重新跑完整脚本，不绕过检查。

输出在 `android/app/build/outputs/apk/`，检查 `debug/app-debug.apk`（本地调试签名）、`release/app-release-unsigned.apk`（未签名）和包内两种 ABI。默认包名与正式版相同，测试前确认签名和数据隔离，禁止卸载正式版解决冲突。并存测试须让配套 TYN 指向测试宿主，临时包名改动不提交。

## 发布边界

推送 main 会触发常规 CI。正式发布须另获明确授权，从 main 手动运行 **Build and test**，传入未使用的 `release_tag`（`v主版本.次版本.修订号`）。核对递增的 versionCode、与标签对应的 versionName 和 [CHANGELOG](../CHANGELOG.md) 同版本二级标题。工作流截取该段发布说明，签名、验签并发布 `Tyranor-Next-Minori.apk`、`SHA256SUMS.txt`、`LICENSE`、`NOTICE`。复核标签、资产与校验值，不分发本机构建。

### 作为嵌入式核心

原 Windows、Android 和 Web 构建保留默认 `player` 功能。原生 Rust 宿主单独依赖 `eden-engine` 时可关闭默认功能。该模式下 `Engine::assemble(services)` 只接收服务，不需要窗口、wgpu 或 CPAL。不要在同一依赖图对同一个包同时启用 player，Cargo 会合并功能。

宿主注入 Vfs、NativeResourceStore、字体、设置及独立的 StorageBackend。可选用 MemoryStorage、NullAudio 和 NullVideoBackend。使用 `CpalAudio::pull_backend` 时由宿主通过 `pull` 拉取 48 kHz 双声道 PCM。调用 `input`、`advance_time` 后用 `compose_frame` 取得逻辑图层、转场和字形坐标，图集从 Engine::atlas 获取，纹理由宿主管理。原生存档请求交给注入的存储，手动档不生成 GPU 缩略图。宿主需要自行处理平台请求和影片。

```sh
cargo test --locked -p eden-engine --no-default-features -j 2
cargo tree --locked -p eden-engine --no-default-features --edges normal
```
