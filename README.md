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
| 明文 PAZ / 外层整文件加密 | 支持（第三方汉化重打包与加密壳） |
| 分卷（`.paz` + `.pazA`…`.pazZ`）与编号补丁包（`{group}1..9.paz`） | 支持 |
| 汉化覆盖层 PAZ（`*_cn.paz`、`cn*.paz`、`{group}1..9_cn.paz`） | 支持，缺的条目回退原版；含 FUYINPAK 背景包和 `name.acr` 姓名表 |
| 原生中文版与 `*_cn` 附加子目录 | 支持；根目录脚本本身为中文时自动按中文处理，一级 `*_cn` 子目录作覆盖层 |
| MoleBox / STELPACK 汉化包（`.mys`） | 支持静态读取，不运行 Windows 程序 |
| 游戏自带字体（`plugin/*.font`）与排版 | 运行时自动加载游戏目录自带字体；西文按词换行，中日文按字换行 |
| 扁平与子目录原生界面族 | 同时支持扁平文件名与 `saveload/`、`config/`、`memories/`、`backlog/`、`rclick/`、`sidemenu/`、`dlg/` 等子目录素材，并支持从原程序 PE/脚本通用推导路线选择与场景回想 |

密钥方案主要来自 GARbro，`ef - the first tale.`、`すぴぱら` 官方中文/海外版（`sppl1_en.exe` / `sppl2_en.exe`）与《永不落幕的前奏诗 序曲》的方案依据游戏自带程序分析补充，收录情况见 [PAZ 兼容范围](docs/paz-compatibility.md)。收录密钥只代表能解开封包，不代表能玩。发现汉化数据但校验失败时会明确报错，不会悄悄换成日文。

## 已验证样本

在 MuMu 模拟器（Android 15 / `x86_64`）上做过功能与界面检查（有原版和汉化双版本的样本两者都测过），并已在 TYN（`origin/main`）扫描识别与拉起验证，均未完整通关。

按原版（日文版）发售日排列；「ソレヨリノ前奏詩 プロローグ」是 BugBug 2015 年 7 月号附送的「アペンドH」，按该刊发售日记；「すぴぱら STORY #02」日本未单独发售，按海外官方发行日记。作品名统一写为「中文名 / 英文名 / 日文名」。

### 2006 年

| 作品 | 发售日 | 版本 | 封包 | 汉化形态 |
| :--- | :--- | :--- | :--- | :--- |
| 悠久之翼 前篇 / ef - the first tale. / ef - the first tale. | 2006-12-22 | MangaGamer 全年龄版底座简体中文版（含 `r18_cn`，汉化来源未确认） | v1 | 原生中文 + `r18_cn` 子目录 |

### 2008 年

| 作品 | 发售日 | 版本 | 封包 | 汉化形态 |
| :--- | :--- | :--- | :--- | :--- |
| 悠久之翼 后篇 / ef - the latter tale. / ef - the latter tale. | 2008-05-30 | 官方日文版 / 音羽教会汉化（V3.5） | v1，编号补丁包 | 明文 PAZ + 外层整文件加密（`{group}*_cn.paz`） |

### 2009 年

| 作品 | 发售日 | 版本 | 封包 | 汉化形态 |
| :--- | :--- | :--- | :--- | :--- |
| 伊甸园 / eden\* / eden\* | 2009-09-18 | 官方日文版（含 PLUS+MOSAIC） / 音羽教会汉化（v1.0） | v1 | `*_cn.paz` |

### 2012 年

| 作品 | 发售日 | 版本 | 封包 | 汉化形态 |
| :--- | :--- | :--- | :--- | :--- |
| 魔女爱丽丝 STORY #01 / Supipara - Alice the magical conductor. Chapter 01 - Spring Has Come! / すぴぱら - Alice the magical conductor. STORY #01 - Spring Has Come! | 2012-05-18 | 官方中文版（minori / MangaGamer） | v2 | 官方中文（自带 `plugin/sppl_font.font`） |
| 夏空的英仙座 / Natsuzora no Perseus / 夏空のペルセウス | 2012-12-21 | 官方日文版 / 萌你妹汉化组&夏空Project 汉化（1.00） | v2，分卷 | `.mys` |

### 2015 年

| 作品 | 发售日 | 版本 | 封包 | 汉化形态 |
| :--- | :--- | :--- | :--- | :--- |
| 永不落幕的前奏诗 / Soreyori no Prologue / ソレヨリノ前奏詩 | 2015-02-27 | 官方日文版 / 民间汉化（v1.01，汉化组未确认） | v2，分卷 | `cn*.paz` + FUYINPAK + `name.acr` |
| 永不落幕的前奏诗 序曲 / Soreyori no Prologue [BugBug Append H] / ソレヨリノ前奏詩 プロローグ | 2015-06-03 | 官方日文版（BugBug 附录） / 民间汉化（汉化组未确认） | v2 | `cn*.paz` |

### 2018 年

| 作品 | 发售日 | 版本 | 封包 | 汉化形态 |
| :--- | :--- | :--- | :--- | :--- |
| TRINOLINE: GENESIS / TRINOLINE: GENESIS / トリノライン：ジェネシス | 2018-01-26 | 民间汉化硬盘版（覆盖日文原版，原汉化组未确认） | v2，分卷 | 覆盖式汉化 PAZ（无原版可还原） |
| 魔女爱丽丝 STORY #02 / Supipara - Chapter 2 / すぴぱら STORY #02 | 2018-04-12 | 官方中文版（minori / MangaGamer） | v2 | 官方中文（自带 `plugin/sppl_font.font`） |

每项具体测了什么见 [验收记录](docs/validation.md)。

## 已知限制与未验证

- `arm64-v8a` 只做过编译，没上过真机。
- 上面的 9 部样本都没有完整通关。
- 没有真实的 PAZ v0 游戏可测。
- `ef - the first tale.` 与 `ef - the latter tale.` 的 Memories / CG / 音乐鉴赏仍使用宿主回退界面（原版素材缺独立鉴赏底图布局）；`latter tale` 通关前标题只用 `title1.png`，未按中途进度切换 `title2`～`title4`。
- 《魔女爱丽丝 STORY #01 / #02》官方中文版的 1280×720 扁平设置页底图包含 12 项角色配音开关，宿主当前扁平 HD 坐标表按 5 项绘制（其余滑块、勾选与字体显示正常）；且游戏自带的 12 项以外的单角色静音过滤目前仅覆盖部分早期作品前缀。
- 《永不落幕的前奏诗 序曲》汉化版的设置页底图把三行音量标成了“角色语音 / 效果音 / H场景效果音”。实际控制的是 BGM、语音、音效，和日文原版底图一致。
- 《TRINOLINE: GENESIS》测试样本为覆盖式民间汉化硬盘版，目录内已不含日文原版 `scr.paz` / `sys.paz`，因此无法切换回日文原版。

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
