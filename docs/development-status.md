# 开发与验收状态

这是开发检查点，任务尚未正式发布。

通用 PAZ 与通用汉化适配正在 `dev/perseus` 推进：档案层来源、版本差异和未完成范围见 [PAZ 兼容检查点](paz-compatibility.md)。已完成通用启动身份（`PROFILE=auto`）、动态逻辑分辨率（按 `topMenu0.png` 推断 1024×640 / 1280×720 等）、多图层 `.stage` / `.char` / `.select` / `.scrollXF` / `.effect2` / `playSE3..16` / `.panel`、通用 `*_cn.paz` 与 MoleBox/STELPACK `.mys` 汉化挂载，以及 `eden*` 与《夏空的英仙座》在 MuMu Android 15 / `x86_64` 上的原版（`ja`）与汉化（`auto`）双模式必要功能与界面实测。详情见 [验收记录](validation.md)。

已完成编译：Windows `eden` 与工具、WASM、Android `arm64-v8a` / `x86_64` 原生库、debug APK、未签名 release APK。完整 workspace `cargo test`（64 项）与 Java `MinoriProfileTest` 全部通过。

已完成 MuMu 模拟器（Android 15.0 / `x86_64`）实测：
- 启动契约与错误处理：缺 `MANAGE_EXTERNAL_STORAGE` 权限时弹窗提示；非法 `GAME_DIR`、不匹配 `GAME_KEY` 拒绝启动并显示明确错误，不闪退；游戏目录全程只读无写入；`eden` 原 `GAME_KEY` 与存档目录完全保持不变。
- `eden*`（`LANGUAGE=auto`→中文 PAZ，与 `LANGUAGE=ja` 原版对等验证）：标题（16:10 居中比例）、新游戏、剧情推进与音画、Memories（由宿主 `userdata/system.dat` 的 `eden_D001` 解锁）、CG 鉴赏与大图浏览、音乐鉴赏与播放、`op.avi`（含 `skip=true` 手动跳过并按 `exitFromEvent=999` 返回 Memories）、`ed.avi`（汉化走 `mov_cn.paz` 显示中文字幕，原版走 `mov.paz` 显示日文字幕）、回看记录与语音重放、自动播放、快进、存读档（含翻页、覆盖、删档）、设置、返回标题、前后台/锁屏生命周期、退出。
- 《夏空的英仙座》（`PROFILE=auto`，`LANGUAGE=auto`→`perseus_chs.mys` 中文，与 `LANGUAGE=ja` 原版对等验证）：标题（1280×720 动态全屏）、设置、新游戏、剧情推进（背景/立绘 `tEXt` 裁切偏移对齐/角色名混合编码/中文与日文正文/语音/BGM/多路音效 `playSE3`/`.effect2`）、`op.avi` 播放与手动跳过（`exitFromEvent=1` 返回 Memories）、回看记录与语音重放、自动播放、快进、存读档（翻页/覆盖/删档/读档恢复）、`.select` 选项展示与双路线分支跳转（`K06_01.sc` 选「花田/花畑」进入 `K06_02.sc`，读档改选「溪流/沢」进入 `B01.sc`）、Memories / CG 鉴赏 / 音乐鉴赏（使用宿主 `userdata/system.dat` 解锁）、前后台切回、返回标题、返回键退出。

待验证 / 未进行：
- `arm64-v8a` 真机实测（仅在 `x86_64` 模拟器验证）。
- 四款实测作品的完整通关至结局（本阶段验证必要功能与界面，不跑完整通关）。
- PAZ v0 实物游戏验证（当前仅有合成数据单测覆盖）。
- 其它未实测 Minori 作品的运行时兼容（详见 `paz-compatibility.md`）。
- 正式签名密钥与 Release 发布（本阶段不授权）。

## 通用兼容性推进（`dev/yorino`）

面向“未测过的 Minori 作品与汉化补丁也能尽量可玩”的目标，在 `dev/yorino` 完成以下能力与遗留修复：

