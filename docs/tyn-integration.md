# Tyranor Next 集成说明：Minori PAZ 外置宿主

本仓库是独立 APK 引擎，TYN 主 App 负责扫描及发起启动。两者只通过 Intent 和共享存储路径通信。本仓库不修改主 App。

**能力边界**：接受通用 Minori PAZ 启动请求，不按作品白名单拒绝未知 profile；接受请求、解开索引和实际可玩是三个不同层次。当前已在 MuMu Android 15 / `x86_64` 完成 `eden*`、《夏空的英仙座》、《永不落幕的前奏诗》及其 BugBug 序章在原版（`ja`）与汉化（`auto`/`zh-CN`）双模式下的必要功能与界面实测；其余未测试作品的状态见 [PAZ 兼容检查点](paz-compatibility.md)，虽已具备通用优雅降级兜底，仍不能承诺未测试作品全部无缺损可玩。

## 组件与版本

| 项目 | 固定值 |
| --- | --- |
| package | `com.tyranor.next.minori` |
| 唯一 exported 入口 | `com.tyranor.next.minori.MinoriLaunchActivity` |
| action | `com.tyranor.next.minori.action.RUN` |
| minSdk | 30 |
| versionCode / versionName | 3 / `0.3.0-dev` |
| 启动协议 `PROTOCOL_VERSION` | 1 |
| ABI | `arm64-v8a` / `x86_64` |

不声明 MAIN、LAUNCHER 或其它桌面入口。TYN 必须显式指定组件/action；安装或启动失败后不可退回隐式 MAIN。运行 Activity 不导出，独立进程，固定横屏，保留 NativeActivity 生命周期处理。需要读取共享目录的所有文件访问权限；未授权时提示用户授权。

版本 2 新增默认 `auto` 语义及未知 profile 接受路径；版本 3 新增主 App 的标准启动协议（`com.tyranor.next.extra.*` 与 `SETTINGS_JSON` 设置下发），同时保留版本 2 的旧参数路径。TYN 若依赖标准协议或设置下发，应要求宿主 versionCode ≥3；仅使用旧参数路径（含旧 eden 显式契约）的调用方在版本 3 上行为不变。将来每次可分发更新递增 versionCode；正式签名和发布本阶段不在授权内。

标准协议与设置下发的实测范围见[验收记录](validation.md)第五阶段（用 `am start` 模拟主 App 下发，未经主 App 本身联调）。

## 启动 extras

宿主同时支持两套参数，按**是否出现标准键**选择路径：一个标准键都没出现时走旧参数路径；出现任一标准键即按标准协议解析。两套键不混合读取。

### 标准协议（versionCode ≥3，`PROTOCOL_VERSION = 1`）

前缀 `com.tyranor.next.extra.`，除 `PROTOCOL_VERSION` 为 int 外全部为 String：

