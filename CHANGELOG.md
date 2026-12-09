# 变更记录

## 0.1.0-dev（开发中，未发布）

- 从 ReMinori 原历史建立 SIRENA-Core 独立维护分支，保留 AGPL-3.0 与署名。
- 新增 Android NativeActivity 宿主、TYN Intent 入口、目录校验和独立存档目录。
- 新增触控点击、长按快进、返回菜单、存档备注弹窗，以及 wgpu surface 挂起与重建。
- 新增双 ABI 原生构建脚本和 Windows / WASM / Android CI；不自动创建 Release 或 tag。
- 新增汉化归档叠加、CP932 姓名与 GBK 正文混合编码、UTF-8 中文存档、内置中文字体栅格化；原版可独立选择。
- 新增 LibVLC 软件视频解码（`Rgba8Unorm` 纹理）与不落地的 PAZ 范围读取。
- 修复 Android GLES 离屏截图与存档缩略图硬编码 `Bgra8Unorm` 导致的校验 panic，并按表面格式回读像素；缺失贴图警告去重。
- 为 VFS 图像与动画缓存增加 128 MiB / 64 MiB 字节预算 LRU 并停止缓存未命中项，控制长程运行内存占用。
- 已在 MuMu 模拟器（Android 15.0 / `x86_64`）验证：中/日文版标题与正文、`op.avi` 播完续接、存读档与缩略图、设置重启保留、息屏/前后台切换、错误参数提示与连续快进至 `b005.sc`（约 13 分钟，内存平稳）。
- 仍待验证：`arm64-v8a` 真机、`ed.avi` 与视频跳过、完整通关剧情及正式签名发布。
