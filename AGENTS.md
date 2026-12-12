# 仓库规则（AGENTS）

本仓库是 Minori（eden*）引擎的 Rust 实现 **ReMinori** 的 SIRENA-Core 独立维护分支，并新增 Android 宿主层，用于被 Tyranor Next（下称 TYN）作为外置 APK 引擎拉起。

## 当前状态（先读）

- Android 宿主已实现；已有 MuMu Android 15 / x86_64 的 9 部作品核心流程与界面实测，范围见 `docs/validation.md`。完整通关、真实 PAZ v0 游戏与 ARM64 真机仍待验证。
- 标准启动协议（`PROTOCOL_VERSION=1`）与 `SETTINGS_JSON` 已在 MuMu x86_64 上用 `am start` 实测。TYN 主 App（`origin/main`）已验证 9 部样本的目录扫描识别，并实测拉起《夏空的英仙座》（含快捷栏设置下发）、`ef` 两作、《TRINOLINE: GENESIS》与《魔女爱丽丝 STORY #01 / #02》。
- 只报告实际执行过的构建、单测与运行检查；不得把已实现或已编译等同于兼容性验证，也不得把局部通过宣传为完整兼容。
- 新增已验证作品时，在 `README.md`「已验证样本」里写明原版发售日（YYYY-MM-DD）、三语名（中文名 / 英文名 / 日文名）与非空的「版本」列（写清官方/发行商/汉化组具体名称，未核实来源的注明“未确认”），按年分组、年份和组内日期升序插入；体验版、附录盘或海外独发章节按自己的公开发布日期排。`docs/validation.md` 的作品列用同一顺序。改完运行 `python tools/check-samples-order.py`（CI 会同时校验排序与「版本」列非空）。
- 运行结论必须注明模拟器或真机、语言与推进范围；没有证据就写「待验证」。
- **新作品进「已验证样本」的门槛**：先在 TYN（当前 `origin/main` 构建的包）里扫描该游戏目录，确认被识别为 Minori，再从 TYN 启动进游戏（有汉化的默认进汉化版），之后才能写进 README 样本表和 `docs/validation.md`。体验版、汉化目录和多余文件不得导致误识别或漏识别。识别失败时，在记录里写明是 TYN 的 `EngineScanner` 还是 `MinoriPazProbe` 的哪条规则没过；TYN 侧的修复走主 App 仓库，不在本仓库改。只用 `am start` 直接启动跑通的作品，只能写成「宿主可运行，TYN 识别待验证」。

## 与 TYN 的固定契约（不要擅自改）

| 项 | 值 |
| --- | --- |
| 包名 | `com.tyranor.next.minori` |
| 入口组件 | `.MinoriLaunchActivity`（唯一 exported 组件，无 LAUNCHER 入口） |
| action | `com.tyranor.next.minori.action.RUN` |
| 标准 extras（versionCode ≥3） | `com.tyranor.next.extra.PROTOCOL_VERSION` / `ENGINE` / `GAME_ID` / `GAME_NAME` / `GAME_DIR` / `SETTINGS_JSON` / `LOCALE` |
| 旧 extras（兼容 versionCode 2） | `com.tyranor.next.minori.extra.GAME_DIR` / `GAME_KEY` / `TITLE` / `PROFILE` / `LANGUAGE` |
| PROTOCOL_VERSION | `1`；非 1 拒绝，高于 1 提示更新宿主；无任何标准键时走旧参数路径 |
| ENGINE | 固定 `minori`，其它值拒绝启动 |
| LOCALE | 主 App 界面语言（BCP 47），只用于宿主提示文案，与游戏语言无关 |
| PROFILE | `auto`（默认）或具体配置标识；不以作品白名单拒绝未知标识 |
| LANGUAGE | `auto` / `ja` / `zh-CN`；标准协议下由 `SETTINGS_JSON.gameLanguage` 提供 |
| minSdk / versionCode / versionName | 30 / 3 / `0.3.0` |

- 标准协议存在时只读标准键，不读旧键；无任何标准键时走纯旧参数路径，行为与 versionCode 2 一致。只有协议版本、`ENGINE`、`GAME_DIR` 与身份不符才拒绝启动；`SETTINGS_JSON` 坏 JSON、字段类型/范围不对，以及 `GAME_ID` / `GAME_NAME` / `LOCALE` 缺失或非法，只记日志并按空值处理。
- `SETTINGS_JSON` 只改出现且有效的项，缺省项保留宿主现值；速度按 `100 - x` 反向映射，指定音量时同时解除对应静音；超出 0..100 的整数夹到范围内，类型错误忽略并记日志；无 `gameLanguage` 按 `auto`。
- `GAME_KEY = SHA-256(resolvedProfile + "\0" + canonicalPath)` 取前 12 字节，小写 hex（24 字符）。标准协议下由宿主自行推导；旧参数路径传入时用自己解析出的规范化路径重算并比对，不符即拒绝启动。
- `auto` 先按 PAZ 头解析 `resolvedProfile`；`eden_main` / `eden_PlusMosaic` 归一为 `eden`，故 eden 旧 GAME_KEY 和目录保持不变。未知显式标识接受尝试，缺密钥/缺入口/未实现指令须明确报错；接受启动不等于实测兼容。
- 存档与用户数据只写 `filesDir/games/<GAME_KEY>/userdata`；**不得写游戏目录**，游戏目录一律只读。
- 详细协议与设置映射见 `docs/tyn-integration.md`。改动协议时同步本文档；主 App 仓库保持只读，以主 App 的《Minori 宿主启动协议》为上游约定，宿主侧实现与文档在本仓库同步。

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

- 只有用户明确授权时才可创建 Release、打 tag 和发布产物。正式发布从 `main` 手动运行 `Build and test`，传入 `release_tag`。
- 不修改仓库可见性（public/private）或任何仓库设置。
- 正式签名只在 GitHub Actions 的发版作业中执行。本机调试只用 debug 签名，且产物不得分发。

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
