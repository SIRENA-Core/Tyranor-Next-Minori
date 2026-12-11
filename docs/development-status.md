# 开发状态

版本 `0.3.0-dev`（versionCode 3）。开发中，未发布 Release，未做正式签名。

## 已实现

- **启动**：TYN 标准启动协议与 `SETTINGS_JSON`，兼容 versionCode 2 的旧参数。见 [TYN 集成说明](tyn-integration.md)。
- **封包**：PAZ v0 / v1 / v2、分卷、按数据自动选密钥方案。见 [PAZ 兼容范围](paz-compatibility.md)。
- **汉化**：覆盖层 PAZ、`.mys`、FUYINPAK 背景、`name.acr`；原版与汉化脚本按 CP932 / GBK 混合解码。
- **演出**：多图层舞台与立绘、过渡与特效、选项分支、多路音效、影片、图层内嵌视频、`.ass` 影片字幕。
- **界面**：原生标题、设置、鉴赏（缺美术资源时用宿主按钮回退）、场景回想、回看、存读档、[屏上快捷栏](quickbar.md)。
- **降级**：缺指令、缺资源、解码失败默认记 `WARN` 后跳过或回退；缺密钥、缺入口、索引损坏等仍明确报错。`MINORI_STRICT=1` 可恢复严格模式。

## 已验证

MuMu 模拟器（Android 15 / `x86_64`）上，eden\*、《夏空的英仙座》、《永不落幕的前奏诗》及其 BugBug 序章做过原版与汉化的功能和界面检查。四者的原版与汉化脚本静态扫描（versionCode 2 时）没有未实现或部分实现的指令。明细见 [验收记录](validation.md)。

CI 在 Windows 上跑 Java 契约测试和 `cargo test`，并编译 WASM 与 Android 双 ABI。

## 未验证与限制

- 与 TYN 主 App 的联调；TYN 侧接入还没有随正式版发布。
- `arm64-v8a` 真机。
- 任何一部作品的完整通关。
- 真实的 PAZ v0 游戏。
- Windows 桌面端图层视频的实际画面（只有编译和单测）。
- 浏览器端不支持挂载分卷。
- 样本以外的 Minori 作品，即使密钥已收录。
- 游戏还在后台时再次启动，不会应用新下发的设置。
- BugBug 序章设置页的音量行标注与引擎接法对不上。

正式签名与 Release 发布不在目前的授权范围内。
