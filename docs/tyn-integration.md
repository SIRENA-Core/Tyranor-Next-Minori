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
| versionCode / versionName | 2 / `0.2.0-dev` |
| ABI | `arm64-v8a` / `x86_64` |

不声明 MAIN、LAUNCHER 或其它桌面入口。TYN 必须显式指定组件/action；安装或启动失败后不可退回隐式 MAIN。运行 Activity 不导出，独立进程，固定横屏，保留 NativeActivity 生命周期处理。需要读取共享目录的所有文件访问权限；未授权时提示用户授权。

版本 2 新增默认 `auto` 语义及未知 profile 接受路径。TYN 若依赖此契约，应要求宿主 versionCode ≥2；仅使用旧 eden 显式契约的调用方保持可用。将来每次可分发更新递增 versionCode；正式签名和发布本阶段不在授权内。

## 启动 extras

全部为 String，前缀 `com.tyranor.next.minori.extra.`：

| 名称 | 必填 | 语义 |
| --- | --- | --- |
| GAME_DIR | 是 | 共享存储游戏数据目录 |
| PROFILE | 否 | 缺省/空串/`auto` 自动解析；具体标识按其配置运行，未知合法标识也接受尝试 |
| GAME_KEY | 否 | 推荐 auto 时省略；传入则必须匹配宿主派生结果 |
| LANGUAGE | 否 | `auto`（默认）、`ja`、`zh-CN` |
| TITLE | 否 | 可选展示信息，不参与识别或密钥计算；当前未使用 |

显式 PROFILE 格式 `[a-z0-9][a-z0-9_-]{0,63}`。格式限制只检查输入，不构成作品白名单。未定义字段忽略。

### PROFILE 自动解析与存档身份

先读取 `scr.paz` 前 36 字节。对当前 v1/v2 格式，XOR 为第 35 字节（从 0 开始计数）；前 32 字节 XOR 后取首个 NUL 前的前缀。

1. `eden_main` / `eden_PlusMosaic` → `eden`；`perseus` → `perseus`。
2. 其它非空可打印 ASCII 前缀小写化，保留 `[a-z0-9_-]`，去除开头不合标识规则的字符。此归一化是身份推导，不代表该作品已具备运行能力。
3. 无可用前缀（包括 v0 头部）：`paz-` + 原始前 32 字节 SHA-256 前 6 字节的小写 hex（解析层支持 `paz-v0` 方案回退与 v0 合成归档读写，但尚无实物 v0 游戏验证）。变动原始头会改变此兜底身份，不能据此承诺 v0 存档迁移。
4. 无法读取/读不满头部时明确报错，不把 IO 错误转换为一个空档案身份。

传入具体 PROFILE 时保留其值。已知配置用于无法从数据推断的差异；未知配置仍尝试从包内 `test.sc` / `start.sc` / `main.sc` / `a001.sc` 或唯一脚本寻找入口。入口不明确则提示需要入口配置，不猜一个脚本继续运行。配置兜底表在 `crates/engine/src/profile.rs`，与 PAZ 密钥方案表分离。画面逻辑尺寸优先由 `topMenu0.png` 或子目录 `topmenu/TopMenuA0.png` / `topmenu/TopMenuA.png` 的实际像素尺寸动态推断（如 1024×640、1280×720），配置表中的尺寸仅作兜底。

### GAME_KEY

```text
GAME_KEY = lowercase_hex(SHA-256(resolvedProfile + NUL + canonicalPath)[0..12])
```

UTF-8 编码，NUL 是一个零字节，取摘要前 12 字节形成 24 字符。**不得把字符串 auto 直接代入**。宿主使用自己的规范化路径重算，调用方传入不匹配则拒绝。

eden 的自动前缀归一为既有的 `eden`，公式、包名与目录均不变，因此同一规范化路径保持原 GAME_KEY 与已有存档。不要因升级重新导入或清空数据。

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

TYN 可以识别为通用 Minori 候选并使用 PROFILE=auto，省略 GAME_KEY，由宿主确认有效身份与实际能力。以后收录密钥不需要在 TYN 另加作品名白名单。主 App 的扫描与 versionCode 下限变更由另一个任务处理。

## 错误与实测边界

- 缺密钥/损坏索引：记录 PAZ 前缀与解析失败，显示启动失败。
- 缺入口/无法展开 include：明确报错，不使用空 VM 制造成功启动。
- 未实现/未知指令、缺贴图/菜单图、局部汉化图片解码失败及影片解码失败：默认优雅降级——记录 `WARN` 日志并跳过、回退原版资源或切至宿主控件继续运行，避免弹窗打断游玩；设置环境变量 `MINORI_STRICT=1` 可恢复严格模式（停止推进并报错）。优雅降级不等同于宣称未测作品完整兼容。
- 缺失 `.chain` 目标脚本等导致执行流无法继续的致命错误仍显式报错。
- Android 视频初始化/IO 不可恢复错误在严格模式下通过既有错误通道显示，默认模式下记日志并安全结束该段影片继续剧情。不会退回隐式 MAIN，也不把异常抛给 TYN。

实测、仅数据层验证、密钥已收录但未实测和已知不支持的项目，分别维护在 [验收状态](development-status.md) 与 [PAZ 兼容检查点](paz-compatibility.md)。ARM64 真机、完整通关和正式发布没有进行。
