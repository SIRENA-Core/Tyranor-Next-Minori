# 仓库规则（AGENTS）

本仓库是 Minori（eden*）引擎的 Rust 实现 **ReMinori** 的 SIRENA-Core 独立维护分支，并新增 Android 宿主层，用于被 Tyranor Next（下称 TYN）作为外置 APK 引擎拉起。

## 当前状态（先读）

- Android 宿主已实现；已有 MuMu Android 15 / x86_64 的核心流程实测，范围见 `docs/validation.md`。完整通关、结尾视频、二周目跳过与 ARM64 真机仍待验证。
- 只报告实际执行过的构建、单测与运行检查；不得把已实现或已编译等同于兼容性验证，也不得把局部通过宣传为完整兼容。
- 运行结论必须注明模拟器或真机、语言与推进范围；没有证据就写「待验证」。

## 与 TYN 的固定契约（不要擅自改）

| 项 | 值 |
| --- | --- |
| 包名 | `com.tyranor.next.minori` |
| 入口组件 | `.MinoriLaunchActivity`（唯一 exported 组件，无 LAUNCHER 入口） |
| action | `com.tyranor.next.minori.action.RUN` |
| extras | `com.tyranor.next.minori.extra.GAME_DIR` / `GAME_KEY` / `TITLE` / `PROFILE` / `LANGUAGE` |
| PROFILE | `auto`（默认）或具体配置标识；不以作品白名单拒绝未知标识 |
| LANGUAGE | `auto` / `ja` / `zh-CN` |
| minSdk / versionCode / versionName | 30 / 2 / `0.2.0-dev` |

- `GAME_KEY = SHA-256(resolvedProfile + "\0" + canonicalPath)` 取前 12 字节，小写 hex（24 字符）。宿主必须用自己解析出的规范化路径重算并比对，不符即拒绝启动。
- `auto` 先按 PAZ 头解析 `resolvedProfile`；`eden_main` / `eden_PlusMosaic` 归一为 `eden`，故 eden 旧 GAME_KEY 和目录保持不变。未知显式标识接受尝试，缺密钥/缺入口/未实现指令须明确报错；接受启动不等于实测兼容。
- 存档与用户数据只写 `filesDir/games/<GAME_KEY>/userdata`；**不得写游戏目录**，游戏目录一律只读。
- 详细协议见 `docs/tyn-integration.md`。改动协议时同步本文档；主 App 本任务只读，接入改动由后续任务负责。

## 许可与来源

- 本仓库以 **AGPL-3.0** 发布，`LICENSE` 全文必须原样保留（661 行，不得删改、不得替换为其它协议）。
- 上游 ReMinori（GitHub `luoyily/ReMinori`）的原始历史与版权声明必须保留：不重写历史、不改作者署名、不在文件头删除原版权行。
- SIRENA-Core 独立维护本分支：**不再与上游同步，也不再以补丁形式改上游**。需要偏离上游的行为直接在本仓库实现并在此说明。
- 不向上游仓库推送、不开 PR、不提 issue；不代为上游做任何发布动作。

## 禁止入库

- 游戏资源与游戏数据：`.paz`、游戏脚本、图像、音频、视频、存档和游戏截图。合成测试数据可以入库。
- 密钥材料：签名私钥、keystore、口令、token、`local.properties` 中的凭据。
- 本机绝对路径（含盘符的 Windows 路径、用户主目录路径）、用户名、设备序列号等个人标识；文档只写仓库相对路径。
- 构建产物：`target/`、`android/**/build/`、`*.apk`、`*.aab`、日志。
- 提交前自查 `git status` 与 `git diff`，确认没有上述内容。

## 禁止的自动化动作

- 不创建 Release、不打 tag、不发布产物。
- 不修改仓库可见性（public/private）或任何仓库设置。
- 不使用正式签名密钥；本机调试只用 debug 签名，且产物不得分发。

## 资源与串行约束

- `cargo` 构建、Gradle 构建、模拟器/设备部署**必须串行**，不得并行运行（三者同时跑会打满内存与 CPU，也会让设备端日志互相污染）。
- 内存预算按 **16 GB** 规划：并发编译线程数、Gradle 堆、模拟器实例内存都算在这 16 GB 内；不确定时降到单线程。
- 一个模拟器实例同一时间只服务一个任务；用完按需关闭，避免残留实例。
- 只读子代理（文档、审查、取证）不跑编译、不启模拟器。

## 改动纪律

- 只改与任务相关的文件；不为顺手重构扩大 diff。
- 新增平台所需的依赖和 lockfile 可直接更新，提交说明写明理由。
- Android 宿主新增代码放在 `android/` 与 `crates/game` 的 `cfg(target_os = "android")` 分支下，桌面与 WASM 行为保持不变。
- 提交说明用中文，写清「做了什么 / 没做什么 / 验证到哪一步」。不提交即不声称完成。
