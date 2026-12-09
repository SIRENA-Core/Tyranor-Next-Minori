# Tyranor Next 集成说明（Minori 外置 APK 宿主）

状态：**宿主及契约已实现，已在 MuMu Android 15 / x86_64 完成核心流程验证；完整通关及 ARM64 真机尚未验证。** 各项范围见 [验收记录](validation.md)。

角色划分：

- Tyranor Next（主 App）＝启动方，负责扫描游戏、解析目录、检查宿主是否安装及版本、下发启动请求。
- 本仓库（ReMinori + Android 宿主层）＝被拉起的独立 APK，负责读取游戏数据、渲染与存档。

主 App 不内置 Minori 引擎；两者只通过 Intent 协议与共享存储上的路径通信。

## 1. 清单与组件约定

| 项 | 值 | 说明 |
| --- | --- | --- |
| 包名 | `com.tyranor.next.minori` | 固定，主 App 侧以包名做安装/版本检查 |
| 入口组件 | `com.tyranor.next.minori.MinoriLaunchActivity` | 唯一 `exported="true"` 组件 |
| action | `com.tyranor.next.minori.action.RUN` | 入口组件唯一的 action |
| minSdk | 30 | 需要按路径读取共享存储上的游戏目录 |
| versionCode / versionName | 1 / `0.1.0-dev` | 每次可分发更新须递增 versionCode |
| ABI | `arm64-v8a` / `x86_64` | 同时支持常见手机与模拟器 |

参照主 App 对既有外置宿主的强制约束（同一套规则适用于本宿主）：

- 清单里只能有一个 exported 组件，即入口 Activity；不得出现 `android.intent.action.MAIN`
  或 `LAUNCHER` / `LEANBACK_LAUNCHER` / `INFO` / `HOME` 类 category，即**不能有桌面图标**，
  宿主只由主 App 拉起。
- 入口 Activity 成功时直接跳转；失败或缺权限时显示明确提示，校验请求后再启动真正的游戏 Activity；游戏 Activity 不导出，
  单独进程（游戏进程崩溃不牵连入口），固定横屏，`configChanges` 覆盖运行期可能发生的
  所有变化（recreate 会终止游戏进程）。
- 权限最小化：读取游戏目录需要「所有文件访问」（`MANAGE_EXTERNAL_STORAGE`）；
  未授权时提示用户去系统设置授权，不要静默失败。
- 签名必须长期使用同一把发布 key（换 key 后无法覆盖安装）；开发期只用 debug 签名。

## 2. 启动请求（Intent）

action：`com.tyranor.next.minori.action.RUN`，`setPackage("com.tyranor.next.minori")`，
extras 全部为 `String`：

| extra | 必填 | 取值 |
| --- | --- | --- |
| `com.tyranor.next.minori.extra.GAME_DIR` | 是 | 游戏数据目录的绝对路径（共享存储） |
| `com.tyranor.next.minori.extra.GAME_KEY` | 否 | 建议传入；省略则宿主计算，传入必须匹配，24 位小写 hex |
| `com.tyranor.next.minori.extra.TITLE` | 否 | 展示标题，超长截断（建议 ≤200 字符） |
| `com.tyranor.next.minori.extra.PROFILE` | 否 | 默认 `eden`，当前只有此 profile |
| `com.tyranor.next.minori.extra.LANGUAGE` | 否 | `auto`（默认）/ `ja` / `zh-CN` |

未知 extra 忽略；LANGUAGE=auto 时有效 scr_cn.paz 存在则启用汉化叠加，否则日文；ja 强制原版；zh-CN 要求中文脚本存在，否则明确报错。TITLE 当前未使用。

### GAME_DIR 校验（宿主侧，必做）

入口组件是导出的，所有字段按不可信输入处理。校验顺序建议：

1. 必须非空；使用平台 File.getCanonicalFile 解析，非法路径拒绝。
2. 规范化结果须以 `/storage/` 开头；`/sdcard/` 会解析到实际共享存储路径。
3. 规范化后拒绝 `Android/data/`、`Android/obb/` 下的目录。
4. 目录存在，且其中的 scr.paz 可读。
5. 任一项不通过 → 拒绝启动并提示，不要尝试「尽力打开」。

### GAME_KEY 派生（两端必须逐字节一致）

```
GAME_KEY = lowercase_hex( SHA-256( profile + "\0" + canonicalPath )[0..12] )
```

