# PAZ 兼容范围

本页说明能解开哪些封包。**能解开不等于能玩**；实际玩过哪些见 [验收记录](validation.md)。

## 来源

密钥和资源口令表来自 [GARbro Formats.dat](https://github.com/morkt/GARbro/blob/8ad1c652c6f73e18c611bf6e8a7d09d881876375/ArcFormats/Resources/Formats.dat)（数据库版本 148），《永不落幕的前奏诗 序曲》的方案另按原版程序核对。全部收录在 `crates/formats/src/paz_schemes.rs`。`ef - the first tale` 不在该库中，其密钥和口令是从游戏自带可执行文件的密钥表读出的（索引密钥与数据密钥各 10 行，按字节取负存放）。算法参考 [Musica/ArcPAZ.cs](https://github.com/morkt/GARbro/blob/master/ArcFormats/Musica/ArcPAZ.cs)。本仓库不包含游戏脚本、图片、声音或存档。

## 档案版本

| 版本 | 格式 | 状态 |
| --- | --- | --- |
| v0 | 开头即索引长度；Blowfish；视频用 256 字节替换表 | 已实现，只用合成数据测过 |
| v1 | 32 字节前缀、XOR、Blowfish 索引与数据、按资源名和类型派生 RC4；视频循环使用 64 KiB 密钥流 | 有实物样本 |
| v2 | 在 v1 基础上，未压缩资源的 RC4 按密钥字符串 CRC32 派生跳过次数 | 有实物样本 |

- 分卷：`.paz` 后接连续的 `.pazA`–`.pazZ`，遇到第一个缺卷停止；按总长度校验，只读请求到的范围。浏览器端不支持分卷挂载。
- 选方案：用已收录的密钥逐个试解索引，并校验结构和条目边界，不按前缀白名单拒绝。解不开时报错并带上封包前缀。
- 资源名：派生密钥用小写文件名的 CP932 字节（无法表示时回退 UTF-8）。

## 汉化数据

| 形态 | 说明 |
| --- | --- |
| `*_cn.paz` / `cn*.paz` | 按条目覆盖原档，缺的回退原版；`bg` 可以是 FUYINPAK 背景包 |
| `name.acr` | 姓名表，随汉化 PAZ 一起加载 |
| 原生中文版 + `*_cn` 子目录 | 根目录脚本本身是 GBK 文本（抽样 GB2312 双字节占绝大多数）时按中文版处理；名字以 `_cn` 结尾、内含同名 PAZ 的一级子目录（如 `r18_cn`）作附加内容覆盖层，同名条目优先。脚本里的 `[e]` / `[j]` 行前缀取 `[e]` 一侧 |
| `.mys`（MoleBox / STELPACK） | 根目录唯一一个；从同目录或一级子目录的 PE 容器、ZIP 里静态读出目录密钥，不执行任何 Windows 程序 |

## 收录的方案

“已验证”指在 MuMu `x86_64` 上做过原版和汉化的功能检查，不是通关。

| 作品 / 版本标识 | PAZ 版本 | 状态 |
| --- | --- | --- |
| eden\* | 1 | 已验证 |
| Natsuzora no Perseus | 2 | 已验证 |
| Soreyori no Prologue | 2 | 已验证 |
| Soreyori no Prologue [BugBug] | 2 | 已验证 |
| Haru no Ashioto | 0 | 只收录，未实测 |
| Sakura no Sakukoro | 0 | 只收录，未实测 |
| ef - the first tale | 1 | MuMu x86_64 摸底（原生中文版），未走完整流程；密钥与口令来自游戏自带 exe 的密钥表，不在 GARbro 库里 |
| ef - the latter tale | 1 | MuMu x86_64 摸底（日文原版），未走完整流程；汉化封包解不开 |
| eden\* PLUS+MOSAIC | 1 | 只收录，未实测 |
| Mashiro Iro Symphony | 1 | 只收录，未实测 |
| Riddle Garden | 1 | 只收录，未实测 |
| Steal My Heart ~Rhapsody of moonlight~ | 1 | 只收录，未实测 |
| Tenshi no Nichiyoubi “ef - a fairy tale of the two.” Pleasurable Box | 1 | 只收录，未实测 |
| Trinoline [English] | 1 | 只收录，未实测 |
| Sono Hi no Kemono ni wa [Trial] | 1 | 只收录，未实测 |
| Sono Hi no Kemono ni wa | 2 | 只收录，未实测 |
| Tsumi no Hikari Rendezvous | 2 | 只收录，未实测 |
| Supipara Story #01 - Spring Has Come! | 2 | 只收录，未实测 |
| 12 no Tsuki no Eve | 2 | 只收录，未实测 |
| Trinoline | 2 | 只收录，未实测 |
| Trinoline: Genesis | 2 | 只收录，未实测 |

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

