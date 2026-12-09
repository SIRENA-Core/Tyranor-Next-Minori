# 开发与验收状态

这是开发检查点，任务尚未交付完成。

已完成编译：Windows eden 与工具、Android arm64-v8a / x86_64 原生库、debug APK、未签名 release APK。完整 workspace cargo test 通过（新增存档、音频采样率、混合编码和视频流读取测试；上游原有用例数为 0），Windows 与 WASM 编译通过。

未完成：完整剧情验收、长时间内存增长验证、正式签名和发布。后两项发布动作本任务不授权。

## 资源调查

- 原版 scr.paz 的 25 个脚本全部通过 eden-paz verify。
- 汉化 scr_cn.paz 头部 XOR 为 0；其索引可用现有第二组索引密钥解开，共 22 个条目。原版索引密钥无法打开。
- sys_cn 与 bg_cn 同样使用对应组的第二组索引密钥；mov_cn 有独立视频材料。
- 汉化数据层已用 SLOTN 密钥族解码，scr_cn 22/22 和 sys_cn 2/2 通过 Rust 工具校验；姓名 CP932、正文 GBK，制表符规范化后解析。
- PM 是 PLUS＋MOSAIC 特典；用户游戏自带说明表示汉化版移除了 PM 模式。当前不将 PM 档案自动叠加到主故事。

## Android 结构

NativeActivity / winit 0.30 native-activity → wgpu 26 / GLES → 现有 Engine / VM；CPAL 音频。Java 只负责启动、权限、菜单、错误界面。surface 挂起时释放，恢复时重建，VM 保留在内存。

启动契约见 tyn-integration.md。LANGUAGE 支持 auto / ja / zh-CN；中文归档按条目叠加，缺失项回退原版；中文存档使用 UTF-8。尚需完成设备上中文完整验收。

## 证据

日志和资源诊断产物在工作区外的固定验收目录，由执行会话最终回报给出绝对路径；游戏资源、截图、日志、APK 不入 git。

Android 视频已实现 LibVLC 软件解码与 PAZ 范围读取，见 android-video.md，当前等待设备实测。
