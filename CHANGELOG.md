# 变更记录

## 0.3.0-dev（versionCode 3，开发中，未发布）

- 支持 TYN 标准启动协议（`PROTOCOL_VERSION = 1`），旧参数路径保留。
- 接收 `SETTINGS_JSON`：游戏语言、三项文字速度、三项音量、推进时停止语音、画面效果、立绘动画、快捷栏。没下发的项保留游戏内现值，越界整数夹到 0..100，类型错的字段忽略。
- 游戏还在后台时再次启动：参数相同回到原会话，目录、语言或设置变了就重启游戏进程再应用。
- 进后台时写一次全局进度。
- 宿主提示弹窗按 `LOCALE` 显示中文、日文或英文。
- 修正子目录布局设置界面的消息速度滑块方向（该界面左慢右快）。
- 新增 `MinoriLaunchRequest` 的 JVM 契约测试并接入 CI。

## 0.2.0-dev（versionCode 2，开发中，未发布）

- 不再限定 eden：从 PAZ 头推导作品身份，`PROFILE=auto`；支持 PAZ v1 / v2 多种密钥方案、分卷读取，新增 v0 档案层。
- 汉化支持扩展到 `*_cn.paz` / `cn*.paz`、MoleBox / STELPACK `.mys`、FUYINPAK 背景和 `name.acr` 姓名表。
- 补齐多图层舞台与立绘、选项分支、多路音效等脚本指令；缺指令、缺资源默认记日志降级，不中断游戏。
- 新增图层内嵌视频、外挂 `.ass` 影片字幕、场景回想、子目录原生标题 / 设置 / 鉴赏界面。
- 修复含全角字符的资源名解密错误，以及汉化包里混入 GBK 文件名时的解码问题。
- 新增剧情画面屏上快捷栏。
- 新增脚本指令覆盖统计工具 `minori-probe coverage`。

## 0.1.0-dev（versionCode 1，开发中，未发布）

- 从 ReMinori 原历史建立 SIRENA-Core 独立维护分支，保留 AGPL-3.0 与署名。
- 新增 Android NativeActivity 宿主、TYN Intent 入口、目录校验和独立存档目录。
- 新增触控、返回菜单、存档备注弹窗和 wgpu surface 挂起重建。
- 新增汉化归档叠加、CP932 / GBK 混合编码、内置中文字体、LibVLC 软件视频解码。
- 新增双 ABI 原生构建脚本和 Windows / WASM / Android CI。
