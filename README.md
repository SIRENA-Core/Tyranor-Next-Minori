# Tyranor-Next-Minori

为 [`Tyranor-Next`](https://github.com/SIRENA-Core/Tyranor-Next)（下称 TYN）提供 **Minori** 引擎（PAZ 封包）的 Android 外置宿主 APK。引擎是 Rust 实现，源自 [`luoyily/ReMinori`](https://github.com/luoyily/ReMinori)。

当前版本为 `0.3.0`（versionCode 3）。

## 仓库结构

```text
Tyranor-Next-Minori/
├── crates/
│   ├── formats/        # PAZ、脚本、字幕等格式解析与密钥方案
│   ├── vm/             # 脚本虚拟机
│   ├── engine/         # 渲染、音频、界面、汉化挂载
│   ├── game/           # 程序入口、Android 原生层、屏上快捷栏
│   ├── tools/          # eden-paz、minori-probe 等只读诊断工具
│   └── web/            # WASM 后端
├── android/            # Java 宿主层、Gradle 工程与 JVM 契约测试
├── tools/              # Android 构建脚本、字体生成脚本、样本排序检查
├── docs/               # 启动协议、兼容范围、验收记录
├── .github/workflows/  # Windows / WASM / Android CI
└── LICENSE / NOTICE / AGENTS.md
```

## 与上游的关系

本仓库由 SIRENA-Core 独立维护：保留上游的提交历史、署名和 AGPL-3.0 协议，之后直接改源码，不再同步上游，也不维护补丁。

## 与 Tyranor Next 的启动契约

宿主没有桌面图标，只接受 TYN 的显式启动。

| 字段 | 约定值 / 说明 |
| :--- | :--- |
| 包名 | `com.tyranor.next.minori` |
| 启动 Activity（`exported=true`） | `com.tyranor.next.minori.MinoriLaunchActivity` |
| 运行 Activity（`exported=false`） | `com.tyranor.next.minori.MinoriActivity`（`process=":game"`） |
| Intent Action | `com.tyranor.next.minori.action.RUN` |
| `com.tyranor.next.extra.PROTOCOL_VERSION` | `int`，当前为 `1` |
| `com.tyranor.next.extra.ENGINE` | `string`，固定 `minori` |
| `com.tyranor.next.extra.GAME_ID` | `string`，游戏库条目标识，只用于日志 |
| `com.tyranor.next.extra.GAME_NAME` | `string`，显示名 |
| `com.tyranor.next.extra.GAME_DIR` | `string`，游戏目录绝对路径 |
| `com.tyranor.next.extra.SETTINGS_JSON` | `string`，见下表 |
| `com.tyranor.next.extra.LOCALE` | `string`，主 App 界面语言，只影响宿主的提示弹窗 |

作品身份、密钥、入口脚本和存档目录都由宿主从游戏数据推导。完整规则、旧参数（versionCode 2）兼容和调试方法见 [TYN 集成说明](docs/tyn-integration.md)。

### 下发设置项（`SETTINGS_JSON`）

除 `gameLanguage` 外，没下发的项保留游戏内现值。超出 `0..100` 的整数按边界值处理，类型不对的字段会被忽略。

| JSON 键 | 类型与取值 | 说明 |
| :--- | :--- | :--- |
| `gameLanguage` | `"auto"` / `"ja"` / `"zh-CN"` | 缺省按 `auto` |
| `textSpeed` / `readTextSpeed` / `autoSpeed` | 整数 `0..100` | 未读 / 已读 / 自动播放速度，越大越快 |
| `bgmVolume` / `voiceVolume` / `seVolume` | 整数 `0..100` | 下发时同时解除对应静音 |
| `stopVoiceOnAdvance` | `boolean` | 推进时停止语音 |
| `screenEffects` | `boolean` | 画面效果 |
| `spriteAnimation` | `boolean` | 立绘动画 |
| `quickBar` | `boolean` | [屏上快捷栏](docs/quickbar.md) |

## 在 TYN 里使用

请使用已接入 Minori 的 TYN 版本。

1. 从本仓库的正式 Release 安装 `Tyranor-Next-Minori.apk`，也可在 TYN 里下载。
2. 在 TYN 里扫描游戏目录。目录根下有 `scr.paz`，另有至少两个核心封包（`bg`、`sys`、`bgm`、`voice`、`se`、`mov`、`st`）且头部对得上，就识别为 Minori。TYN 不维护作品清单。
3. 启动游戏。第一次启动时宿主会请求“所有文件访问权限”，授权后返回即可。
4. 在 TYN 里改过的设置会在下次启动时下发。游戏还挂在后台时，参数有变化会重启游戏进程（没存档的进度会丢），没变化就直接回到原画面。游戏语言默认 `auto`：目录里有可用的汉化数据就用汉化版，否则用原版。

游戏目录必须在可共享存储里（不能在 `Android/data`、`Android/obb`），宿主只读不写。存档放在宿主私有目录，按游戏目录区分；移动游戏目录会得到一个新的存档位置。

## 支持的封包与汉化

| 形态 | 状态 |
| :--- | :--- |
| PAZ v1 / v2 | 支持；需要对应的密钥方案已收录 |
| PAZ v0 | 已实现，只用合成数据测过 |
| 分卷（`.paz` + `.pazA`…`.pazZ`） | 支持 |
| 汉化覆盖层 PAZ（`*_cn.paz` 或 `cn*.paz`） | 支持，缺的条目回退原版；含 FUYINPAK 背景包和 `name.acr` 姓名表 |
| MoleBox / STELPACK 汉化包（`.mys`） | 支持静态读取，不运行 Windows 程序 |

密钥方案来自 GARbro，收录情况见 [PAZ 兼容范围](docs/paz-compatibility.md)。收录密钥只代表能解开封包，不代表能玩。发现汉化数据但校验失败时会明确报错，不会悄悄换成日文。

## 已验证样本

在 MuMu 模拟器（Android 15 / `x86_64`）上做过原版和汉化两种模式的功能与界面检查，没有通关。

按原版（日文版）发售日排列。「ソレヨリノ前奏詩 プロローグ」是 BugBug 2015 年 7 月号附送的「アペンドH」，按该刊发售日记。

### 2009 年

| 作品 | 发售日 | 封包 | 汉化形态 |
| :--- | :--- | :--- | :--- |
| eden\* | 2009-09-18 | v1 | `*_cn.paz` |

### 2012 年

| 作品 | 发售日 | 封包 | 汉化形态 |
| :--- | :--- | :--- | :--- |
| 夏空のペルセウス（夏空的英仙座） | 2012-12-21 | v2，分卷 | `.mys` |

### 2015 年

| 作品 | 发售日 | 封包 | 汉化形态 |
| :--- | :--- | :--- | :--- |
| ソレヨリノ前奏詩（永不落幕的前奏诗） | 2015-02-27 | v2，分卷 | `cn*.paz` + FUYINPAK + `name.acr` |
| ソレヨリノ前奏詩 プロローグ（永不落幕的前奏诗 序曲） | 2015-06-03 | v2 | `cn*.paz` |

每项具体测了什么见 [验收记录](docs/validation.md)。

## 已知限制与未验证

- TYN 主 App 冒烟已验证《夏空的英仙座》汉化开场和屏上快捷栏设置下发，其余设置的协议检查使用 `am start`。
- `arm64-v8a` 只做过编译，没上过真机。
- 上面的样本都没有完整通关。
- 没有真实的 PAZ v0 游戏可测。
- 《永不落幕的前奏诗 序曲》汉化版的设置页底图把三行音量标成了“角色语音 / 效果音 / H场景效果音”。实际控制的是 BGM、语音、音效，和日文原版底图一致。

更多见 [开发状态](docs/development-status.md)。

## 本地构建与验证

依赖：

- Rust stable，targets：`aarch64-linux-android`、`x86_64-linux-android`、`wasm32-unknown-unknown`
- [`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk) 4.1.2
- JDK 17
- Android SDK：platform 36、build-tools 36.0.0、NDK `27.3.13750724`
- Gradle 9.5.1（用仓库自带的 wrapper）、Android Gradle Plugin 9.2.1

工程关闭了 SDK 自动下载，缺的组件要先用 `sdkmanager` 装好，并设置 `ANDROID_HOME`。运行要求 Android 11（API 30）以上，ABI 为 `arm64-v8a` / `x86_64`。

```powershell
# Rust 测试与编译
cargo test --workspace --locked -j 2
cargo build -p eden --locked -j 2
cargo build -p eden-web --target wasm32-unknown-unknown --locked -j 2

# README 样本表排序检查
python tools/check-samples-order.py

# Java 契约测试
javac -encoding UTF-8 -d target/profile-tests -sourcepath android/app/src/main/java android/tests/MinoriProfileTest.java android/tests/MinoriLaunchRequestTest.java
java -cp target/profile-tests MinoriProfileTest target/profile-fixtures
java -cp target/profile-tests com.tyranor.next.minori.MinoriLaunchRequestTest

# 原生库与 APK；-Release 让原生库用 release 优化
./tools/build-android.ps1 -Release
```

APK 在 `android/app/build/outputs/apk/`。`debug` 用本机调试签名，可直接安装；`release` 未签名。

## 开源许可

**AGPL-3.0**（见 [LICENSE](LICENSE)），来源与署名见 [NOTICE](NOTICE)，第三方组件见 [docs/third-party.md](docs/third-party.md)。原 ReMinori 的说明保留在 [docs/ReMinori-README.md](docs/ReMinori-README.md)。本仓库不包含任何游戏资源。

变更记录见 [CHANGELOG](CHANGELOG.md)。
