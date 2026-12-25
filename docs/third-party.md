# 第三方组件

本项目保留 ReMinori 的原始提交、作者署名及 AGPL-3.0 LICENSE。

Android 软件视频后端使用 VideoLAN LibVLC，Maven 坐标固定为
`org.videolan.android:libvlc-all:3.7.5`。该 AAR 中的核心版本为 VLC 3.x；
项目仅从 AAR 提取所需 ABI 的原生库，不使用其 Java 界面。

- [LibVLC Android 源码与构建脚本](https://code.videolan.org/videolan/libvlcjni)
- [VLC 源码](https://code.videolan.org/videolan/vlc)
- [固定版本的 Maven 文件](https://repo1.maven.org/maven2/org/videolan/android/libvlc-all/3.7.5/)
- [VideoLAN 许可说明](https://www.videolan.org/legal.html)

LibVLC 接口使用 LGPL-2.1；其软件解码组件的版权、许可及对应源代码仍归各自作者。
分发构建产物时须随附相应许可与源码获取信息，并保留替换动态库的能力。
VLC 动态库和其附带的 libc++ 通过独立构建依赖取得，不将预编译库提交到本仓库。

其余 Rust 依赖的许可见各 crate 随附声明与 Cargo.lock；本仓库没有游戏资源。

## 内置字体

Android 内置 Noto Sans SC Regular（SIL OFL 1.1），授权全文随字体位于
`android/app/src/main/assets/fonts/OFL.txt` 并打入 APK。
源字体来自 Google Fonts 的固定提交 `1179807583d55291a13604e30b6affd988d08bb4`，
路径 `ofl/notosanssc/NotoSansSC[wght].ttf`，源 SHA-256：
`a3041811a78c361b1de50f953c805e0244951c21c5bd412f7232ef0d899af0da`。

仓库中的静态字重 400 由 fonttools 4.61.1 生成，没有按游戏文本裁剪字形。
输出 SHA-256 为 `416a2984419619790a969c9572f6b12f081f40797f7eceb66a143f5a4fc3ae9a`。
重建命令：`uv run --with fonttools==4.61.1 python tools/build-font.py --source <下载的源字体>`。
字体版权归 Adobe 及 Noto 项目原作者；没有安装或替换系统字体。

## GARbro PAZ / SQZ 格式参考

来源：https://github.com/morkt/GARbro ，PAZ 密钥数据库来源版本与算法范围见 `paz-compatibility.md`。SQZ 参考 `ArcFormats/Musica/ArcSQZ.cs`。以下 MIT 声明适用于相关参考算法及数据表；本宿主本身保持 AGPL-3.0。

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


## ShinkiEMU MoleBox / STELPACK 格式参考

来源：https://github.com/Project-Shinkirou/ShinkiEMU ，固定提交 `94f5a10e7faa76f6373071b662107c7a8f26e5bd`，参考 `Metadata/patches/common/molebox.luau` 和 `common/perseus.luau` 的通用解码算法。选择上游双授权中的 MIT；不包含其作品素材、汉化数据或实际包密钥。元数据只做静态解析，不运行补丁中的程序。

MIT License

Copyright (c) 2026 Project-Shinkirou contributors (formerly AstraEngine contributors)

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.

## 脚本运行行为参考

[shinki-emu-musica](https://github.com/Project-Shinkirou/shinki-emu-musica/tree/3e23ab6)（提交 3e23ab6）：已读、消息、存档及脚本控制的行为参考，未移植代码。
