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
- 两款游戏的完整通关至结局（本阶段验证所有必要功能与界面，不跑完整通关）。
- 夏空外挂 `.ass` 视频字幕渲染与 Memories 场景回想（Flashbacks）入口。
- 其它未实测 Minori 作品的运行时兼容（详见 `paz-compatibility.md`）。
- 正式签名密钥与 Release 发布（本阶段不授权）。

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
