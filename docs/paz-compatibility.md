# PAZ 通用适配开发检查点

本页记录档案层能力，不表示对应游戏已可玩。通用启动契约见 tyn-integration.md；UI、图层、动画播放和部分脚本语义仍在后续阶段。

## 来源

密钥和资源口令表来自 [GARbro Formats.dat](https://github.com/morkt/GARbro/blob/8ad1c652c6f73e18c611bf6e8a7d09d881876375/ArcFormats/Resources/Formats.dat)，数据库版本 148；按作品逐项收录于 `crates/formats/src/paz_schemes.rs`，共用此来源。
算法参考 [Musica/ArcPAZ.cs](https://github.com/morkt/GARbro/blob/master/ArcFormats/Musica/ArcPAZ.cs)。不包含游戏脚本、图片、声音或存档。

## 档案版本

| 版本 | GARbro 的格式语义 | 当前阶段 |
| --- | --- | --- |
| v0 | 开头即索引长度；Blowfish；视频使用 256 字节替换表 | 尚未实现，不能把 v1/v2 解析器用于早期版本 |
| v1 | 32 字节前缀、XOR、Blowfish 索引/数据、按资源名和类型派生 RC4；视频循环 64 KiB 密钥流 | eden 原有实现保留，扩展到表内方案 |
| v2 | 延续 v1；普通未压缩资源 RC4 按密钥字符串 CRC32 派生跳过次数；视频沿用 v1 流规则 | 已实现档案层，夏空脚本 89/89 校验通过 |

分卷：原档后连续 A–Z 后缀拼接为虚拟只读文件；遇首个缺卷停止。严格按总长度校验，跨卷只读请求范围，不复制合并文件。视频范围读取共用此能力。浏览器 File System Access 的分卷挂载尚未实现。

自动密钥探测以可解密的结构化索引及完整条目边界校验为依据，不以作品前缀白名单拒绝未知作品。未知密钥或损坏索引返回带前缀的明确错误。后续仍需区分“可解档案”和“可运行脚本/UI”。压缩条目不再重复执行资源 RC4。

## 覆盖范围

- 实测可玩：eden*，既有 MuMu 验收范围见 development-status.md；本阶段未重做设备测试。
- 已验证数据层：夏空的英仙座（Natsuzora no Perseus），PAZ v2，前缀 `perseus`，XOR 0x87，89 个脚本可解密；最后一卷 bg.pazJ 的 PNG 抽样解码为 1280×720（没有执行完整背景校验）；已在 MuMu 进入通用标题与日文开场，但 playSE3 暂未实现，不能继续至完整可玩。入口 `k01.sc`（test.sc 链接到该脚本），视频脚本指定 1280×720，路线片尾为不同视频。
- 已收录但未实测：下表全部方案除上述两款的数据层外，没有本机实物验证。收录密钥不代表已支持其指令、界面或存档。

| 作品/版本标识 | PAZ 版本 | 运行状态 |
| --- | --- | --- |
| Haru no Ashioto | 0 | 已知不支持：v0 档案待实现 |
| Sakura no Sakukoro | 0 | 已知不支持：v0 档案待实现 |
| Tsumi no Hikari Rendezvous | 2 | 档案密钥已收录，未实测 |
| ef - the latter tale | 1 | 档案密钥已收录，未实测 |
| eden* | 1 | 档案密钥已收录，未实测 |
| Mashiro Iro Symphony | 1 | 档案密钥已收录，未实测 |
| Riddle Garden | 1 | 档案密钥已收录，未实测 |
| Steal My Heart ~Rhapsody of moonlight~ | 1 | 档案密钥已收录，未实测 |
| Tenshi no Nichiyoubi “ef - a fairy tale of the two.” Pleasurable Box | 1 | 档案密钥已收录，未实测 |
| Supipara Story #01 - Spring Has Come! | 2 | 档案密钥已收录，未实测 |
| Natsuzora no Perseus | 2 | 档案密钥已收录，未实测 |
| 12 no Tsuki no Eve | 2 | 档案密钥已收录，未实测 |
| Soreyori no Prologue | 2 | 档案密钥已收录，未实测 |
| Trinoline | 2 | 档案密钥已收录，未实测 |
| Trinoline [English] | 1 | 档案密钥已收录，未实测 |
| Trinoline: Genesis | 2 | 档案密钥已收录，未实测 |
| Sono Hi no Kemono ni wa [Trial] | 1 | 档案密钥已收录，未实测 |
| Sono Hi no Kemono ni wa | 2 | 档案密钥已收录，未实测 |
| eden* PLUS+MOSAIC | 1 | 档案密钥已收录，未实测 |

## 第二阶段数据层验证

- SQZ1 格式参考 GARbro `ArcFormats/Musica/ArcSQZ.cs`：索引解析、按帧 zlib 解码、BGRA→RGBA；单帧 64 MiB 上限，不预展开全动画。
- 夏空实际抽样 `st_ayame_ani01_morning_fg.sqz`：1280×760、24 帧；第 0 与 23 帧均解出 3,891,200 RGBA 字节。仅解码验证，尚未接通动画播放和角色图层。
- `minori-probe` 为本地只读诊断工具，输出入口、语法统计及可选 SQZ 首末帧检查，不输出正文或导出资源。

## 尚待完成

- 通用启动契约已接线：默认 auto、有效 profile 派生 GAME_KEY、保持 eden 键不变；合成测试已验证，MuMu 已验证两作自动识别与 eden 旧存档键保留。
- 从数据推断入口、逻辑尺寸、标题/菜单/鉴赏资源；目前 engine 仍含 eden 布局与 CG 表，不能把新作直接套用。
- 夏空初始语法调查：2527 处 `.stage`、290 处 `.char`、54 处 `.playSE3`、28 处 `#include`、5 处 `.scrollXF`、4 处 `.effect2`、2 处 `.select`、1 处 `.wait` 落为 Raw。已补尾部空白处理和 include 展开：89 个脚本带 include 解析通过（重编号用于本宿主自己的存档，不承诺原版行号互通）。当前剩余：2470 处多图层 `.stage`、290 `.char`、54 `.playSE3`、5 `.scrollXF`、4 `.effect2`、2 `.select`。须补通用语义，不能略过这些指令后声称可玩。
- 夏空汉化 `.mys` 尚未识别格式，当前不支持直接读取；LANGUAGE=zh-CN 不能声称可玩。只静态检查补丁，不运行 Windows exe。
- 夏空的原始 system.dat 与存档格式对照，及两款实物的补充 UI/视频/分支/生命周期验收。

## GARbro MIT 声明

Copyright (C) 2016 by morkt

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to
deal in the Software without restriction, including without limitation the
rights to use, copy, modify, merge, publish, distribute, sublicense, and/or
sell copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS
IN THE SOFTWARE.

