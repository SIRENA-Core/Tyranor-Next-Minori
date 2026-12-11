# Tyranor Next 集成说明

Minori 外置宿主与 TYN 之间只通过 Intent 和共享存储路径通信。上游约定是 TYN 仓库的《Minori 宿主启动协议》（`docs/Minori宿主启动协议.md`），本页说明宿主侧的实现。

接受启动请求、能解开封包、能玩，是三件事。实测范围见 [验收记录](validation.md)。

## 组件与版本

| 项目 | 值 |
| --- | --- |
| 包名 | `com.tyranor.next.minori` |
| 唯一 exported 入口 | `com.tyranor.next.minori.MinoriLaunchActivity` |
| Action | `com.tyranor.next.minori.action.RUN` |
| minSdk / ABI | 30 / `arm64-v8a`、`x86_64` |
| versionCode / versionName | 3 / `0.3.0-dev` |
| 启动协议 `PROTOCOL_VERSION` | 1 |
| Release | 标签 `v<版本>`，资产名固定 `Tyranor-Next-Minori.apk`（尚未发布） |

不声明 `MAIN` / `LAUNCHER`。TYN 用显式组件启动，失败后不回退到隐式 Intent。运行 Activity 不导出，独立进程，固定横屏。宿主自己申请读取游戏目录的“所有文件访问权限”。

## versionCode 2 与 3

| | 宿主 versionCode 2 | 宿主 versionCode ≥3 |
| --- | --- | --- |
| 读取的参数 | 只读旧前缀 `com.tyranor.next.minori.extra.*` | 标准前缀 `com.tyranor.next.extra.*`；一个标准键都没有时仍走旧参数 |
| `SETTINGS_JSON` | 不读 | 读取并应用 |
| 游戏语言 | 旧键 `LANGUAGE` | `SETTINGS_JSON.gameLanguage` |

主 App 目前要求 versionCode ≥2，同时发送标准参数和旧键 `GAME_DIR`、`LANGUAGE`，所以两版宿主都能启动；除语言外的设置只有版本 3 生效。主 App 最低版本升到 3 后会删掉这两个旧键。两套键不混合读取。

## 标准协议（`PROTOCOL_VERSION = 1`）

前缀 `com.tyranor.next.extra.`。除 `PROTOCOL_VERSION` 是 int，其余都是 String。

| 名称 | 宿主行为 |
| --- | --- |
| `PROTOCOL_VERSION` | 只接受 `1`；大于 `1` 提示更新宿主；缺失、不是整数或小于 `1` 拒绝启动 |
| `ENGINE` | 必须是 `minori` |
| `GAME_DIR` | 游戏目录绝对路径；缺失或空串拒绝启动 |
| `GAME_ID` | 只写日志（哈希），不参与识别、密钥和存档 |
| `GAME_NAME` | 只用于提示展示；超过 200 字符按空串处理 |
| `SETTINGS_JSON` | 见下节；缺失或非法按空对象处理 |
| `LOCALE` | BCP 47 标签，只影响宿主的提示弹窗（中 / 日，其它语言显示英文；缺省为简体中文），与游戏语言无关 |

`GAME_ID`、`GAME_NAME`、`LOCALE`、`SETTINGS_JSON` 缺失或类型不对不会阻止启动。主 App 不发送 `GAME_KEY`、`PROFILE`、入口脚本，这些都由宿主从游戏数据推导。

## `SETTINGS_JSON`

一个 JSON 对象。除 `gameLanguage` 外，**字段缺省表示保留宿主现值**。

| 字段 | 取值 | 写入的引擎字段 |
| --- | --- | --- |
| `gameLanguage` | `auto` / `ja` / `zh-CN`，缺省或无效按 `auto` | 决定加载原版还是汉化 |
| `textSpeed` | int 0..100，越大越快 | `messageSpeedTBR = 100 - x` |
| `readTextSpeed` | int 0..100 | `messageSpeedRead = 100 - x` |
| `autoSpeed` | int 0..100 | `messageSpeedAutoPlay = 100 - x` |
| `bgmVolume` | int 0..100 | `volumeBGM = x`，`muteBGM = 0` |
| `voiceVolume` | int 0..100 | `volumeVoice = x`，`muteVoice = 0` |
| `seVolume` | int 0..100 | `volumeSE = x`，`muteSE = 0` |
| `stopVoiceOnAdvance` | boolean | `stopVoiceAtNext` |
| `screenEffects` | boolean | `screenEffect` |
| `spriteAnimation` | boolean | `animation` |
| `quickBar` | boolean | `quickbar.tsv` 的 `enabled` |

示例：

```json
{"gameLanguage":"ja","autoSpeed":70,"quickBar":false}
```

规则：

- 在引擎读取设置之前，只改写 `userdata/settings.tsv` 和 `userdata/quickbar.tsv` 里下发且有效的键，其它行不动。
- 整数超出 0..100 时夹到范围内。类型不对（包括小数、字符串形式的数字）或字符串取值不认识的字段忽略并记日志。
- 未知字段忽略。缺失、空串、坏 JSON 按空对象处理。
- 读写设置文件失败只记日志，照常启动。
- 只在游戏进程启动时应用。游戏还在后台时的处理见下一节。
- 游戏内的修改不回传主 App；下次启动时，主 App 下发的字段会再次覆盖。

速度字段在引擎里是“等待时长”，所以按 `100 - x` 换算。设置页滑块方向随素材而定：eden\* 和夏空是左快右慢，游标就是存储值；子目录布局（`config/configBase.png`，前奏诗和 BugBug 序章）左慢右快，游标按 `100 - 存储值` 绘制和拖动。

