# 变更记录

## 0.1.0-dev（开发中，未发布）

- 从 ReMinori 原历史建立 SIRENA-Core 独立维护分支，保留 AGPL-3.0 与署名。
- 新增 Android NativeActivity 宿主、TYN Intent 入口、目录校验和独立存档目录。
- 新增触控点击、长按快进、返回菜单，以及 wgpu surface 挂起与重建。
- 新增双 ABI 原生构建脚本和 Windows / WASM / Android CI；不自动创建 Release 或 tag。
- 新增汉化归档叠加、CP932 姓名与 GBK 正文混合编码、UTF-8 中文存档；原版可独立选择。
- 新增 LibVLC 软件视频解码与不落地的 PAZ 范围读取。
- 仍待完成：完整模拟器剧情、视频、存读档、生命周期与持续内存验收。