- `profile` 为 `PROFILE` 的值（`eden`），`"\0"` 为一个 NUL 字节，`canonicalPath` 为**规范化后**
  的游戏目录绝对路径（同上：去尾斜杠、无 `.`/`..`、已解析真实路径）。
- 取摘要前 12 字节，格式化成 24 位小写十六进制。
- 宿主必须用自己解析出的路径**重算**；调用方传了 `GAME_KEY` 时必须比对，不符即拒绝——这样调用方无法
  把一个游戏的数据根指向另一个目录。

## 3. 数据根与存档

```
filesDir/games/<GAME_KEY>/userdata/
```

- 槽位文件 `edenNNNN.sav` / 同名 `.png` 缩略图、`system.dat`、`settings.tsv` 与阅读/CG记录直接落在这里；目录按需创建。
- `filesDir` 指应用内部存储（`Context.getFilesDir()`），不要用外部存储：Android 的共享存储
  与 app-specific 外部存储是 FUSE 挂载，不支持符号链接。
- **不写游戏目录**：游戏目录当作只读资源树，只读取 `.paz`；不生成缓存、不改名、不删除文件。
  需要解包或覆盖资源时写到内部的 `userdata` 或缓存目录。
- 同一 `GAME_DIR` + 不同 `PROFILE` 会得到不同 `GAME_KEY`，存档天然隔离。
- 存档格式与上游 ReMinori 的 `.sav` 兼容目标保持不变；迁移/改写存档前先备份。

## 4. 版本与失败语义

- 宿主未安装 → 主 App 提示安装（`installUrl`）。
- 已安装但 versionCode 低于主 App 要求 → 提示更新，不启动。
- 宿主侧解析失败（目录不可读、GAME_KEY 不符、PROFILE 未知、缺入口脚本）→ 拒绝启动并给出
  可读原因；不得 crash、不得把异常抛回主 App 进程。
- 启动成功后主 App 即认为「已发起」，不会轮询宿主状态；宿主需自己管理退出与存档落盘。

## 5. 扫描建议（主 App 侧）

eden* 的数据目录有多个 `.paz`，且 Minori 引擎的其它作品也用 `.paz`。为避免误判：

**联合命中（全部满足才算候选）**

- 数据根下同时存在 `scr.paz`、`bg.paz`、`sys.paz`、`bgm.paz`、`voice.paz`、`se.paz`、`mov.paz`；
  `st.paz` 存在时一并计入（eden* 有，部分版本/其它作品可能没有）。
- 主档案头部校验：取 `scr.paz` 前 36 字节，按存档所用的 XOR key 解出 32 字节前缀与 4 字节
  `index_size`；前缀应为 eden* 的标识（`eden_main`），且 `index_size` 非 0 且不越界。
- 档案内可读到入口脚本 `a001.sc`（`scr.paz` 的索引里必须命中），确认是可运行的 eden* 数据。
- 目录内不得同时命中其它已识别引擎的特征（有歧义时宁可不识别，交给用户手动指定）。

**禁止的判定方式**

- 只凭单个 `.paz`（尤其是只有 `scr.paz` 或 `bg.paz`）就判定为 eden*。
- 只凭目录名、exe 名或文件数量猜测。
- 只凭「能解出档案索引」判定——XOR/加密层面能打开不等于本引擎能跑。

扫描结果里建议带上证据字段（命中的档案列表、头部前缀、入口脚本名），便于用户与开发者
判断误识别。识别规则改动后要回归：已识别的目录不得由「识别」变成「不识别」。

## 6. 当前进度与待办

- 宿主 APK 的清单、入口 Activity、Intent 校验与数据根创建：已实现，已在 MuMu 模拟器（Android 15.0 / `x86_64`）验证权限提示、非法 `GAME_DIR` / 错误 `GAME_KEY` 拒绝与目录只读。
- Rust 侧 Android 目标（`crates/game` 的 `cfg(target_os = "android")` 分支）与 JNI 桥：已实现并在上述模拟器完成中/日文启动、存读档、设置保留、`op.avi` 播放、返回键退出与息屏/前后台切换验证。
- Gradle 打包、双 ABI（`arm64-v8a` / `x86_64`）原生库与 debug / 未签名 release APK 构建：已通过。
- `arm64-v8a` 真机实测、`ed.avi` 与视频跳过、完整通关验证：待验证。
- 主 App 侧的模块常量、`<queries>` 包名与版本下限：需在主 App 仓库另行提交，不在本仓库。

以上未验证项不得在文档、提交说明或对外描述中写成已完成。
