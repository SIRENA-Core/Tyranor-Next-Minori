# 开发与验收状态

这是开发检查点，任务尚未交付完成。

已完成编译：Windows eden 与工具、Android arm64-v8a / x86_64 原生库、debug APK、未签名 release APK。完整 workspace cargo test 通过（新增 3 个存档测试；上游原有用例数为 0），Windows 与 WASM 编译通过。

未完成：汉化包数据解密与编码、Android 视频（本地原版 op.avi 是 AVI/WMV3，不能直接依赖 Android 平台解码器）、完整剧情验收、长时间内存增长验证、正式签名和发布。后两项发布动作本任务不授权。

## 资源调查

- 原版 scr.paz 的 25 个脚本全部通过 eden-paz verify。
- 汉化 scr_cn.paz 头部 XOR 为 0；其索引可用现有 scr 数据密钥解开，共 22 个条目。原版索引密钥无法打开。
- sys_cn 与 bg_cn 同样使用对应组的数据密钥解索引；mov_cn 有独立视频材料。
- 汉化数据层仍不能按原版算法解出可用脚本/PNG，尚未挂载 _cn 档案，不能声称中文已支持。
- PM 是 PLUS＋MOSAIC 特典；用户游戏自带说明表示汉化版移除了 PM 模式。当前不将 PM 档案自动叠加到主故事。

## Android 结构

NativeActivity / winit 0.30 native-activity → wgpu 26 / GLES → 现有 Engine / VM；CPAL 音频。Java 只负责启动、权限、菜单、错误界面。surface 挂起时释放，恢复时重建，VM 保留在内存。

启动契约见 tyn-integration.md。LANGUAGE 仍是预留字段，尚未实现语言切换；当前读取原版资源。必须完成中文实现后再给主 App 接入验收。

## 证据

日志和资源诊断产物在工作区外的固定验收目录，由执行会话最终回报给出绝对路径；游戏资源、截图、日志、APK 不入 git。
