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
