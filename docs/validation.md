# 验收记录（0.1.0-dev）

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

## 通用 PAZ 第二阶段检查点

- 本地 workspace 单测 35 项通过，纯 Java PROFILE 合成检查 39 项通过；Windows、WASM、双 ABI 原生库和 debug / 未签名 release APK 构建通过。
- MuMu Android 15 / x86_64：versionCode 2 省略 PROFILE 拉起 eden，解析为 eden / A001.sc；原 GAME_KEY 和原存档目录保持不变，可读取既有测试槽位。此项只验证新契约回归，不重复声称其余旧流程已重新验收。
- 同一实例以 PROFILE 缺省、LANGUAGE=auto 拉起夏空：识别 perseus / test.sc，进入宿主通用标题、新游戏与日文开场文字。遇 K01.sc 第 23 行 playSE3 时显示未实现指令对话框、停止推进，点击返回按钮正常退出。此为缺口定位与错误处理通过，**不是夏空可玩验收通过**。
- 夏空原版全 CG system.dat 静态解码成功，沿用 minori Blowfish + zlib TSV，包含 REN_CLEAR / SUI_CLEAR / AYAME_CLEAR / TOHKA_CLEAR / OP_CLEAR 等键；没有据此宣称存档槽位格式互通或鉴赏已可用。
- 尚未完成：多图层和角色动画、第三路音效、选项、鉴赏、尺寸/坐标适配、中文版及两作剩余必要 UI 测试。当前故事视口仍需摆脱固定 1024×640，已观察到夏空背景位置偏移/裁切。

新契约见 tyn-integration.md；已收录密钥与未实测范围见 paz-compatibility.md。日志、截图和原进度备份保存在工作区外的本地证据目录，未提交游戏数据。
