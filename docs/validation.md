# 验收记录（0.2.0-dev）

本记录覆盖核心可玩流程，**不代表完整通关或全部硬件兼容**。未发布 Release，未生成正式签名密钥。主 App 接入另行进行，本仓库不包含主 App 改动。

## 环境与结果

MuMu 模拟器，Android 15，x86_64。最终使用实例 0；最初曾在实例 1 安装测试宿主及游戏副本，收到实例隔离要求后停止使用实例 1，未删除其数据。源游戏只读，所有测试写入均在模拟器宿主内部数据目录。

| 检查 | 结果与范围 | 本地证据文件名 |
| --- | --- | --- |
| Windows 单测与构建 | workspace 单测 10 项通过；桌面 eden 编译通过 | CI 日志的 windows job |
| WASM | eden-web 编译通过 | CI 日志的 wasm job |
| Android 构建 | arm64-v8a / x86_64 原生库；debug 与未签名 release APK 通过；CI 原生库使用 release 优化 | CI 日志的 android job |
| 中文标题与正文 | 标题、新游戏、中文文字、背景/立绘、文字框、归档叠加正常 | cn-01-title.png、cn-06-scene.png、v2-16-b003-standing.png |
| 日文 | 强制 ja 可进入标题与正文，假名及汉字正常 | v2-24-ja-title.png、v2-24-ja-story.png |
| 音频 | BGM、语音、音效输出；CPAL / Oboe / AAudio 使用可用采样率 | 模拟器运行记录；音频诊断日志 |
| 触控 | 单击推进、长按快进、返回键菜单及取消 | cn-07-menu.png；运行记录 |
| 视频 | op.avi 软件解码，画面/声音、完整播放、播完续接 | v2-18-op-later.png、v2-19-op-later2.png、v2-20-after-op-finish.png |
| 存档与读档 | 槽位、备注、缩略图；杀进程重进后恢复 | v2-06-after-save2-fixed.png、v2-09-load-page1-thumb.png、v2-10-loaded-scene.png |
| 设置 | 修改后写入 settings.tsv，重启保留 | v2-07-settings.png、v2-08-settings-persisted.png |
| 生命周期 | HOME 后回来、锁屏再解锁，进程与 VM 保留、surface/音频恢复 | v2-11-after-bg-lock.png；运行记录 |
| 退出与错误 | 返回菜单退出；非法目录和不匹配 GAME_KEY 明确提示 | v2-22-err-dir.png、v2-23-err-key.png |
| 连续推进 | a001 → b001 → b002 → b003 / OP → b004 → b005 第 832 行，约 13 分钟；未见崩溃或未实现指令警告 | v2-14-mid-story.png、v2-21-longrun-end.png |
| 内存 | 上述推进期间 PSS 从约 337 MiB 增至约 510–513 MiB 后平稳；CPU 图像/动画缓存已有 128 / 64 MiB 预算 | 运行时采样记录；VFS LRU 单测 |

截图、日志与 APK 均保存在仓库外的固定本地验收目录，交付报告提供绝对路径。截图是局部结果证据，不能单独证明音频质量、所有剧情或长期稳定性。CI 日志可由 Actions 下载，关联提交和运行链接见交付报告。

## 未验证与限制

- 没有连接或操作手机，ARM64 只完成交叉编译，未做真机运行验证。
- 尚未验证 ed.avi、二周目 skip=true 视频跳过及完整结局；已验证的是开场 OP。
- 13 分钟快进不能替代数小时连续游玩，也不能证明所有场景都已兼容。
- PM / PLUS＋MOSAIC 特典不自动叠加进主故事；该汉化版的 PM 模式不可据此声称支持。
- 其它发行版、其它 Minori 作品及不同 PAZ 密钥族未逐一验证；当前 profile 仅 eden。
- 游戏目录识别、宿主安装检测与更新尚未接入 TYN 主 App，见 [启动契约](tyn-integration.md)。

建议后续先做主 App 的协议接入与回归，再补结尾视频、完整通关和 ARM64 图形/音频驱动覆盖。禁止以开发 APK 替代正式签名发布流程。

## 第三阶段：通用运行时、双模式汉化与双作必要界面验收

