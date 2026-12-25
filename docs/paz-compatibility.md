# PAZ 兼容范围

本页记录格式、数据来源和挂载规则。逐作运行证据见[验收记录](validation.md)，复查命令见[适配指南](porting-guide.md#2-用探针分离封包与脚本问题)。

## 来源

密钥和资源口令表主要来自 [GARbro Formats.dat](https://github.com/morkt/GARbro/blob/8ad1c652c6f73e18c611bf6e8a7d09d881876375/ArcFormats/Resources/Formats.dat)（数据库版本 148），其余未收录方案依据对应作品自带可执行文件分析补充，全部收录在 `crates/formats/src/paz_schemes.rs`：

- `ef - the first tale`：密钥与口令从游戏自带可执行文件的密钥表读出（索引密钥与数据密钥各 10 行，按字节取负存放）。
- 《永不落幕的前奏诗 序曲》（BugBug 附录）：方案按原版程序核对。
- 《魔女爱丽丝 STORY #01 / #02》官方中文版（`sppl1_en.exe` / `sppl2_en.exe`）：两章共用同一套密钥方案；32 字节索引/数据密钥按字节取负存放在 `.data` 段，4 个资源口令在可执行文件中以同目录 `.chm` 文件名为密钥经 RC4 加密存放，静态逆向解密得到明文口令后收录。
- 《すぴぱら - NICE TO MEET YOU !》（先行篇，`sppl_nice.exe` / `sppl_nice_cn.exe`）：存放方式同上，日文版与汉化版 exe 的密钥表、口令逐字节相同，中日两套封包共用一条方案；格式是 v1，资源没有 v2 的 RC4 跳过。

算法参考 [Musica/ArcPAZ.cs](https://github.com/morkt/GARbro/blob/master/ArcFormats/Musica/ArcPAZ.cs)。本仓库不包含游戏脚本、图片、声音、字体或存档。

## 档案版本

| 版本 | 格式 | 状态 |
| --- | --- | --- |
| v0 | 开头即索引长度；Blowfish；视频用 256 字节替换表 | 已实现，只用合成数据测过 |
| v1 | 32 字节前缀、XOR、Blowfish 索引与数据、按资源名和类型派生 RC4；视频循环使用 64 KiB 密钥流 | 有实物样本 |
| v2 | 在 v1 基础上，未压缩资源的 RC4 按密钥字符串 CRC32 派生跳过次数 | 有实物样本 |
| 明文 | v1 布局但不加密：头部不异或、索引不过 Blowfish、数据原样存放（影片包的 256 字节材料全零） | 有实物样本（第三方汉化重新打包） |

- 分卷：`.paz` 后接连续的 `.pazA`–`.pazZ`，遇到第一个缺卷停止；按总长度校验，只读请求到的范围。浏览器端不支持分卷挂载。
- 选方案：用已收录的密钥逐个试解索引，并校验结构和条目边界，不按前缀白名单拒绝。头部异或字节为 0 时先按明文方案试解（另要求条目名不含控制字符、数据不落在索引里）。解不开时报错并带上封包前缀。
- 外层整文件加密：原始头部不像 PAZ 时，用已收录的外层口令逐个试解开头 36 字节，解出的头部像 PAZ 才采用，之后对所有读取透明解密。
- 资源名：派生密钥用小写文件名的 CP932 字节（无法表示时回退 UTF-8）；`.inc` 等脚本包含文件（如 `TRINOLINE: GENESIS` 的 `recall.inc`）按脚本资源类型同等解密。

## 汉化数据与字体

按 [Vfs::open_with_override](../crates/engine/src/vfs.rs) 区分**选择脚本来源**与**读取单条资源**。日志中的 `source` 只标记前者。先打开基础 `scr.paz` 并推导入口，编号更新独立挂载。

1. **基础脚本中文（native）**。最多抽样 12 份脚本，要求 GB2312 双字节对数至少 200，其他非 ASCII 字节数乘 20 不大于对数。这是内容启发式判断，不能确定发行商。命中后忽略 `ja` 并记警告，不再选择外置汉化脚本。符合条件的一级 `*_cn` 目录按路径排序只取首个，附加包打不开时告警跳过。
2. **日文底包**。选 `ja` 时跳过 PAZ 与 MYS 汉化。否则先试中文脚本 PAZ，要求与基础脚本有同名项，包中各 `.sc` 能读取解码。至少一层有效便走 `PAZ`，同时查找其他组的中文资源。普通 `auto` 对打不开、错配或脚本解码失败的层会告警跳过。`zh-CN` 或进程环境 `MINORI_STRICT=1` 使这类错误中止加载。
3. **没有有效中文 PAZ**。允许中文时才调用 [LocalizationMount::discover](../crates/engine/src/localization.rs)。有多个根目录 MYS、缺匹配的静态元数据、无同名脚本或校验失败会报错，自动模式也不会忽略损坏的 MYS。没有 MYS 时 `auto` 使用 `original`，`zh-CN` 报缺少可验证中文脚本。
4. **逐条读取**。缺少汉化条目时仍可使用原版更新或基础资源。命中后的解码异常须按资源类型查日志，不能假定都会回退。另有 `override/` 时同名脚本优先，须为 UTF-8。影片与字幕另按[视频查找顺序](android-video.md#来源与字幕)处理。

中文脚本的正文和选项按 GBK 或 UTF-8 解析，姓名字段还需考虑 CP932。PAZ 汉化可能从原脚本恢复字幕条并应用姓名表。MYS 图像区分原始 BGRA 与 XOR 数据，检查透明度。只静态读取元数据，不执行 EXE、加载 DLL 或注入钩子。MYS 搜索仅遍历根目录和一级子目录，跳过符号链接，最多 4096 项。保留匹配的 EXE 或含对应 EXE 的 ZIP 即可，候选程序上限 16 MiB。

| 形态 | 说明 |
| --- | --- |
| `*_cn.paz` / `cn*.paz` | 两者并存时只选前者，缺条目回退原版；`bg` 可以是 FUYINPAK 背景包 |
| `{group}{N}_cn.paz`（N=1..9） | 引擎编号补丁包的汉化版，按条目覆盖，编号大的优先，排在 `*_cn.paz` 之后。可以是明文 PAZ，也可以套外层整文件加密 |
| `name.acr` | 姓名表，随汉化 PAZ 一起加载 |
| 原生 / 官方中文版与 `*_cn` 子目录 | 根目录脚本本身是中文文本（如 `ef - the first tale.`、`すぴぱら STORY #01 / #02` 官方中文版、覆盖式汉化版 `TRINOLINE: GENESIS`）时直接按中文版处理；名字以 `_cn` 结尾、内含同名 PAZ 的一级子目录（如 `r18_cn`）作附加内容覆盖层，同名条目优先。脚本里的 `[e]` / `[j]` 行前缀默认取 `[e]`，可在设置页切换 |
| `.mys`（MoleBox / STELPACK） | 根目录唯一一个；从同目录或一级子目录的 PE 容器、ZIP 里静态读出目录密钥，不执行任何 Windows 程序 |
| 游戏自带字体（`plugin/*.font`） | 运行时自动探测游戏目录 `plugin/` 下的 TrueType/OpenType 字体（如《魔女爱丽丝 STORY #01 / #02》官方中文版自带的 `sppl_font.font`，为 SIL OFL 1.1 授权的 Noto Sans SC Medium）并优先用于正文渲染；仓库本身不收录游戏字体 |

## 编号补丁包

原版引擎打开 `{group}.paz` 后，会依次尝试 `{group}1.paz`…`{group}9.paz`（ef - the latter tale 的程序里可见：编号 1–9 各占一个槽）。读索引时，1 号及以后的槽先删掉同名的旧条目再插入，所以编号大的覆盖编号小的和基础包。宿主按同样的顺序叠加，原版与汉化模式都生效；汉化层排在它们上面。

## ef - the latter tale 汉化包

以下结论来自对游戏目录里汉化程序和封包本身的分析，没有参考外部资料。

- 汉化启动程序 `ef_latter_cn.exe` 是脱壳后的原版引擎，导入表里的 `CreateFile` / `ReadFile` / `SetFilePointer` / `CreateFontA` 等改指向 `GalStars.dll`（UPX 压缩的易语言 DLL，`neko.dll`、`spec.dll` 是它的运行库）。引擎请求 `scr1.paz` 时，DLL 改为打开 `scr1_cn.paz`，读数据时解外层加密，并让引擎跳过对这些句柄的 Blowfish / RC4 解密。所以内层是明文 PAZ。
- 外层加密是易语言运行库自带的“加密文件”格式，口令是 DLL 里的常量 `galstars_ef2`：按 4 KiB 分块，第 b 块用“主 RC4 流的第 4b..4b+4 字节 `w` + 口令 MD5 小写十六进制（两两交换后整体倒序）+ `le32(w) ^ b`”共 40 字节作 RC4 密钥，丢弃 36 字节再加块内偏移后异或。实现见 `crates/formats/src/paz_wrap.rs`。用 `bgm1_cn.paz`（与原版 `bgm.paz` 里的 `latter_intro.ogg` 逐字节相同）做已知明文，整包 261,794 字节的密钥流与算法输出一致。
- 各包内容：`scr1_cn` 91 个脚本（正文 GBK，说话人名仍是 CP932）、`sys1_cn` 11 张界面图（标题、设置底图等）、`bg1_cn` 59 张带中文字的背景、`bgm1_cn` / `bgm2_cn` 是片头片尾曲、`mov1_cn` / `mov2_cn` 是带中文字幕的 `latter_intro.avi`、`ed.avi`、`OP2.avi`。都按条目覆盖原版，未覆盖的资源仍取原版包。`mov*_cn` 没有外层加密（补丁 V2 起“去除了 movie 的加密”）。
- `EF_Chinese_B.ta` 是改名的 TrueType 字体（内部名 SimHei 3.02，含点阵表），汉化程序通过 `AddFontResourceA` 和 `CreateFontA` 钩子用它显示中文。宿主用内置中文字体显示，不读这个文件。
- `汉化补丁` 目录里是补丁安装包的压缩备份，已经打进游戏目录，运行时不用；`注册表恢复.exe` 只写 Windows 注册表。

## TRINOLINE: GENESIS 汉化硬盘版

以下结论来自对测试样本目录本身的分析：

- 民间硬盘版补丁（说明文档注明由 `plusxy` 基于另一位未署名作者的 ISO 汉化补丁改制，原汉化组未确认）直接以中文版 `scr.paz`、`sys.paz` 及替换后的 `genesis_cn_patch.exe` 覆盖原版文件，目录内不含日文原版 `scr.paz` / `sys.paz` 备份（`genesis_bak.mai` 为原程序壳备份，补丁备份压缩包内仅含补丁本身）。
- 封包仍沿用原版 `Trinoline: Genesis` PAZ v2 密钥方案，含 `bg.pazA`、`st.pazA` 分卷。
- 因此宿主自动按中文版启动，且无法在无日文原版封包的目录里切回日文。

## 收录的方案

“已验证”指有对应的[宿主部分验证样本](../README.md#已验证样本)。两章可共用一套方案，同一目录也可含多个方案。扫描、启动和游戏内操作分别见[验收记录](validation.md)。

| 作品 / 版本标识 | PAZ 版本 | 状态 |
| --- | --- | --- |
| ef - the first tale | 1 | 已验证（MangaGamer 全年龄版底座简体中文版，含 `r18_cn`）；密钥与口令来自游戏自带 exe 密钥表 |
| ef - the latter tale | 1 | 已验证（官方日文版与音羽教会 V3.5 汉化版）；汉化封包为明文 PAZ 加外层整文件加密 |
| eden\* | 1 | 已验证（官方日文版与音羽教会 v1.0 汉化版） |
| Supipara - Chapter 01/02 (sppl_en) | 2 | 已验证（STORY #01 / #02 官方中文版共用）；密钥取负存放，资源口令经 `.chm` 文件名 RC4 解密 |
| Supipara - NICE TO MEET YOU! (sppl_nice) | 1 | 宿主可运行，见[验收记录](validation.md)；日文原版与 `*_cn.paz` 汉化共用 |
| Natsuzora no Perseus | 2 | 已验证（官方日文版与 `.mys` 汉化版） |
| Soreyori no Prologue | 2 | 已验证（官方日文版与 `cn*.paz` 汉化版） |
| Soreyori no Prologue [BugBug] | 2 | 已验证（BugBug 附录官方日文版与 `cn*.paz` 汉化版） |
| Trinoline: Genesis | 2 | 已验证（覆盖式民间汉化硬盘版） |
| Haru no Ashioto | 0 | 只收录，未实测 |
| Sakura no Sakukoro | 0 | 只收录，未实测 |
| eden\* PLUS+MOSAIC | 1 | 只收录（随 eden\* 本篇共存测试），未独立实测 |
| Mashiro Iro Symphony | 1 | 只收录，未实测 |
| Riddle Garden | 1 | 只收录，未实测 |
| Steal My Heart ~Rhapsody of moonlight~ | 1 | 只收录，未实测 |
| Tenshi no Nichiyoubi “ef - a fairy tale of the two.” Pleasurable Box | 1 | 只收录，未实测 |
| Trinoline [English] | 1 | 只收录，未实测 |
| Sono Hi no Kemono ni wa [Trial] | 1 | 只收录，未实测 |
| Sono Hi no Kemono ni wa | 2 | 只收录，未实测 |
| Tsumi no Hikari Rendezvous | 2 | 只收录，未实测 |
| Supipara Story #01 - Spring Has Come! | 2 | 只收录（日文原版方案），未实测 |
| 12 no Tsuki no Eve | 2 | 只收录，未实测 |
| Trinoline | 2 | 只收录，未实测 |

## 诊断工具

`minori-probe` 只读检查游戏目录：入口脚本、语法统计、SQZ 首末帧，以及 `coverage` 全脚本指令覆盖统计，不输出正文，也不导出资源。SQZ 格式参考 GARbro `ArcFormats/Musica/ArcSQZ.cs`。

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
