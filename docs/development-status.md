# 开发与验收状态

这是开发检查点，任务尚未正式发布。

通用 PAZ 适配正在 `dev/perseus` 分阶段进行：档案层来源、版本差异和未完成范围见 [PAZ 兼容检查点](paz-compatibility.md)。已补通用启动身份、入口和失败提示；MuMu 可进入夏空标题和日文开场，但在首个 playSE3 缺口处暂停，尚不可玩。详情见 validation.md。

已完成编译：Windows `eden` 与工具、WASM、Android `arm64-v8a` / `x86_64` 原生库、debug APK、未签名 release APK。完整 workspace `cargo test` 通过（含存档、音频采样率、混合编码、视频流读取、字体栅格化与 VFS 字节预算 LRU 测试）。

已完成 MuMu 模拟器（Android 15.0 / `x86_64`）实测：
- 启动契约与错误处理：缺 `MANAGE_EXTERNAL_STORAGE` 权限时弹窗提示；非法 `GAME_DIR`、不匹配 `GAME_KEY` 拒绝启动并显示明确错误，不闪退；游戏目录全程只读无写入。
- 中文版（`LANGUAGE=zh-CN`）：标题（16:10 居中比例）、新游戏、汉化组开场、`bg_cn` / `sys_cn` / `scr_cn` 叠加、立绘/背景/文字框、中文字体渲染、Oboe/AAudio 48000Hz 音频（BGM/语音/SE）、点击推进与长按快进、返回键菜单与「退出到 TYN」。
- 视频（`op.avi`）：LibVLC 3.x 软件解码 + PAZ 范围流式读取 + GLES `Rgba8Unorm` 纹理渲染，画面清晰且色彩正常，音频输出正常，一周目 `skip=false` 播完自动续接后续剧情并释放播放内存。
- 存档、读档与设置：存档缩略图（已修复 Android GLES `Rgba8Unorm` 离屏格式冲突）与 `.sav` 落盘到 `filesDir/games/<GAME_KEY>/userdata`；杀进程重进后读档恢复场景与缩略图正常；设置修改写入 `settings.tsv` 并在重启后保留。
- 生命周期：息屏锁屏再亮屏解锁、HOME 切后台再切回前台，进程未重建、画面与触控正常恢复。
- 长程快进与内存稳定性：从开场连续快进跨越 `a001` → `b001` → `b002` → `b003`（含 `op.avi`）→ `b004` → `b005`（至 `b005.sc` 第 832 行），累计运行约 13 分钟，内存由 337 MiB PSS 平稳平台化在 510–513 MiB PSS（571–574 MiB RSS），无未实现指令警告、无崩溃。
- 日文版（`LANGUAGE=ja`）：标题与正文渲染正常，平假名/片假名/汉字无方块缺失。

待验证 / 未进行：
- `arm64-v8a` 真机实测（仅在 `x86_64` 模拟器验证）。
- `ed.avi` 与二周目 `skip=true` 视频手动跳过实测。
- 完整通关至结局（仅推进至 `b005.sc` 第 832 行）。
- 正式签名密钥与 Release 发布（本阶段不授权）。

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
