# Android 视频实现

本地数据的影片为 AVI/WMV3。Android 后端通过 LibVLC 3.x 的 C 回调接口进行软件解码，
不依赖 Android 平台对该格式提供硬件解码。

- Java 先加载 libc++ 与 libvlc，使 Android 的 JNI_OnLoad 得到 JavaVM。
- `PazMovieReader` 提供有界 Read/Seek；每次只读取所需档案范围，使用 64 KiB 循环密钥流解密。
  不将影片解包到临时文件，也不预读整部影片。
- 每次媒体打开都有独立 reader，close 回收；stop 同步等待回调结束后再释放上下文。
- 视频只分配一个对齐的原生解码缓冲区与最新发布帧，交由现有 wgpu 渲染。
  输出像素上限为 64 MiB；音频复用已有的有界 PCM 管道与 CPAL 混音。
- 暂停与恢复同时作用于音频流和 VLC；停止时先取消阻塞的 PCM 写入，再等待播放器停止。
- 解码失败交给宿主显示错误，禁止静默把失败视频当作正常播放完成。

实现位于 `crates/formats/src/paz.rs` 与 `crates/engine/src/android_video.rs`。
本文件描述实现，不替代模拟器上的音画同步、完整播放及前后台切换验收。
