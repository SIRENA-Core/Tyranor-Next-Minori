# Tyranor Next · Minori

[Tyranor Next](https://github.com/SIRENA-Core/Tyranor-Next)（TYN）的 **Minori 引擎外置宿主**：独立的 Android APK，由 TYN 通过 Intent 显式启动，直接读取自备 Minori 游戏的 PAZ 封包并运行。宿主不含游戏本体、汉化补丁或存档。

| 项 | 说明 |
| --- | --- |
| 下载 | [`Tyranor-Next-Minori.apk`](https://github.com/SIRENA-Core/Tyranor-Next-Minori/releases/latest/download/Tyranor-Next-Minori.apk)（固定地址，TYN 直接使用）；历史版本与校验文件见 [Releases](https://github.com/SIRENA-Core/Tyranor-Next-Minori/releases)（标签 `v<版本>`） |
| 系统要求 | Android 11（API 30）及以上，`arm64-v8a` 或 `x86_64`，OpenGL ES 3.0 |
| 引擎来源 | 基于 [luoyily/ReMinori](https://github.com/luoyily/ReMinori) 的独立维护 Rust 源码分叉（不再同步上游） |
| 变更记录 | [`CHANGELOG.md`](CHANGELOG.md) |

玩家可只看[安装与启动](#安装与启动)到[常见问题](#常见问题)。协作者与开发者请先读[仓库规范](AGENTS.md)和[游戏适配与排查指南](docs/porting-guide.md)。

## 安装与启动

1. 安装已接入 Minori 的 Tyranor Next，再从 TYN 引擎页或上方链接安装 `Tyranor-Next-Minori.apk`。宿主**没有桌面图标**，必须从 TYN 启动。
2. 将合法取得的完整游戏目录放入手机共享存储，避开其他应用的 `Android/data` 和 `Android/obb`。解开外部压缩包，保留游戏原有目录结构，不必解包 PAZ；不同发行版分目录放置。
3. 在 TYN 中添加游戏目录并扫描，确认识别为 Minori 后点击游戏卡片启动。
4. 首次启动按提示授予宿主「所有文件访问」权限，返回后继续启动。

### 游戏目录要求

TYN 按数据结构识别 Minori 目录，不依赖目录名或程序名：游戏根目录应直接包含 `scr.paz` 以及至少两个头部匹配的核心封包（如 `bg.paz`、`sys.paz`、`bgm.paz`、`voice.paz`、`se.paz`、`mov.paz`、`st.paz`）。

- 完整保留游戏内部的 PAZ、连续分卷（`.pazA`–`.pazZ`）、编号补丁包（`{group}1..9.paz`）、游戏自带字体（`plugin/*.font`）、汉化补丁与一级子目录（如 `r18_cn`）。
- 宿主仅静态读取封包与必要的程序元数据，不会执行 Windows 可执行程序或加载 DLL。

### 触控、快捷栏与键盘

进入剧情后，屏幕边缘会露出半透明小把手，点击可展开通用快捷栏（有黑边时自动落在黑边区域内），支持快进、自动、隐藏文本框、回看、独立快速存读档、普通存读档、设置与返回标题：

- **快进**：点按切换“只跳已读”（遇未读自动停止），长按可临时跳过未读。
- **开关与位置**：拖动把手可换边或调高度；可在返回键菜单或 TYN 设置中通过 `quickBar` 开关快捷栏。
- **外接键盘**：支持 `Ctrl` 快进、`Enter` / 空格推进、`H` 隐藏、`A` 自动、`F5` / `F9` 快速存读档与 `↑` / `PageUp` 回看。详见[屏上快捷栏与键盘](docs/quickbar.md)。

## 中文支持与存档

### 中文与汉化版本说明

游戏语言默认为 **自动**（`auto`），TYN 界面语言只影响宿主提示弹窗，不改变游戏文本语言：

- **原生 / 官方中文与覆盖式汉化**：基础脚本本身为中文时直接使用；切为日文（`ja`）无法还原缺失的日文原版。
- **日文底包 + 外置汉化**：自动模式下优先挂载可用的中文 PAZ（`*_cn.paz` / `cn*.paz` / `{group}{N}_cn.paz`），其次查找根目录唯一的 `.mys` 汉化包，均无可用中文时回退日文原版。汉化只替换部分条目时，其余资源仍从原版封包读取。
- **强制中文与日文模式**：选择简体中文（`zh-CN`）并重启可用于确认是否真正加载了中文——自动模式会跳过损坏的汉化 PAZ，强制中文缺少可验证脚本时会明确报错；选择日文（`ja`）可绕过日文底包上的 PAZ 与 MYS 汉化层。
- **MYS 与 `override/` 注意事项**：MYS 缺匹配元数据或校验失败时在任何中文模式下都会报错，请保留同目录的对应补丁程序或备份压缩包；游戏目录若存在 `override/`，其中的同名 UTF-8 脚本优先于封包，切为 `ja` 也不会排除它。详见[封包与汉化规则](docs/paz-compatibility.md#汉化数据与字体)。

### 存档与数据位置

**换游戏、改设置或移动目录前请先存档。** TYN 在启动时下发设置，游戏在后台收到变化的参数或目录后会重启 `:game` 进程，未保存的剧情进度会丢失。

- 普通存档、快速存档（独立槽 `quicksave.sav`）、系统解锁与设置都在游戏根目录的 `savedata/Minori/` 下。宿主只写这个目录，不改其他游戏文件。
- **备份与迁移**：退出游戏后复制整个 `savedata/Minori/`，放到另一份游戏的相同位置即可；移动或重命名整个游戏目录时存档会一起走。删除游戏目录会连存档一起删掉，请先备份。
- **从 0.4.2 及更早版本升级**：请直接覆盖安装，**不要先卸载或清除宿主数据**，也先别移动游戏目录。首次启动会把宿主内的旧存档复制到新位置，不覆盖已有文件，原件保留。已经移动过目录的，移回原路径启动一次即可迁移。
- **游戏目录写不了时**，宿主会提示并把存档暂存在自己的私有目录，此时卸载宿主会丢失这些存档。恢复可写后再启动一次会自动合并，有冲突的另一份放在 `savedata/Minori/backup/`。
- 尚未逐作验证导入 PC 原版存档。

## 已验证样本

可识别、可启动与已适配是不同结论。下表 9 部样本宿主实测等级均为 **部分**（当前无标为 **完整** 的作品）；历史记录覆盖 MuMu 模拟器（Android 15，`x86_64`）上的剧情、界面与 TYN 扫描，各阶段拉起方式与测试包见[逐作验收记录](docs/validation.md)。全部样本均未完整通关，`arm64-v8a` 仅编译，真机未验证；其余仅收录 PAZ 密钥方案而未实测的作品一律为 **未验证**，见[收录的方案](docs/paz-compatibility.md#收录的方案)。

支持等级定义（严格区分**宿主实测**与原项目记录）：

- **未验证**：缺少该版本在 Android 宿主上的运行与实测记录（仅收录密钥方案或仅桌面 / 浏览器端可用均属此类）。
- **实验**：仅在 Android 宿主上验证了识别、资源加载、启动或进入标题画面。
- **部分**：已在 Android 宿主上验证游戏内实际游玩流程，但仍有适用组件、路线、语言形态、机型或存读档未覆盖，或存在已知缺陷。
- **完整**：在声明的发行版、语言与设备范围内，原版全部适用组件（UI、文字动画、热区与输入、专属玩法、音视频、存读档及冷重启恢复）均已逐项对照原版验证通过。

按原版发售日升序分年排列，名称依次为中文 / 英文 / 日文（沿用样本记录的通称、罗马字与章节标识，不保证均为官方译名）。版本列只写已核实的底版、发行商与汉化组信息，现有记录未逐作确认 Steam 渠道。前奏诗“序曲”是 BugBug 2015 年 7 月号附录，按杂志发售日列出；魔女爱丽丝 STORY #02 在日本未单独发售，按海外发行日列出。

### 2006 年

| 作品（中文 / 英文 / 日文） | 发售日 | 版本 | 宿主实测等级 | 封包与已验证范围 | 已知限制 / 未测项 |
| :--- | :--- | :--- | :---: | :--- | :--- |
| 悠久之翼 前篇 / ef - the first tale. / ef - the first tale. | 2006-12-22 | MangaGamer 全年龄版底座简体中文版（含 `r18_cn`，汉化来源未确认） | **部分** | v1，基础脚本中文 + `r18_cn` 子目录；800×600 标题、正文、存读档、演出版本切换 | 缺少独立原生鉴赏底图（MEMORIES / CG / 音乐走宿主回退）；未通关、未测真机 |

### 2008 年

| 作品（中文 / 英文 / 日文） | 发售日 | 版本 | 宿主实测等级 | 封包与已验证范围 | 已知限制 / 未测项 |
| :--- | :--- | :--- | :---: | :--- | :--- |
| 悠久之翼 后篇 / ef - the latter tale. / ef - the latter tale. | 2008-05-30 | 官方日文版 / 音羽教会汉化（V3.5） | **部分** | v1，编号补丁包，明文 PAZ + 外层整文件加密（`{group}*_cn.paz`）；中文开场、日文读档、独立音轨影片、713 张 CG 差分 | 鉴赏走宿主回退；通关前保持首张标题图（未切中间阶段图）；未通关、未测真机 |

### 2009 年

| 作品（中文 / 英文 / 日文） | 发售日 | 版本 | 宿主实测等级 | 封包与已验证范围 | 已知限制 / 未测项 |
| :--- | :--- | :--- | :---: | :--- | :--- |
| 伊甸园 / eden\* / eden\* | 2009-09-18 | 官方日文版（含 PLUS+MOSAIC） / 音羽教会汉化（v1.0） | **部分** | v1，`*_cn.paz`；回看、自动与快进、字幕影片、后台恢复 | TYN 卡片拉起仅见汇总记录；未通关、未测真机（原项目桌面 / 网页记录不计入 Android） |

### 2012 年

| 作品（中文 / 英文 / 日文） | 发售日 | 版本 | 宿主实测等级 | 封包与已验证范围 | 已知限制 / 未测项 |
| :--- | :--- | :--- | :---: | :--- | :--- |
| 魔女爱丽丝 STORY #01 / Supipara - Alice the magical conductor. Chapter 01 - Spring Has Come! / すぴぱら - Alice the magical conductor. STORY #01 - Spring Has Come! | 2012-05-18 | 官方中文版（minori / MangaGamer） | **部分** | v2，官方中文（自带 `plugin/sppl_font.font`）；中文正文、樱花动画、原生鉴赏、12 项角色静音与冷重启 | 无独立 H 回想页；日文原版方案仅收录未实测；未通关、未测真机 |
| 夏空的英仙座 / Natsuzora no Perseus / 夏空のペルセウス | 2012-12-21 | 官方日文版 / 萌你妹汉化组&夏空Project 汉化（1.00） | **部分** | v2，分卷，`.mys`；选项分支、原生回想、字幕片头、5 项角色配音 | 未通关、未测真机 |

### 2015 年

| 作品（中文 / 英文 / 日文） | 发售日 | 版本 | 宿主实测等级 | 封包与已验证范围 | 已知限制 / 未测项 |
| :--- | :--- | :--- | :---: | :--- | :--- |
| 永不落幕的前奏诗 / Soreyori no Prologue / ソレヨリノ前奏詩 | 2015-02-27 | 官方日文版 / 民间汉化（v1.01，汉化组未确认） | **部分** | v2，分卷，`cn*.paz` + FUYINPAK + `name.acr`；存读档、图层视频、337 张 CG、河边卷轴与动画回归 | TYN 卡片拉起仅见汇总记录；SQZ 读档从首帧起播；未通关、未测真机 |
| 永不落幕的前奏诗 序曲（附录） / Soreyori no Prologue [BugBug Append H] / ［ソレヨリノ前奏詩（プロローグ）］ アペンドH | 2015-06-03 | 官方日文版（BugBug 附录） / 民间汉化（汉化组未确认） | **部分** | v2，`cn*.paz`；标题、设置、剧情，汉化存读档 | 汉化设置页三行音量标签有误（引擎按原版接为 BGM / 语音 / 音效）；存读档仅测汉化、TYN 拉起仅见汇总；未通关、未测真机 |

### 2018 年

| 作品（中文 / 英文 / 日文） | 发售日 | 版本 | 宿主实测等级 | 封包与已验证范围 | 已知限制 / 未测项 |
| :--- | :--- | :--- | :---: | :--- | :--- |
| 特里诺兰：创世纪（无官方中文名） / TRINOLINE: GENESIS / トリノライン：ジェネシス | 2018-01-26 | 民间汉化硬盘版（覆盖日文原版；`plusxy` 改制硬盘版，原汉化组未确认） | **部分** | v2，分卷，覆盖式汉化 PAZ；原生路线选择、胶片效果读档、8 格回想、FDF02 卷轴回归 | 覆盖式硬盘版无日文原版可还原；光层独立相位待确认；未通关、未测真机 |
| 魔女爱丽丝 STORY #02 / Supipara - Chapter 2 / すぴぱら STORY #02 | 2018-04-12 | 官方中文版（minori / MangaGamer） | **部分** | v2，官方中文（自带 `plugin/sppl_font.font`）；中文正文、原生鉴赏、12 项配音设置与冷重启恢复 | 实时语音静音由共用 `EngineHost` 路径与单测覆盖、本章台词未单独听测；无独立 H 回想页；未通关、未测真机 |

## 常见问题

| 现象 | 处理方法 |
| --- | --- |
| 安装后桌面找不到图标 | 预期行为。宿主没有桌面启动入口，请从 Tyranor Next 扫描并点击游戏卡片启动。 |
| 扫不到游戏或点开就退出 | 确认目录放在共享存储（非 `Android/data` / `Android/obb`）、已授予宿主「所有文件访问」权限，且根目录含 `scr.paz` 与[核心包组合](docs/tyn-integration.md#tyn-扫描规则)及完整分卷。能识别仍可能缺少密钥方案或入口脚本；真实 PAZ v0 游戏未验证，其余仅收录方案见[方案表](docs/paz-compatibility.md#收录的方案)。 |
| 怎么选中文模式，或切回日文无效 | 默认 `auto` 自动优先中文，切 `zh-CN` 可校验汉化是否真正挂载；基础脚本已是中文的发行版无法还原日文。若目录含 `override/`，同名 UTF-8 脚本会优先于封包，切 `ja` 也不会排除它。 |
| 菜单与 PC 版不同，或音量标签不对 | 宿主优先用游戏原生素材。ef 两作缺少独立鉴赏底图，MEMORIES / CG / 音乐由宿主回退绘制；后篇通关前保持首张标题图。前奏诗附录汉化设置页底图三行音量标错，实际按原版依次控制 BGM、语音与音效。 |
| 存档在哪，怎么备份 | 在游戏根目录的 `savedata/Minori/`，退出游戏后复制整个目录即可，见[存档与数据位置](#存档与数据位置)。 |
| 升级、移动目录或改设置后进度丢失 | 旧版存档在宿主私有目录，要覆盖安装并在原路径启动一次才会迁移，先卸载就找不回了。改设置或切游戏前请先存档，后台改参会重启游戏进程。 |
| 提示游戏目录无法写入 | 检查剩余空间、存储卡是否只读，以及有没有名为 `savedata` 或 `Minori` 的文件占位。可以继续玩，恢复后会自动合并存档。 |
| 读档后动画或卷轴从头播放 | 较新版本存档已记录卷轴与过渡遮罩，旧档缺失的状态无法补回；SQZ 序列动画读档后仍从首帧起播。 |

反馈问题时，请提供游戏发行版、补丁与语言、TYN 与宿主版本、设备型号与 Android 版本、出错前最后一步及提示信息。请勿上传游戏文件、截图、存档或含个人路径的日志。

## 与 Tyranor Next 的约定

宿主与 TYN 之间只通过显式 Intent 和共享存储路径通信，所有外部参数均按不可信输入校验，完整字段校验、`GAME_KEY` 计算、旧键兼容与扫描规则见[`docs/tyn-integration.md`](docs/tyn-integration.md)。

| 项 | 约定值 / 摘要 |
| --- | --- |
| 包名 / `applicationId` | `com.tyranor.next.minori` |
| 唯一导出入口（`exported=true`） | `com.tyranor.next.minori.MinoriLaunchActivity`（无 `MAIN` / `LAUNCHER`） |
| 运行 Activity（`exported=false`） | `com.tyranor.next.minori.MinoriActivity`（独立进程 `:game`，传感器横屏） |
| Intent Action | `com.tyranor.next.minori.action.RUN` |
| 标准协议版本 | `PROTOCOL_VERSION = 1`，`ENGINE = minori`（标准前缀 `com.tyranor.next.extra.*`；出现任一标准键即走标准分支，无标准键时兼容 `versionCode 2` 旧键） |
| `SETTINGS_JSON` 概览 | JSON 对象，支持 `gameLanguage`（`auto` / `ja` / `zh-CN`）、`textSpeed` / `readTextSpeed` / `autoSpeed`（`0..100`，引擎按 `100 - x` 换算）、`bgmVolume` / `voiceVolume` / `seVolume`（`0..100` 且解除对应静音）、`stopVoiceOnAdvance` / `screenEffects` / `spriteAnimation` / `quickBar`（布尔值）；除 `gameLanguage` 外缺省保留宿主现值 |

## 仓库边界与开发入口

本仓库源自 [luoyily/ReMinori](https://github.com/luoyily/ReMinori)，由 SIRENA-Core 独立维护 Rust 引擎源码与 Android 宿主，保留原提交历史与署名，不再同步上游或维护上游补丁。

- **核心规范与流程**：[仓库规范（`AGENTS.md`）](AGENTS.md) · [游戏适配与排查指南（`docs/porting-guide.md`）](docs/porting-guide.md) · [本地构建与检查（`docs/build.md`）](docs/build.md)
- **活跃专题**：[TYN 启动契约（`docs/tyn-integration.md`）](docs/tyn-integration.md) · [PAZ 兼容与汉化（`docs/paz-compatibility.md`）](docs/paz-compatibility.md) · [开发状态与界面清单（`docs/development-status.md`）](docs/development-status.md) · [逐作验收记录（`docs/validation.md`）](docs/validation.md) · [Android 视频实现（`docs/android-video.md`）](docs/android-video.md) · [屏上快捷栏与键盘（`docs/quickbar.md`）](docs/quickbar.md)
- **历史归档（只读参考，勿据此推断当前 Android 支持范围）**：[原项目说明（`docs/ReMinori-README.md`）](docs/ReMinori-README.md)（其中 eden\* 零售光盘版、桌面与浏览器测试及存档能力属原项目记录） · [时序与取景历史审计（`docs/audit-2026-12-13.md`）](docs/audit-2026-12-13.md)

## 构建与发布

- **本地构建与检查**：前置工具链（JDK 17、Rust stable 与双 Android target、cargo-ndk 4.1.2、SDK platform 36、NDK 27.3.13750724）、16 GB 内存预算下的串行执行约束与命令见[`docs/build.md`](docs/build.md)。本地仅用调试签名，并存测试不得卸载正式宿主。
- **CI 与样本表校验**：推送 `main` 触发 [`.github/workflows/build.yml`](.github/workflows/build.yml) 常规构建与测试；`README.md` 的分年样本表由 [`tools/check-samples-order.py`](tools/check-samples-order.py) 自动校验。
- **正式发布**：须另获明确授权，从 `main` 手动触发 **Build and test** 工作流并传入未使用的 `v<主版本>.<次版本>.<修订号>` 标签（详见[`docs/build.md#发布边界`](docs/build.md#发布边界)），核对递增的 `versionCode`、`versionName` 与[`CHANGELOG.md`](CHANGELOG.md) 对应版本段，发布 `Tyranor-Next-Minori.apk`、`SHA256SUMS.txt`、`LICENSE`、`NOTICE`。

## 许可

本仓库继续采用 [AGPL-3.0](LICENSE)（661 行全文，不得删改或换协议），保留原提交历史、作者署名与[来源与版权声明（`NOTICE`）](NOTICE)（`NOTICE` 中的开发版状态为早期记录，当前版本见 Releases 与[`CHANGELOG.md`](CHANGELOG.md)）；第三方组件许可见[`docs/third-party.md`](docs/third-party.md)。