- 环境：MuMu 模拟器实例 0（Android 15 / `x86_64`）；源游戏目录全程只读，所有存档、解锁 `system.dat` 与设置均写在宿主 `filesDir/games/<GAME_KEY>/userdata/`。
- 自动验证：Rust workspace 单测 64 项全部通过（含混合编码 `.message` 角色名 / GBK `.select`、多路 `playSE`、`.select` 分支、MoleBox/STELPACK `.mys` 校验、PAZ 分卷、SQZ）；Java `MinoriProfileTest` 通过；Windows、WASM、`arm64-v8a` / `x86_64` 原生库与 debug / 未签名 release APK 全部构建通过。
- `eden*` 补完必要界面与视频（`LANGUAGE=auto`→`zh-CN` PAZ 与 `LANGUAGE=ja` 原版对等通过）：
  - Memories 解锁（宿主 `userdata/system.dat` 写入 `eden_D001=1`）、CG 鉴赏网格与全屏大图、音乐鉴赏与播放、`op.avi` 手动点击跳过（`skip=true`）并按 `exitFromEvent=999` 返回 Memories。
  - `ed.avi` 实画帧验证：汉化模式自动走 `mov_cn.paz` 显示中文字幕，原版模式走 `mov.paz` 显示日文字幕。
  - 回看记录（`Back`→「回看记录」）翻页与点击语音重放、自动播放、快进、存读档翻页保存/删除槽位/覆盖槽位、设置界面、返回标题。
- 《夏空的英仙座》完整必要功能与界面（`PROFILE=auto`，`LANGUAGE=auto`→`perseus_chs.mys` 汉化与 `LANGUAGE=ja` 原版对等通过）：
  - 标题（1280×720 动态分辨率）、设置界面（汉化与日文底图及控件均正常；日文版设置页字体预览框长文本略与下方 Play Mode 标签重叠，属轻微排版瑕疵）。
  - 剧情推进：多图层 `.stage`、`.char`、立绘 `tEXt` 偏移对齐、中文正文与 CP932 角色名混合解码无乱码、语音/BGM/`playSE3`/`.effect2` 正常运行、无未实现指令报错。
  - 视频：`op.avi` 播放与手动点击跳过，按非零 `exitFromEvent=1` 返回 Memories。
  - 存读档（翻页保存、删档、覆盖、读档恢复）、回看记录与语音重放、自动播放、快进。
  - 选项分支：读入宿主 `userdata` 中指向 `K06_01.sc` 第 94 行的测试槽位，中文显示「花田 / 溪流 / 图书馆 / 望楼」、日文显示「花畑 / 沢 / 図書室 / 望楼」；分别选择第 1 项与第 2 项确认进入对应路线（`K06_02.sc` 与 `B01.sc`）。
  - 鉴赏：宿主 `userdata/system.dat` 解锁后，Memories / CG 鉴赏（5×3 网格与全屏查看）/ 音乐鉴赏（曲目列表与 OGG 播放）/ Movie 均正常。
  - 生命周期与退出：HOME 切后台后从最近任务恢复至 `MinoriActivity` 正常，返回标题与「退出到 TYN」正常退出。
- 仍待验证 / 已知限制：
  - `arm64-v8a` 真机运行未测（仅交叉编译通过）。
  - 两作完整通关未跑（本阶段只验收必要功能与界面）。
  - 夏空外挂 `.ass` 影片字幕渲染与 Memories 场景回想（Flashbacks）未实现。
  - 其它未实测 Minori 作品及 v0 档案格式未验证。

新契约见 tyn-integration.md；已收录密钥与未实测范围见 paz-compatibility.md。日志与截图保存在仓库外的本地证据目录，未提交任何游戏数据。

## 屏上快捷栏验收