## 游戏还在后台时再次启动

宿主记下上次启动用的游戏目录、`PROFILE`、旧键 `LANGUAGE` 和 `SETTINGS_JSON` 原文，再次启动时比较：

| 情况 | 处理 |
| --- | --- |
| 游戏进程还在，上述内容相同 | 把原会话带回前台，停在离开时的画面；游戏内改过的设置保留 |
| 游戏进程还在，内容有变化 | 结束 `:game` 进程，退干净后按新参数启动，回到标题画面 |
| 游戏进程已被系统回收 | 清掉残留的任务记录，按本次参数启动 |

重启会丢掉没存档的剧情进度。存档、已读记录、鉴赏解锁和设置本来就是即时写盘；通关标记等全局变量原先只在脚本换章和结束时写，现在进后台时也写一次。只改 `LOCALE` 不触发重启，提示弹窗到下次启动游戏进程时才换语言。

## 旧参数路径

全部是 String，前缀 `com.tyranor.next.minori.extra.`：

| 名称 | 必填 | 含义 |
| --- | --- | --- |
| `GAME_DIR` | 是 | 游戏目录 |
| `LANGUAGE` | 否 | `auto`（默认）、`ja`、`zh-CN` |
| `PROFILE` | 否 | 缺省或 `auto` 自动解析；也可指定标识 `[a-z0-9][a-z0-9_-]{0,63}`，未知标识同样尝试 |
| `GAME_KEY` | 否 | 传了就必须和宿主推导结果一致 |
| `TITLE` | 否 | 当前未使用 |

## 作品身份与存档

### PROFILE 解析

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

UTF-8 编码，NUL 是一个零字节，取摘要前 12 字节得到 24 个字符。`resolvedProfile` 是解析后的标识，不能直接用 `auto`。游戏目录和数据不变时，版本 2 升到 3、旧参数换成标准协议都不会改变 `GAME_KEY`，已有存档照常可用；移动游戏目录会得到新的存档目录，宿主不做迁移。

### 目录与语言校验

- 用 File.getCanonicalFile 规范化路径，要求以 `/storage/` 开头；`/sdcard/` 会解析到真实共享路径。
- 拒绝 `Android/data/` 和 `Android/obb/` 内目录；要求目录存在且 `scr.paz` 可读。
- 游戏目录严格只读。存档、系统进度、设置和缩略图都写 `filesDir/games/<GAME_KEY>/userdata/`。
- eden 的 `edenNNNN.sav`、system.dat、settings.tsv 和读档方式保持不变；内部存档序列化目前仍以现有宿主实现为基础，新作原版存档互通尚未验证。
- `auto` 按数据检测汉化：有 `scr_cn.paz`（或 `cnscr.paz`）时按汉化覆盖层加载；否则查找根目录唯一 `.mys`，从根目录/一级子目录中的 PE 元数据容器或 ZIP 内有界 PE 成员静态恢复其目录密钥，验证 STELPACK 索引、脚本块 CRC 后启用。没有汉化数据时正常运行原版。
- `ja` 完全绕过中文叠加；`zh-CN` 缺中文脚本明确报错。发现汉化数据但格式、元数据或校验失败时，`auto` 与 `zh-CN` 均明确失败，不静默回退日文。
- 中文 PAZ/MYS 按条目覆盖，未包含的共享资源仍读原档。PAZ 与 MYS 汉化脚本统一按通用混合编码规则解析：`.message` 正文与 `.select` 选项按 GBK（或 UTF-8）解码，角色名字段自动区分 CP932 与纯 GB2312/GBK；MYS 原始 BGRA 图像和 XOR 图像分别处理并保留透明度。
- PE 仅作为只读数据容器解析，不执行 exe、加载 DLL 或注入 hook。原始目录只有 MYS 而静态元数据在 ZIP 备份时，可直接只读扫描 ZIP；Android 的精简复制可保留对应元数据容器到游戏复制目录的一级子目录。不需要复制整个备份目录。

## TYN 扫描规则

主 App 按数据结构识别，不看目录名和 exe 名，也不维护作品清单：根目录有 `scr.paz`，另有至少两个核心封包（`bg`、`sys`、`bgm`、`voice`、`se`、`mov`、`st`），且头部与 `scr.paz` 一致。实现以 TYN 仓库的 `MinoriPazProbe` 为准。识别出来只表示交给宿主尝试，能否运行由宿主在启动时判断，新增作品兼容只需要更新宿主。

## 出错时

- 协议不符（`ENGINE`、版本、`GAME_DIR`）：弹窗说明原因并返回。
- 缺密钥、索引损坏、找不到入口脚本、汉化数据校验失败、`zh-CN` 但没有汉化数据：明确报错。
- 缺指令、缺图、影片解码失败：默认记 `WARN` 后跳过或回退，继续游玩；`MINORI_STRICT=1` 时停下报错。

## 手动调试启动

不经过 TYN，用 `adb` 按协议启动（把目录换成设备上的实际路径）：

```bash
adb shell am start -n com.tyranor.next.minori/.MinoriLaunchActivity \
  -a com.tyranor.next.minori.action.RUN \
  --ei com.tyranor.next.extra.PROTOCOL_VERSION 1 \
  --es com.tyranor.next.extra.ENGINE minori \
  --es com.tyranor.next.extra.GAME_DIR /storage/emulated/0/Games/sample \
  --es com.tyranor.next.extra.SETTINGS_JSON "'{\"gameLanguage\":\"ja\"}'"
```
