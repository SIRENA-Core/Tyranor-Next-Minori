# 开发状态

以下说明 0.4.3（versionCode 7）的实现范围。设备和语言证据见[验收记录](validation.md)，逐项检查方法见[适配指南](porting-guide.md)。

## 源码入口

| 路径 | 负责的边界 |
| --- | --- |
| [android](../android/) | Java 启动入口、权限、身份与进程切换、打包和 JVM 测试 |
| [formats](../crates/formats/src/) → [vm](../crates/vm/src/) | PAZ、脚本与 include、存档格式，脚本执行与等待 |
| [engine](../crates/engine/src/) | VFS、舞台、音频、原生界面与状态恢复 |
| [game](../crates/game/src/) / [web](../crates/web/) | 桌面和 Android 入口、[快捷栏](quickbar.md)，以及 WASM 后端 |
| [探针](../crates/tools/src/bin/) / [工程工具](../tools/) | 资源与脚本诊断，构建、字体生成和样本检查 |

## 已实现

- **启动**：TYN 标准启动协议与 `SETTINGS_JSON`，兼容 versionCode 2 的旧参数；游戏在后台时参数变了会重启游戏进程。见 [TYN 集成说明](tyn-integration.md)。
- **封包**：PAZ v0 / v1 / v2、明文 PAZ、外层整文件加密、分卷、编号补丁包（`{group}1..9.paz`）、按数据自动选密钥方案、`.inc` 脚本解密。见 [PAZ 兼容范围](paz-compatibility.md)。
- **汉化与排版**：覆盖层 PAZ、`.mys`、FUYINPAK 背景、`name.acr`、原生/官方中文版与 `*_cn` 附加子目录；原版与汉化脚本按 CP932 / GBK 混合解码；运行时自动加载游戏目录 `plugin/*.font`；西文按词换行、中日文按字换行。
- **演出**：多图层舞台与立绘（含 `@stage` 六参数与子目录图层路径）、过渡与特效（`.screen`/`.overlay`/`.frame`/`.cutin`/`Cutin`/`Snow`/`SnowH`/`Snow2H`/`WScroll2`/`WScrollST`/`.shakeScreen O`/`.rotateFG`/`.char seq`）、单 Pass 硬件混合管线（`_sc` 滤色 / `_ml` 正片叠底 / `_ad` 加法）、读档恢复活跃立绘与胶片噪点图层（`host_ActiveChars`）、选项分支、多路音效（含 H 场景音效通道）、影片（`.movie` / `.movie2`）、图层内嵌视频、`.ass` 影片字幕。
- **界面**：同时识别扁平文件名与子目录素材两套原生界面族，按游戏自有整屏素材尺寸自动决定画布（800×600 / 1024×640 / 1280×720），缺素材时才走宿主回退界面；支持从原程序 PE 表与脚本通用推导路线选择和场景回想入口（`crates/engine/src/ui_derive.rs`）。
- **运行错误**：未知指令、部分贴图或影片解码失败默认可记 `WARN` 后跳过或回退。基础索引、密钥和入口失败会阻断加载。进程环境变量 `MINORI_STRICT=1` 用于定位支持严格检查的路径，不是 TYN 设置。汉化另见[错误处理](paz-compatibility.md#汉化数据与字体)。

## 动画与存档

0.4.2 修复 SQZ 被静态图覆盖、换姿势时旧动画过早释放、同景卷轴重置和夏空 scrollXF 的时长与曲线。舞台以 100 Hz 逻辑时钟推进，SQZ 按资源帧率取帧。参见[时序和取景审计](audit-2026-12-13.md)，该文以 0.4.1 为起点，记录后续分阶段修复。

[engine.rs](../crates/engine/src/engine.rs) 的 `save_to` 在存在脚本 override 时选 `write_port_sav`，否则用 `write_sav`。读档先停止旧语音再重放当前消息。新档包含卷轴与过渡遮罩，旧档缺失字段无法补回，SQZ 从首帧起播。另见[存档身份](tyn-integration.md#作品身份与存档)与[视频后端](android-video.md)。

## 界面原生化与回退清单

按资源布局归纳可用实现。原生指使用游戏素材重建界面，具体作品是否有该入口、是否实测、操作是否一致须另查验收记录。缺对应素材或独立布局时才使用宿主回退绘制。

| 界面 | 扁平界面族（eden\* / 夏空 / 魔女爱丽丝 / ef） | 子目录界面族（前奏诗 / 序曲 / GENESIS） | 回退依据（若有） |
| --- | --- | --- | --- |
| 标题页 | 原生（兼容 `topmenu0..3.png` 与 `*over.png`） | 原生（`topmenu\`） | — |
| 路线选择 / `ask` 确认页 | 无此页 | 原生（`topmenu\SelectRoute*` + `ask*`，PE/脚本通用推导） | — |
| 存读档页 | 原生 | 原生（`saveload\`） | — |
| 通用确认框 | 宿主弹窗 | 原生（`dlg\dyn*`） | 扁平界面族游戏无独立 `dlg\dyn*` 弹窗素材 |
| 设置页 | 原生（`configBase.png`，通用推导勾选框坐标、点击区、PE/`voice.paz` 角色静音映射与任意项持久化） | 原生（`config\`，按底图自动推导滑轨/勾选/角色项，含 H 场景音效与角色静音映射） | — |
| 侧边菜单 / 右键菜单 | 原生（有 `rclick` 素材时） | 原生（`sidemenu\`、`rclick\`；切入设置/存读档时自动收起） | 无右键底图素材的作品改走屏上快捷栏 |
| 回看（Backlog） | 原生 / 宿主列表 | 原生列表式（`backlog\`） | 早期扁平作品无独立回看底图时走宿主文本回看 |
| MEMORIES 总入口 | 原生（夏空 / 魔女爱丽丝 / eden\*） | 原生（`memories\`，无叠层遮盖） | `ef` 两部缺少独立鉴赏入口底图，走宿主回退 |
| CG 鉴赏 | 原生（夏空 / 魔女爱丽丝 / eden\*） | 原生（`memories\cg\`） | `ef` 两部无原生 CG 鉴赏底图，走宿主自适应网格回退 |
| 音乐鉴赏 | 原生（夏空 / 魔女爱丽丝 / eden\*） | 原生（`memories\music\`） | `ef` 两部无原生音乐鉴赏底图，走宿主列表回退 |
| 场景回想 | 原生（夏空） | 原生（`memories\recall\`，PE/脚本通用推导） | 魔女爱丽丝无独立 H 回想页；`ef` 无原生回想底图 |

## 作品与共用实现

### 1. ef - the first tale. / ef - the latter tale.
- Tab 分隔指令、first tale 密钥方案、原生中文版与 `r18_cn` 附加子目录、800×600 画布版式、latter tale 汉化包（编号补丁包、明文 PAZ、外层整文件加密）、`.movie2` 独立音轨影片、全局通关/结局标记判定（`crates/engine/src/completion.rs`）。
- 实现 `.screen`、`.overlay`、`.frame`、`.cutin`、`.effect Cutin / Snow / SnowH / Snow2H / WScroll2`、`.shakeScreen O`、`.rotateFG`，以及 first tale 初版（`[j]`）与优化演出（`[e]`）双版本切换。

### 2. 魔女爱丽丝 STORY #01 / #02（すぴぱら 官方中文版）
- 逆向 `sppl1_en.exe` / `sppl2_en.exe` 的 PAZ 密钥与口令（两章共用，`.data` 取负密钥 + `.chm` 文件名 RC4 加密口令），按通用方式收录进 `paz_schemes.rs`。
- 实测核实两章均为**官方中文版**（正文全简体中文，自带 `plugin/sppl_font.font` Noto Sans SC Medium，OFL 1.1）。运行时自动加载 `plugin/*.font`（设置页去掉目录前缀防止折行）；同时支持西文按词换行与中日文按字换行。
- 补齐 `.char seq` 连号帧动画、`\p` 句内断点、脚本漏换行容错（`.wait 100.transition ...` / `.char pos ...char keep ...`）、空 `.playSE` 按原程序忽略、`topMenu1..3.png` 标题图探测。
- 通用补齐扁平与子目录设置页角色配音推导：从 `configBase.png` 边缘对比度检测全部勾选框并按版式顺序生成点击区，从 PE 指针表（无 PE 时回退 `voice.paz` 前缀频次）推导角色语音键并支持未知前缀归入 `etc` 静音，以及 `settings.tsv` 任意数量角色键持久化（不再局限于 5 项或 10 项）。

### 3. TRINOLINE: GENESIS 与子目录原生界面族
- 支持子目录原生界面族（前奏诗、序曲与 GENESIS 共同受益）：`saveload\`、`dlg\dyn*`、`sidemenu\`、`rclick\`、`memories\`（含 CG/音乐/回想与叠层修复）、`topmenu\SelectRoute` + `ask` 页、`backlog\`、`config\`（含 H 场景音效 `volumeHSE`/`muteHSE`）。
- 路线选择与场景回想走通用推导（`crates/engine/src/ui_derive.rs`：结合 PE、底图与脚本推导），并配有纯合成的端到端单元测试（覆盖有/无 PE 两种路径）。`engine.rs` 优先取 PE 表，`profile.rs` 保留 GENESIS 的路线及回想顺序作为兜底。路线无有效映射时按从左到右排列，回想无法确定版面时退回通用列表。
- 补齐 `.inc` 脚本解密、`@stage` 六参数与子目录图层路径（剥离 `[nolipsync:...]` 前缀）、`_sc/_ml/_ad` 单 Pass 硬件混合管线、读档后恢复胶片噪点与立绘图层（`host_ActiveChars`）、以及 `.effect WScrollST` 卷轴叠加与角色摇摆表插值。

## 脚本覆盖基线

下表保留 0.4.0 阶段的 `minori-probe coverage` 记录（9 部作品、14 组脚本），与后续审计的 9 组默认语言样本分开统计。结果如下（按命令行计数；原程序查表失败或本身忽略的行单列在 `ignored_by_original`，不充作已实现）。统计不表示已完整通关或与原程序逐帧一致。

| 作品 | 模式 | 未实现 | 部分实现 | 命令行数 | 原程序忽略 |
| --- | --- | ---: | ---: | ---: | ---: |
| ef - the first tale. | `auto`（简中） | 0 | 0 | 32,461 | 73（`[j]` 冒号/全角分号备注） |
| ef - the latter tale. | `auto`（汉化） | 0 | 0 | 49,680 | 3（错词/正文行） |
| ef - the latter tale. | `ja`（日文） | 0 | 0 | 49,668 | 2（错词/正文行） |
| eden\* | `auto`（汉化） | 0 | 0 | 16,344 | 0 |
| eden\* | `ja`（日文） | 0 | 0 | 16,337 | 0 |
| 魔女爱丽丝 STORY #01 | `auto`（官方中文） | 0 | 0 | 26,998 | 1（无参 `.playSE`） |
| 夏空的英仙座 | `auto`（汉化） | 0 | 0 | 54,539 | 0 |
| 夏空的英仙座 | `ja`（日文） | 0 | 0 | 54,539 | 0 |
| 永不落幕的前奏诗 | `auto`（汉化） | 0 | 0 | 79,865 | 0 |
| 永不落幕的前奏诗 | `ja`（日文） | 0 | 0 | 79,865 | 0 |
| 永不落幕的前奏诗 序曲 | `auto`（汉化） | 0 | 0 | 1,238 | 0 |
| 永不落幕的前奏诗 序曲 | `ja`（日文） | 0 | 0 | 1,238 | 0 |
| TRINOLINE: GENESIS | `auto`（汉化） | 0 | 0 | 42,498 | 0 |
| 魔女爱丽丝 STORY #02 | `auto`（官方中文） | 0 | 0 | 24,957 | 0 |

## 未验证与限制

- `arm64-v8a` 真机。
- 任何一部作品的完整通关。
- 真实的 PAZ v0 游戏。
- Windows 桌面端图层视频的实际画面（只有编译和单测）。
- 浏览器端不支持挂载分卷。
- 样本以外的 Minori 作品，即使密钥已收录。
- `ef - the latter tale.` 标题中间阶段（原程序按 `pre001`、`ef_321_01`、`ef_415_01`、`ef_609_01` 切 `title1`～`title4`，宿主在通关前保持 `title1.png`）。
- 《永不落幕的前奏诗 序曲》汉化版设置页底图的三行音量标错（“角色语音 / 效果音 / H场景效果音”）。引擎按日文原版底图接为 BGM / 语音 / 音效，这是汉化素材的问题，不按作品打补丁。
- 《TRINOLINE: GENESIS》测试样本为覆盖式民间汉化硬盘版，目录内无日文原版封包，无法切回日文；`WScrollST` 在 FDF02 已有手机量速和平板画面记录，光层独立相位待确认。

## 脚本与播放控制（包 A，未发布）

升级说明：已读记录按脚本重新累计，中日文同名脚本共用。旧版全局 readflags.bin 无法区分脚本，保留原文件、不导入。新表每 16 条新增记录或离开脚本时写入；强制结束进程可能丢失最近一批。

自动存档：按 autoSaveCycle 条命令（默认 200）或选项、影片触发，**周期与触发点待确认**。优先取直线脚本事件前的台词；分支跳入且没有前置台词时延至下一可存台词。独立 edenAuto0001–0005 循环，按 autoSaveBacklogLimit 截取最近回看；子目录族读档页底部显示自动档，无该栏的界面族只写不增入口。原生端缩略图只取背景，后台串行写盘，队列满或写失败只记日志；杀进程可能丢失尚未写完的档。