- 环境：MuMu 模拟器实例 0（x86_64），1920×1080 横屏；两款游戏均打过汉化补丁，`auto`（汉化）与 `ja`（原版）分别测试。每项点到确认生效即止，未跑剧情。
- 自动验证：workspace `cargo test` 76 项通过（含快捷栏 12 项：内置字体覆盖全部文字、6 种屏幕布局、触摸状态机、确认框、位置记忆）；桌面 `eden`、WASM、`arm64-v8a` / `x86_64` debug 与未签名 release APK 构建通过。
- 四种组合均实测：标题画面隐藏、收起/展开、自动与快进高亮、隐藏文本框与点按恢复、回看打开/关闭、快速存档后推进再读回原句、存档/读档/设置界面打开与返回、返回标题的取消与确认。
- `eden*` 黑边 96px，把手与单列面板整个落在黑边内；《夏空的英仙座》无黑边，把手贴右缘，展开时双列面板临时盖住右上区域，不遮文本框。
- 仅在 `eden*` 汉化模式测过：长按快进与松手停止、长按说明、拖动换边并记忆、闲置变淡与自动收起、菜单开关关闭/开启且重启保留、视频与鉴赏界面隐藏、键盘 Ctrl / Enter / 空格 / H / F5 / F9 / Esc。`A` 键与“遇到未读文本停止”提示分别在《英仙座》原版、汉化模式测过。
- 未验证：`arm64-v8a` 真机；其它分辨率与密度仅有单测布局覆盖；`.select` 选项画面与快捷栏的配合；日文版“未读停止”提示的实机显示。

## 第四阶段：通用兼容性、遗留修复与四作快速回归（`dev/yorino`）

- 环境：MuMu 模拟器实例 0（Android 15 / `x86_64`，1920×1080 横屏）；未碰实例 1 与真机；四款测试目录全程只读，用户数据均写宿主 `filesDir/games/<GAME_KEY>/userdata/`。
- 自动验证：
  - `cargo test --workspace --exclude eden-web`：94 项全部通过（含 `ass` 解析 10 项、`flashback` 通用发现、`coverage` 静态统计、降级/严格模式切换、PAZ v0 合成归档与替换表视频流、新增脚本指令与图层动画）。
  - `cargo check -p eden`（Windows）、`cargo check -p eden-web --target wasm32-unknown-unknown`（WASM）、Java `MinoriProfileTest` 39 项、Android `arm64-v8a` / `x86_64` debug 与未签名 release APK 全部通过。
- 静态脚本指令覆盖（`minori-probe coverage`，四作 `ja` 与 `auto` 双模式）：
  - `eden*`：16,337 / 16,344 条指令 → 未实现 0、部分实现由 7 降至 0。
  - 《夏空的英仙座》：54,539 条指令 → 未实现 0、部分实现由 29 降至 0。
  - 《永不落幕的前奏诗》：79,865 条指令 → 未实现由 31 降至 0、部分实现由 254 降至 70（均为图层内嵌 `.char movie`，静态图安全降级）。
  - 《永不落幕的前奏诗》BugBug 序章：1,238 条指令 → 未实现由 1 降至 0、部分实现 0。
- 遗留问题与新增能力实测：
  - 夏空日文设置页：字体预览框与下方 Play Mode 标签分离清晰，无重叠。
  - 外挂 `.ass` 影片字幕：夏空汉化播放 `op.avi` 日志确认加载 38 条字幕，画面顶部日文歌词与底部中文歌词叠加清晰；夏空日文播放 `op.avi` 未加载中文 `.ass`。
  - Memories 场景回想：夏空汉化与前奏诗汉化均成功打开 3×4 分页场景回想列表（前奏诗自动显示缩略图）；夏空汉化点击首个条目正常进入回想场景并显示 CG 与中文字幕。
  - 前奏诗无 `memOp.sc` 兜底播放：从宿主回退鉴赏菜单点击影片鉴赏正常启动 `op.avi`（1280×738 首帧渲染正常）。
  - `eden*` 日文开场：确认原版前 ~55 秒无对话框属脚本未开 `.panel 1` 的原版演出，修复过渡期 VM 暂停与正向帧数时长后，实机捕捉到开场 `ev001.png` 闪回画面及 60 秒后蓝天正文字幕。