- **脚本指令静态覆盖工具（`minori-probe coverage`）**：对给定游戏目录只读展开全部原版/汉化脚本，按命令及参数形态统计已实现、部分实现与未实现项。针对 `eden*`、《夏空的英仙座》、《永不落幕的前奏诗》及其 BugBug 序章四作双语扫描后，已补齐全部未实现命令（`@define` 3 参及后缀 z、`@moveofs`、`.char` 的 `load` 坐标/`order2`/`available`/`blendrate`/`visible`/`moveofs`/`movie`、无参 `.panel`、`effect WScroll2`、`playVoice` 多参、`\x` 控制符等），四作原版与汉化未实现指令均降至 0；仅保留前奏诗中 70 处图层内嵌 `.char movie` 作为静态图安全降级。
- **优雅降级与严格模式开关**：默认模式下，未知/未实现指令、缺失资源、局部汉化图片解码失败及影片解码失败记录 `WARN` 日志并跳过或回退原版/宿主控件，不再直接阻断进程；可通过环境变量 `MINORI_STRICT=1` 恢复严格阻断模式用于调试排查。缺入口、缺密钥、损坏索引及缺失 `.chain` 目标等无法继续的致命错误仍显式报错。
- **遗留问题修复与新增通用界面**：
  - 修复《夏空的英仙座》日文设置页字体预览长文本与 Play Mode 标签重叠。
  - 新增通用外挂 `.ass` 影片字幕解析（`crates/formats/src/ass.rs`）与按语言渲染叠加（汉化模式加载中文 `.ass`，日文模式跳过汉化 `.ass`），调整渲染顺序使字幕位于视频帧上方。
  - 新增通用 Memories 场景回想（`crates/engine/src/flashback.rs`，扫描 `fb_*.sc` / `mem*.sc` 与可选缩略图，3×4 分页），并为缺失菜单美术资源的作品提供宿主按钮回退及无 `memOp.sc` 时的 `op.avi` 兜底回放；非 `eden` 作品标题页默认解锁 Memories 入口。
  - 查明并修复 `eden*` 日文开场黑屏问题：原版 `A001.sc` 第 9–65 行本就不开 `.panel 1`（纯语音独白 + 黑屏闪回）且首通带 `.pragma disable_control`，而汉化版 `scr_cn.paz` 手动提前插入了 `.panel 1`；引擎侧修复了过渡期（`active_tr`）不暂停 VM 导致相邻 `ev001.png -> BLACK.png` 闪回在 0ms 内被吞的问题，并按正向帧数执行过渡时长。
  - 新增 PAZ v0 档案识别与读取（4 字节索引头、Blowfish 索引/数据/zlib、256 字节逆替换表视频流与 `PazMovieReader` 分段读取），通过合成数据单测验证。
- **自动检查与实测**：workspace `cargo test` 94 项通过、Java `MinoriProfileTest` 39 项通过、Windows / WASM / Android（`arm64-v8a` + `x86_64`）debug 与未签名 release APK 全部构建通过；已在 MuMu 实例 0（Android 15 / `x86_64`）完成各项修复验收与四款作品原版/汉化快速回归，详情见 [验收记录](validation.md)。

## 屏上快捷栏（`dev/quickbar`）

剧情画面新增可收起的通用快捷栏（快进、自动、隐藏文本框、回看、快速存读档、存读档、设置、返回标题），中日文随加载数据切换，返回键菜单可整条关闭；行为与代码位置见 [快捷栏](quickbar.md)，实测范围见 [验收记录](validation.md)。加入快捷栏后完整 workspace `cargo test` 为 76 项全部通过。

## 资源调查

- 原版 `scr.paz` 的 25 个脚本全部通过 `eden-paz verify`。
- 汉化 `scr_cn.paz` 头部 XOR 为 0；其索引可用现有第二组索引密钥解开，共 22 个条目。原版索引密钥无法打开。
- `sys_cn` 与 `bg_cn` 同样使用对应组的第二组索引密钥；`mov_cn` 有独立视频材料。
- 汉化数据层已用 SLOTN 密钥族解码，`scr_cn` 22/22 和 `sys_cn` 2/2 通过 Rust 工具校验；姓名 CP932、正文 GBK，制表符规范化后解析。
- PM 是 PLUS＋MOSAIC 特典；用户游戏自带说明表示汉化版移除了 PM 模式。当前不将 PM 档案自动叠加到主故事。

## Android 结构

NativeActivity / winit 0.30 native-activity → wgpu 26 / GLES → 现有 Engine / VM；CPAL 音频；VFS 图像与动画缓存采用 128 MiB / 64 MiB 字节预算 LRU（不缓存未命中项），GPU 贴图预算 256 MiB。Java 只负责启动、权限、菜单、存档备注与错误界面。surface 挂起时释放，恢复时重建，VM 保留在内存。

启动契约见 `tyn-integration.md`。`LANGUAGE` 支持 `auto` / `ja` / `zh-CN`；中文归档按条目叠加，缺失项回退原版；中文存档使用 UTF-8。

## 证据

日志和截图证据保存在工作区外的本地验收目录，由执行会话最终回报给出路径；游戏资源、截图、日志、APK 不入 git。

Android 视频已实现 LibVLC 软件解码与 PAZ 范围读取，见 `android-video.md`，已在 MuMu `x86_64` 模拟器完成 `op.avi` 画面、声音与播完续接验收。
