# Minori 仓库规范

本文档面向协作者与 AI Agent，规定 `Tyranor-Next-Minori` 的源码分叉维护边界、兼容改动规则、TYN 启动契约、验收原则、仓库导航与按改动范围检查流程。对话回复、代码注释和文档默认使用简体中文，代码标识符、命令行与 API 名保持英文原名。

相关文档：[玩家说明](README.md) · [游戏适配与排查指南](docs/porting-guide.md) · [本地构建与检查](docs/build.md) · [TYN 集成说明](docs/tyn-integration.md) · [逐作验收记录](docs/validation.md)

## 1. 仓库定位与边界

本仓库是 [Tyranor Next](https://github.com/SIRENA-Core/Tyranor-Next)（TYN）的 **Minori 引擎外置宿主**，由 SIRENA-Core 独立维护 [luoyily/ReMinori](https://github.com/luoyily/ReMinori) 的源码分叉：直接修改本仓库 Rust 源码与 Android 宿主，并说明偏离原行为的依据；不再同步上游、不维护上游补丁，不向上游推送、提 PR、报 issue 或代为发布。

| 内容 | 维护位置 |
| --- | --- |
| Java 启动入口、权限申请、身份校验、`:game` 进程切换、Gradle 打包与 JVM 契约测试 | `android/` |
| PAZ / SQZ / 脚本 / 字幕格式解析与密钥方案表 | `crates/formats/` |
| 脚本虚拟机执行、指令处理与等待状态 | `crates/vm/` |
| VFS 挂载、汉化选择、舞台渲染、音频、原生界面、视频与状态恢复 | `crates/engine/` |
| 桌面与 Android 入口、启动设置合并、屏上快捷栏，以及 WASM 后端 | `crates/game/`、`crates/web/` |
| 只读诊断探针 `minori-probe`、构建脚本、字体生成与样本表校验 | `crates/tools/`、`tools/` |
| 扫描界面、游戏库与 `MinoriPazProbe` 识别器 | TYN 主仓库（本仓只读对照，不拷入主 App 源码） |

- **许可与历史边界**：保留原提交历史、作者、文件头版权、[NOTICE](NOTICE) 与 [AGPL-3.0 全文](LICENSE)（661 行，不得删改或换协议）。[原说明](docs/ReMinori-README.md)、[第三方声明](docs/third-party.md)、[历史审计](docs/audit-2026-12-13.md)各有适用范围，后续结论写入对应活跃专题，勿倒改历史。
- **改动隔离与平台兼容**：开工先核对工作区状态、任务基线与远端，保留已有改动；只改相关文件，新增平台依赖和锁文件变动须说明原因。Android 专用逻辑放在 `android/` 和 `crates/game` 的 Android 条件编译路径，保持桌面与 WASM 行为。
- **数据与敏感物红线**：除存档目录 `savedata/Minori/` 外，游戏目录只读。不得提交游戏封包、脚本、素材、截图、录屏、存档、解包或逆向输出，测试夹具一律使用合成数据。不得提交私钥、keystore、凭据、token、`local.properties`、个人路径、用户名、设备序列号、日志、APK、AAB 或构建目录。文档使用仓库相对路径，设备路径使用虚构示例。

## 2. 源码分叉与兼容改动规则

1. **复现优先与依据明确**：记录确切发行版、语言、补丁和原版表现，先复现最早差异。优先复用已验证的数据规则；依据资源、脚本、原程序和同版运行记录确定布局、热区、时序、状态与例外，写清来源。不得凭游戏名、目录名或单个样本写通用判断。
2. **分层解耦与静态分析**：封包解析在 `crates/formats`，挂载与汉化在 `crates/engine`。分开处理 PAZ 方案、入口推导与 TYN 识别，不建作品准入名单。遵循[中文优先级与失败规则](docs/paz-compatibility.md#汉化数据与字体)。只静态读取 PE 元数据，不执行游戏程序或加载其 DLL。
3. **逐层核对与覆盖口径**：脚本解析、`crates/vm` 执行、引擎渲染和存档恢复逐层核对。新增指令同步检查 `crates/tools/src/coverage.rs` 的分类与参数形态。缺资源或未知指令的警告、近似效果和被跳过的行要单列，不能算功能通过。
4. **原生界面优先**：标题、设置、存读档、确认、鉴赏等优先使用游戏原生素材；仅在缺对应素材或独立布局时使用宿主回退，逐页记录原因与差异。推导失败先查数据与算法；特定版本兜底数据集中管理，说明适用条件并覆盖有、无该数据的路径。见[界面原生化与回退清单](docs/development-status.md#界面原生化与回退清单)。
5. **共用路径与无数据回归**：修改共用路径时补合成正反例，并选受影响的旧作、不同布局或另一语言做回归；缺样本时记录可检查的边界和未测风险。不能用编译、覆盖数字、直接启动或调试跳转代替正常操作。

## 3. 宿主契约与安全边界

以 TYN 的《Minori 宿主启动协议》为约定，本仓库维护[宿主实现说明](docs/tyn-integration.md)。主 App 仓库只读，扫描器问题记录后交主仓库处理。不得擅改以下行为：

- **Android 入口与协议版本**：包名 `com.tyranor.next.minori`，唯一导出入口 `.MinoriLaunchActivity`，显式 action `com.tyranor.next.minori.action.RUN`，严禁声明 `MAIN` / `LAUNCHER` 桌面入口；运行组件 `.MinoriActivity` 不导出、独立进程 `:game`。标准协议版本 `1`，`ENGINE` 为 `minori`；出现任一标准键即走标准分支，禁止用旧键补缺；无标准键时才兼容 `versionCode 2`。
- **外部输入校验与设置合并**：外部输入均按不可信输入校验，协议版本、引擎、目录和身份错误拒绝启动。提示语言（`LOCALE`）与游戏语言独立。可选项非法按缺省处理，`gameLanguage` 缺省 `auto`，其余有效设置按项合并，速度按 `100 - x` 反向、数值限幅 `0..100`、指定音量解除对应静音。修改协议须同步专题文档与合成测试。
- **身份推导与存档位置**：维护规范路径、PAZ 头推导、eden 身份归一和旧 `GAME_KEY` 重算校验。存档默认写 `<游戏根目录>/savedata/Minori/`，缓存、旧档迁移标记和写不了时的回退存档留在宿主私有 `filesDir/games/<GAME_KEY>/`；迁移不覆盖、不删旧档，路径不得经符号链接离开游戏目录，规则见[存档目录](docs/tyn-integration.md#存档目录)。不得用 `GAME_ID`、显示名或语言替代存档身份。

## 4. 兼容性与验收原则

适配、排查与验收实操步骤见[`docs/porting-guide.md`](docs/porting-guide.md)。

- **TYN 扫描入表门槛**：新作品列入 `README.md` 和验收矩阵前，必须用当时 TYN `origin/main` 构建在 MuMu 扫描真实目录，确认识别为 Minori、无误识漏识，从卡片启动进游戏，有汉化时默认中文；记录实际提交和测试包。只经 Intent 跑通时写「宿主可运行，TYN 识别待验证」，不入表。
- **证据与双布局要求**：按[验收证据清单](docs/porting-guide.md#6-验收证据清单)写明设备或模拟器、系统、语言、手机与平板双布局（单实例测完复原）、推进范围、证据与未测项。中文版为重点，有日文原版的同时回归。按实际适用组件核对，局部修复不改变整作等级。
- **单项判定五词**：逐项对照统一使用 **`一致`** / **`平台例外`**（须说明原因与玩家影响）/ **`缺陷`**（须附复现步骤）/ **`未验证`**（须注明待测范围）/ **`不适用`**。
- **四级支持等级**：沿用[`README.md` 的四级定义](README.md#已验证样本)（**未验证** / **实验** / **部分** / **完整**），原项目声称与本宿主实测分开，不倒改历史记录，也不在缺乏新证据时越级抬高当前支持等级。
- **样本表规范**：`README.md` 保持 `## 已验证样本` 标题与 `### YYYY 年` 分年表；按原版发售日 `YYYY-MM-DD` 分年升序、年内升序排列，体验版、附录或海外独发章节用各自公开日期。中文 / 英文 / 日文名逐项核实，`版本` 列写明发行渠道、官方或发行商、汉化组和版本号，未知项注明未确认；同步验收矩阵列顺序，改动后必须通过 `python tools/check-samples-order.py`。

## 5. 仓库导航

- `android/`：Android 宿主工程（`app/build.gradle.kts`、`AndroidManifest.xml`、`MinoriLaunchActivity.java`、`MinoriLaunchRequest.java`、`MinoriSaveDir.java`）与 JVM 契约测试（`tests/MinoriProfileTest.java`、`MinoriLaunchRequestTest.java`、`MinoriSaveDirTest.java`）。
- `crates/formats/`：PAZ（v0/v1/v2/明文/外层加密/分卷）、SQZ、脚本（含 `.inc`）与 `.ass` 字幕解析，以及 `paz_schemes.rs` 密钥方案表。
- `crates/vm/`：脚本虚拟机、`exec/handlers/` 指令处理与等待逻辑。
- `crates/engine/`：VFS 与汉化挂载（`vfs.rs`、`localization.rs`）、配置兜底与通用推导（`profile.rs`、`layout.rs`、`ui_derive.rs`、`completion.rs`）、舞台动画与特效（`scene.rs`、`stage_fx.rs`）、原生界面、音频及 LibVLC / 图层视频（`android_video.rs`、`layer_video.rs`）。
- `crates/game/`：桌面与 Android 入口（`android.rs`）、启动设置合并（`launch_settings.rs`）及屏上快捷栏（`quickbar/`）。
- `crates/web/`：WASM 浏览器后端。
- `crates/tools/`：只读诊断探针 `minori-probe` 与脚本指令覆盖统计（`coverage.rs`）。
- `tools/`：工程工具脚本（`build-android.ps1`、`build-font.py`、`check-samples-order.py`）。
- `docs/`：活跃文档（`porting-guide.md`、`build.md`、`tyn-integration.md`、`paz-compatibility.md`、`development-status.md`、`validation.md`、`android-video.md`、`quickbar.md`、`third-party.md`）与历史归档（`ReMinori-README.md`、`audit-2026-12-13.md`）。
- `.github/workflows/build.yml`：CI 检查构建与 `main` 手动签名发布工作流。

## 6. 按改动范围检查与交付

按下表合并受影响项，完整命令见[本地构建与检查](docs/build.md)。Cargo、Gradle、设备部署必须串行执行，按 16 GB 总内存预算安排，必要时限制并行度（`-j 2` 或单线程）。一个模拟器实例同一时间只给一个任务，结束释放。只读审查不编译、不启设备。

| 改动范围 | 必做检查 |
| --- | --- |
| 仅文档 | 核实出处、相对链接、标题锚点、源码路径与命令参数，运行 `python tools/check-samples-order.py`、`git diff --check` 与 `git diff --cached --check`，无需构建或设备 |
| Rust、脚本、资源、存档 | workspace 测试与 Windows 构建，共享路径检查 WASM；涉及脚本或汉化再比较对应语言的 `minori-probe` 输出 |
| Android、启动或设置 | 双 ABI 原生库与 APK，契约相关跑三组 JVM 测试和 `launch_settings` 单测，检查新旧参数、错误输入和后台重启 |
| 运行效果、输入或识别 | 验证对应 APK，按指南走 TYN 扫描与目标操作，MuMu 手机、平板双布局分别留证并复原；纯识别复核可复用未变的宿主 |
| 构建与发布配置 | 对照工作流、依赖、ABI、许可资产和版本，跑受影响构建，不能靠实际发布试错 |

### 提交与交付规则

- 提交前核对 `git status`、工作区和暂存区差异，运行 `git diff --check` 与 `git diff --cached --check`。
- 中文提交说明写明做了什么、没做什么和验证范围；只报告实际执行结果，失败先修复或说明阻塞，未提交不称完成。
- 未经明确授权不得推送、提 PR、合并、打标签、创建 Release 或分发产物，不得修改仓库可见性或设置。正式签名只走 [`main` 手动发布流程](docs/build.md#发布边界)，本地仅用调试签名。