- 四作快速回归（原版 `ja` / 汉化 `auto`）：
  - `eden*`：原版开场闪回与进正文通过；汉化标题、进剧情、写盘存档（`eden0010.sav`）与读档恢复通过。
  - 《夏空的英仙座》：原版设置页与 `op.avi` 通过；汉化进剧情、存读档闭环、场景回想与带 `.ass` 字幕 `op.avi` 通过。
  - 《永不落幕的前奏诗》：原版/汉化宿主回退标题、进剧情、汉化 FUYINPAK/ACR 覆盖、存读档闭环、宿主回退鉴赏/场景回想与 `op.avi` 兜底播放通过。
  - 《永不落幕的前奏诗》BugBug 序章：原版/汉化进剧情（无参 `.panel` 不报错）及汉化存读档闭环通过。
- 仍待验证：
  - `arm64-v8a` 真机实测。
  - 四作完整通关至结局及前奏诗图层内嵌 `.char movie` 动态视频播放。
  - 真实 PAZ v0 游戏包实机验证（当前仅有合成数据单测）。
  - 未实测 Minori 作品的实机兼容（虽有优雅降级兜底，不宣称未经实测作品完全兼容）。

## 第五阶段：图层内嵌视频、编码与原版子目录界面验收（`dev/compat-2`）

- 环境：MuMu 模拟器实例 0（Android 15 / `x86_64`，1920×1080 横屏）；未重启或关闭实例，未碰其它实例与真机；四款测试目录全程只读，用户数据均写宿主 `filesDir/games/<GAME_KEY>/userdata/`。
- 自动验证：
  - `cargo test --workspace --exclude eden-web`：101 项全部通过（含 `cp932_or_gbk_to_string`、汉化非正文混合编码、`key_bytes` 全角文件名 CP932 RC4 密钥、图层视频管理器与上限降级、子目录配置/标题/鉴赏布局）。
  - `cargo build -p eden --locked`（Windows）、`cargo build -p eden-web --target wasm32-unknown-unknown --locked`（WASM）、Java `MinoriProfileTest` 39 项、Android `arm64-v8a` / `x86_64` 原生库及 debug / 未签名 release APK 全部通过。
- 静态脚本指令覆盖（`minori-probe coverage`，四作 `ja` 与 `auto` 双模式，共 8 组组合）：
  - 全部 8 组组合 `partial = 0`、`unimplemented = 0`，`cp932` 解码告警由多条降至 `0`（证据：`coverage-after.txt`、`coverage-warnings.txt`）。
  - 《永不落幕的前奏诗》`partial` 由 70（`movie(static-fallback)`）降至 `0`，79,865 / 79,865 条指令均为 `implemented`。
- 改动点原版（`ja`）与汉化（`auto`）双模式实测：
  - **前奏诗 `.char movie` 动态循环与层级（`A01.sc:183`，`sayo_bg0353a01_00trim_left.avi`）**：原版与汉化日志均确认「启动图层内嵌视频循环播放」且约 50 ms 内出首帧（`1280×738`）；每 2 秒连拍 3 帧像素差确认车窗背景视频持续动态循环（约 0.50%–0.54% 画面区域变化），且 `z=100` 视频层位于 `z=200` 角色立绘、`z=300` 前景乘客与文本框之下，层级与透明叠加正确（`yorino-cn-charmovie-t0..t2.png`、`yorino-ja-charmovie-t0..t2.png`、`yorino-*-charmovie.log`）。
  - **前奏诗本篇原版/汉化标题、设置、鉴赏与 OP**：原版与汉化标题均显示完整 1280×720 原作/汉化底图与高亮按钮（不再退回深色底文字菜单）；设置页滑块、勾选框与字体预览对齐无误；Memories 鉴赏底图与按钮高亮正常；`op.avi` 正常播放（`yorino-cn-title/config/memories/op.png`、`yorino-ja-title/config/memories.png`、`yorino-*-ui.log`）。
  - **前奏诗 BugBug 序章原版/汉化标题、设置、剧情与存读档**：原版与汉化标题均渲染完整原画（不再退回深色文字菜单），设置页原版/汉化底图与控件正常；默认汉化进剧情与快速存读档（`AP01H.sc:8`）闭环通过（`yorino-trial-cn-title/config/story/after-load.png`、`yorino-trial-ja-title/config.png`、`yorino-trial-*.log`）。
  - **前奏诗汉化 `B08.sc:660` 全角 `ｍ` 背景图（`sayo_bg0030ｍ52_01.png`）与存读档**：实机清晰显示 1280×720 走廊背景图与对应中文对白，日志无 `cp932` 告警、无 `PNG 解码失败`、无 `贴图缺失`，快速存读档（`b08.sc:662`）通过（`yorino-cn-b08-fullwidth.png`、`yorino-cn-b08-after-load.png`、`yorino-cn-b08.log`）。