| 名称 | 类型 | 必带 | 宿主行为 |
| --- | --- | --- | --- |
| PROTOCOL_VERSION | int | 是 | 只接受 `1`；大于 `1` 拒绝启动并提示用户更新 Minori 宿主；缺失、不是整数或小于 `1` 按版本无效拒绝 |
| ENGINE | String | 是 | 必须为 `minori`，其它值拒绝启动 |
| GAME_ID | String | 是 | 只写入日志，不参与识别、展示与密钥计算，也不用于区分存档；缺失时留空，不是字符串时记日志后留空，不拒绝启动 |
| GAME_NAME | String | 是 | 只用于日志与提示展示，不参与识别或密钥计算；可为空串，缺失或不是字符串时留空，超过 200 字符记日志后留空 |
| GAME_DIR | String | 是 | 游戏目录绝对路径；缺失或空串拒绝启动，宿主自行规范化并校验 |
| SETTINGS_JSON | String | 是 | 见[设置下发](#settings_json)；缺失、空串或非法 JSON 按空对象处理 |
| LOCALE | String | 是 | 主 App 界面语言的 BCP 47 标签（如 `zh-CN`、`ja`、`zh-Hans-CN`），**只**用于宿主自身提示界面（启动失败、权限申请、引擎错误弹窗的标题与按钮）的文案，与游戏语言无关；游戏内界面与返回键菜单的文字仍随加载的数据（汉化/原版）切换。缺失或非法标签记日志并用默认文案，不报错 |

标准协议一旦生效，宿主**不读** `com.tyranor.next.minori.extra.*` 旧键（包括 `GAME_KEY`、`PROFILE`、`LANGUAGE`）：作品身份与 `GAME_KEY` 由宿主从游戏目录数据推导，语言取自 `SETTINGS_JSON.gameLanguage`（缺省为 `auto`，再按数据检测汉化）。因此 `GAME_DIR` 与游戏数据不变时存档目录不变；把游戏移到另一路径会产生新的 `GAME_KEY` 与新存档目录，宿主不做跨目录迁移。

### 旧参数路径（兼容 versionCode 2）

不带任何标准键时启用旧参数路径，全部为 String，前缀 `com.tyranor.next.minori.extra.`：

| 名称 | 必填 | 语义 |
| --- | --- | --- |
| GAME_DIR | 是 | 共享存储游戏数据目录 |
| PROFILE | 否 | 缺省/空串/`auto` 自动解析；具体标识按其配置运行，未知合法标识也接受尝试 |
| GAME_KEY | 否 | 推荐 auto 时省略；传入则必须匹配宿主派生结果 |
| LANGUAGE | 否 | `auto`（默认）、`ja`、`zh-CN` |
| TITLE | 否 | 可选展示信息，不参与识别或密钥计算；当前未使用 |

旧参数路径不读标准键与 `SETTINGS_JSON`，行为与 versionCode 2 一致。显式 PROFILE 格式 `[a-z0-9][a-z0-9_-]{0,63}`。格式限制只检查输入，不构成作品白名单。未定义字段忽略。

### `SETTINGS_JSON`

一个 JSON 对象。除 `gameLanguage` 外，**字段缺省表示保留宿主现值**：游戏内设置界面改过的值不会被覆盖，只有用户在主 App 里明确设置过的项才出现。

| 字段 | 类型 | 取值 | 宿主应用方式（引擎字段） |
| --- | --- | --- | --- |
| gameLanguage | string | `auto` / `ja` / `zh-CN` | 与旧 `LANGUAGE` 同义；缺省、类型不对或取值不认识时按 `auto` |
| textSpeed | int | 0..100，越大越快 | `messageSpeedTBR = 100 - textSpeed` |
| readTextSpeed | int | 0..100，越大越快 | `messageSpeedRead = 100 - readTextSpeed` |
| autoSpeed | int | 0..100，越大越快 | `messageSpeedAutoPlay = 100 - autoSpeed` |
| bgmVolume | int | 0..100 | `volumeBGM = 值`，并写 `muteBGM = 0` 解除该项静音 |
| voiceVolume | int | 0..100 | `volumeVoice = 值`，并写 `muteVoice = 0` 解除该项静音 |
| seVolume | int | 0..100 | `volumeSE = 值`，并写 `muteSE = 0` 解除该项静音 |
| stopVoiceOnAdvance | boolean | | `stopVoiceAtNext`（1/0） |
| screenEffects | boolean | | `screenEffect`（1/0） |
| spriteAnimation | boolean | | `animation`（1/0） |
| quickBar | boolean | | `userdata/quickbar.tsv` 的 `enabled`（1/0） |

三个消息速度字段在引擎侧是「等待时长」语义，因此按 `100 - x` 换算，与主 App 的「越大越快」方向对齐。指定音量时同时清除对应的静音位，避免调了音量却仍静音。

游戏内设置页的滑块方向随界面素材而定：`eden*` 与《夏空的英仙座》左快右慢，游标位置就是存储值；子目录布局（`config/configBase.png`，如前奏诗本篇与 BugBug 序章）左慢右快，三条消息速度滑块的游标按 `100 - 存储值` 绘制与拖动（`config::slider_mirror`）。

应用规则：

- 只写**出现且有效**的字段；缺省或无效字段对应的现有值（含用户在游戏内改过的值）保持不变，没有历史值时用引擎默认。
- 已知字段类型不对（布尔字段给非布尔、整数字段给字符串或小数、字符串字段给非字符串）、数值超出 0..100：忽略该字段并记日志，**不夹取到范围内**。这一点与主 App 协议文档第 4 节的「夹到范围内」不同，本宿主按明确要求改为忽略。`gameLanguage` 无效时按 `auto`。
- 未知字段忽略，不报错。
- `SETTINGS_JSON` 缺失、空串或不是合法 JSON 对象：按空对象处理（语言 `auto`），记日志后继续启动，不因设置项拒绝启动。
- `settings.tsv` / `quickbar.tsv` 读写失败只记日志，沿用现值继续启动。
- 设置只在游戏进程启动时应用。游戏仍在后台时再次启动会回到原会话，本次下发的设置要到进程退出后的下一次启动才生效。
- 写入时机与实际动作：宿主在创建存档目录之后、引擎读取设置之前，只改写 `userdata/settings.tsv` 与 `userdata/quickbar.tsv` 里对应键的值（同名键去重后重写）；文件里的其它行与未知键不动，文件不存在时只写入本次下发的键，其余空位由引擎默认值填充。运行中游戏内的修改不反向回传主 App，下次启动时按再次下发的字段覆盖。

### PROFILE 自动解析与存档身份

标准协议下作品身份始终由宿主从数据推导；旧参数路径下按 `PROFILE` 与数据共同决定。先读取 `scr.paz` 前 36 字节。对当前 v1/v2 格式，XOR 为第 35 字节（从 0 开始计数）；前 32 字节 XOR 后取首个 NUL 前的前缀。

1. `eden_main` / `eden_PlusMosaic` → `eden`；`perseus` → `perseus`。
2. 其它非空可打印 ASCII 前缀小写化，保留 `[a-z0-9_-]`，去除开头不合标识规则的字符。此归一化是身份推导，不代表该作品已具备运行能力。
3. 无可用前缀（包括 v0 头部）：`paz-` + 原始前 32 字节 SHA-256 前 6 字节的小写 hex（解析层支持 `paz-v0` 方案回退与 v0 合成归档读写，但尚无实物 v0 游戏验证）。变动原始头会改变此兜底身份，不能据此承诺 v0 存档迁移。
4. 无法读取/读不满头部时明确报错，不把 IO 错误转换为一个空档案身份。

传入具体 PROFILE 时保留其值（仅旧参数路径；标准协议不接受 PROFILE）。已知配置用于无法从数据推断的差异；未知配置仍尝试从包内 `test.sc` / `start.sc` / `main.sc` / `a001.sc` 或唯一脚本寻找入口。入口不明确则提示需要入口配置，不猜一个脚本继续运行。配置兜底表在 `crates/engine/src/profile.rs`，与 PAZ 密钥方案表分离。画面逻辑尺寸优先由 `topMenu0.png` 或子目录 `topmenu/TopMenuA0.png` / `topmenu/TopMenuA.png` 的实际像素尺寸动态推断（如 1024×640、1280×720），配置表中的尺寸仅作兜底。

### GAME_KEY

```text
GAME_KEY = lowercase_hex(SHA-256(resolvedProfile + NUL + canonicalPath)[0..12])
```

UTF-8 编码，NUL 是一个零字节，取摘要前 12 字节形成 24 字符。**不得把字符串 auto 直接代入**。宿主使用自己的规范化路径重算；旧参数路径下调用方传入不匹配则拒绝启动。标准协议不接受调用方传入 `GAME_KEY`，一律由宿主计算。

eden 的自动前缀归一为既有的 `eden`，公式、包名与目录均不变，因此同一规范化路径保持原 GAME_KEY 与已有存档。不要因升级重新导入或清空数据；版本 3 从旧参数路径切换到标准协议时，`GAME_KEY` 只由解析出的 profile 与规范化路径决定（不含语言），同一游戏目录在同一身份下派生值不变。

### 目录与语言校验

- 用 File.getCanonicalFile 规范化路径，要求以 `/storage/` 开头；`/sdcard/` 会解析到真实共享路径。
- 拒绝 `Android/data/` 和 `Android/obb/` 内目录；要求目录存在且 `scr.paz` 可读。
- 游戏目录严格只读。存档、系统进度、设置和缩略图都写 `filesDir/games/<GAME_KEY>/userdata/`。
- eden 的 `edenNNNN.sav`、system.dat、settings.tsv 和读档方式保持不变；内部存档序列化目前仍以现有宿主实现为基础，新作原版存档互通尚未验证。
- `auto` 按数据检测汉化：优先验证 `scr_cn.paz` 及已存在的中文 PAZ；否则查找根目录唯一 `.mys`，从根目录/一级子目录中的 PE 元数据容器或 ZIP 内有界 PE 成员静态恢复其目录密钥，验证 STELPACK 索引、脚本块 CRC 后启用。没有汉化数据时正常运行原版。
- `ja` 完全绕过中文叠加；`zh-CN` 缺中文脚本明确报错。发现汉化数据但格式、元数据或校验失败时，`auto` 与 `zh-CN` 均明确失败，不静默回退日文。
- 中文 PAZ/MYS 按条目覆盖，未包含的共享资源仍读原档。PAZ 与 MYS 汉化脚本统一按通用混合编码规则解析：`.message` 正文与 `.select` 选项按 GBK（或 UTF-8）解码，角色名字段自动区分 CP932 与纯 GB2312/GBK；MYS 原始 BGRA 图像和 XOR 图像分别处理并保留透明度。
- PE 仅作为只读数据容器解析，不执行 exe、加载 DLL 或注入 hook。原始目录只有 MYS 而静态元数据在 ZIP 备份时，可直接只读扫描 ZIP；Android 的精简复制可保留对应元数据容器到游戏复制目录的一级子目录。不需要复制整个备份目录。
- `eden*`、《夏空的英仙座》、《永不落幕的前奏诗》及其 BugBug 序章的原版/汉化必要功能与界面已在 MuMu `x86_64` 完成实测（含夏空外挂 `.ass` 影片字幕、通用场景回想、前奏诗图层内嵌 `.char movie` 动态循环播放与子目录原生界面），详见 [验收状态](development-status.md) 与 [验收记录](validation.md)；完整通关、PAZ v0 实物验证与 ARM64 真机仍待验证。

## TYN 扫描与识别建议

按数据结构识别 Minori 候选，不看目录名或 exe 名：

1. 联合检查 `scr/bg/bgm/mov/se/sys/voice.paz`，`st.paz` 存在时记录；早期或特殊版本的缺档情况需解析器进一步判断，不能仅凭单个 PAZ 判定可运行。
2. v1/v2 按上述头部规则读取前缀和 little-endian index_size，检查长度非零、8 字节对齐且在档案虚拟总长度内。v0 没有 32 字节前缀，不能套用同一规则；其完整识别和运行支持仍待实现。
3. 同名主包后连续存在的 `.pazA` 至 `.pazZ` 按顺序续接；首个缺卷处停止，偏移按总虚拟长度校验，不能只用首卷长度。
4. 宿主使用已收录密钥族探测并验证完整索引和条目边界；头部前缀不是运行白名单。仅解开索引不等于该游戏可玩。
5. eden 特征是 `eden_main`（常见 XOR 0xAA）、入口 `a001.sc`；夏空样本是 `perseus`（XOR 0x87），包内 `test.sc` 链到 `K01.sc`。特征从文件读取，不使用路径字符串。
6. 保存证据字段：档案列表、分卷情况、前缀/XOR、解析出的有效 profile、密钥方案、入口和能力缺口。遇其它引擎特征冲突时报告歧义，不强行识别。

TYN 可以识别为通用 Minori 候选：versionCode ≥3 时走标准协议，只传 `GAME_DIR`，身份与 `GAME_KEY` 由宿主推导；只能使用旧参数路径时用 `PROFILE=auto` 并省略 `GAME_KEY`。两种情况都由宿主确认有效身份与实际能力。以后收录密钥不需要在 TYN 另加作品名白名单。主 App 的扫描与 versionCode 下限变更由另一个任务处理。

## 错误与实测边界

- 协议不符：`ENGINE` 不是 `minori`、缺 `GAME_DIR`、`PROTOCOL_VERSION` 不是 `1` 都拒绝启动并在宿主弹窗中说明原因；`PROTOCOL_VERSION` 大于 `1` 时提示用户更新 Minori 宿主，不猜测执行。其余标准 extra 缺失或类型不对只记日志，不回退到隐式 MAIN，也不把异常抛给主 App。
- 设置项问题不阻止启动：坏 JSON、未知字段、类型或范围不对的已知字段一律忽略并记日志（详见 [`SETTINGS_JSON`](#settings_json)）。
- 缺密钥/损坏索引：记录 PAZ 前缀与解析失败，显示启动失败。
- 缺入口/无法展开 include：明确报错，不使用空 VM 制造成功启动。
- 未实现/未知指令、缺贴图/菜单图、局部汉化图片解码失败及影片解码失败：默认优雅降级——记录 `WARN` 日志并跳过、回退原版资源或切至宿主控件继续运行，避免弹窗打断游玩；设置环境变量 `MINORI_STRICT=1` 可恢复严格模式（停止推进并报错）。优雅降级不等同于宣称未测作品完整兼容。
- 缺失 `.chain` 目标脚本等导致执行流无法继续的致命错误仍显式报错。
- Android 视频初始化/IO 不可恢复错误在严格模式下通过既有错误通道显示，默认模式下记日志并安全结束该段影片继续剧情。不会退回隐式 MAIN，也不把异常抛给 TYN。

实测、仅数据层验证、密钥已收录但未实测和已知不支持的项目，分别维护在 [验收状态](development-status.md) 与 [PAZ 兼容检查点](paz-compatibility.md)。ARM64 真机、完整通关和正式发布没有进行。
