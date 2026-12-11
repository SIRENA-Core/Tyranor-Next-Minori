# Android 视频实现

样本里的影片是 AVI/WMV3。Android 后端通过 LibVLC 3.x 的 C 回调接口进行软件解码，
不依赖 Android 平台对该格式提供硬件解码。

- Java 先加载 libc++ 与 libvlc，使 Android 的 JNI_OnLoad 得到 JavaVM。
- `PazMovieReader` 提供有界 Read/Seek；每次只读取所需档案范围，使用 64 KiB 循环密钥流解密。
  不将影片解包到临时文件，也不预读整部影片。
- 每次媒体打开都有独立 reader，close 回收；stop 同步等待回调结束后再释放上下文。
- 视频只分配一个对齐的原生解码缓冲区与最新发布帧，交由现有 wgpu 渲染。
  输出像素上限为 64 MiB；音频复用已有的有界 PCM 管道与 CPAL 混音。
- 暂停与恢复同时作用于音频流和 VLC；停止时先取消阻塞的 PCM 写入，再等待播放器停止。
- 解码失败默认记 `WARN` 日志，结束这段影片继续剧情；`MINORI_STRICT=1` 时停下并报错。

## 带独立音轨的影片（`.movie2`）

`.movie2 <视频> <宽> <高> <音轨> <采样率> <声道> [可跳过] [x] [y]` 和 `.movie` 走同一条播放管线：全屏、阻塞脚本直到播完，可跳过标志的写法也一样（`t`/`1`–`9` 可跳，`f`/`0` 不可跳，缺省可跳）。区别是视频流本身不带声音，声音是单独的音轨文件（样本 ef - the latter tale 放在 bgm 封包里，汉化包里的同名文件按覆盖规则优先）。

- 音轨等第一帧画面出现再开始，避免解码器起步慢造成声音超前；画面播完或被跳过时一起停止，不循环。
- 音量跟随 BGM 设置，BGM 静音时不放音轨。采样率、声道两个参数不使用，以音轨文件本身的格式为准。
- 少于 6 个参数时整条忽略，和原程序一致。

两种影片指令开播时都把脚本变量 `movieInterrupted` 置 0，玩家跳过时置 1。

## 图层内嵌视频

`.char movie` 作为立绘层的一部分静音循环播放，按图层的 `z`、透明度和位置参与合成。同时最多解码 2 路；超限或解码失败时退回同一图层的静态图。Windows 桌面端用 MediaFoundation，WASM 端只显示静态图。

## 影片字幕

支持外挂 `.ass`。汉化模式依次找 `<片名>.zh-CN.ass`、`<片名>.ass`（覆盖目录、游戏目录或汉化包内），原版模式只找 `<片名>.ja.ass`。

## 代码位置

| 位置 | 内容 |
| --- | --- |
| `crates/formats/src/paz.rs` | `PazMovieReader` |
| `crates/engine/src/android_video.rs` | LibVLC 后端 |
| `crates/engine/src/layer_video.rs` | 图层内嵌视频 |
| `crates/formats/src/ass.rs` | `.ass` 解析 |

实测范围见 [验收记录](validation.md)。