- 四作快速回归（默认启动进剧情、存读档一次、视频一次）：
  - `eden*`（`auto` 汉化）：标题、进剧情、快速存读档（`a001.sc:11`）、`op.avi`（`768×482`）通过，且不再出现 `模板.psd` CP932 告警（`eden-cn-*.png`、`eden-cn-*.log`）。
  - 《夏空的英仙座》（`auto` 汉化）：标题、进剧情、快速存读档（`K01.sc:10`）、`op.avi`（`1280×738` + 38 条 `.ass` 字幕）通过（`perseus-cn-*.png`、`perseus-cn-*.log`）。
  - 《永不落幕的前奏诗》及 BugBug 序章（`auto` 汉化）：见上方对应项，默认启动进剧情、存读档与视频（本篇 `op.avi` + `.char movie`；序章无独立 OP 视频）均通过。
- 仍待验证：
  - `arm64-v8a` 真机实测（仅完成交叉编译）。
  - Windows 桌面端运行时 `.char movie` 动态画面人工观测（仅完成编译与单测，Android 端已实机验证）。
  - 四作完整通关至结局（本阶段仅做必要功能与界面实测，不跑剧情）。
  - 真实 PAZ v0 游戏包实机验证（当前仅有合成数据单测）。
  - 其它未实测 Minori 作品的实机兼容。

## 第五阶段：标准启动协议与设置下发（`dev/tyn-settings`，versionCode 3）

- 环境：MuMu 模拟器实例 0（Android 15 / `x86_64`，1920×1080 横屏），debug APK；用 `am start` 按协议带参启动，未经 TYN 主 App 联调；游戏副本只读。测试后已还原各游戏的 `settings.tsv`。
- 自动验证：`cargo test --workspace --exclude eden-web` 106 项通过（含设置解析的完整、部分、非法、仅旧参数、写入失败用例）；Java `MinoriProfileTest` 39 项与 `MinoriLaunchRequestTest` 通过；`arm64-v8a` / `x86_64` 原生库与 debug / 未签名 release APK 构建通过。
- 实测：

| 项目 | 结果 |
| --- | --- |
| `gameLanguage` | `eden*` `ja` / `zh-CN` 切换后设置页分别为日文、汉化界面；《夏空的英仙座》`zh-CN` 走汉化 MYS；前奏诗 `zh-CN` / `ja` 正常；BugBug 序章 `auto` 走汉化 |
| 速度与音量 | `eden*`、英仙座、前奏诗的 `settings.tsv` 与设置页游标和下发值一致 |
| 缺省保留现值 | 只下发语言时其余项不变；游戏内手动改过的速度，旧参数启动后保留 |
| 布尔项 | `screenEffects`、`spriteAnimation`、`stopVoiceOnAdvance` 在设置页勾选状态一致；`quickBar` 关闭时首句画面无把手、开启时出现 |
| 非法值 | 越界、类型错的字段逐个记日志忽略；坏 JSON 记日志后照常启动 |
| 协议版本 | `PROTOCOL_VERSION=2` 弹出「更新宿主」提示（`LOCALE=ja` 为日文） |

- 期间发现并修正：子目录布局的消息速度滑块左慢右快，此前按左快右慢绘制，手动拖向「快」实际变慢。
- 仍待验证 / 已知限制：与主 App 联调；`arm64-v8a` 真机；速度与音量只核对了写入值与界面，没有计时或测量响度；游戏仍在后台时再次启动不会应用新设置；BugBug 序章设置页的三行音量标注（语音 / 效果音 / H 场景效果音）与引擎的 BGM / 语音 / 音效接法不一致（原有问题，本次未改）。
