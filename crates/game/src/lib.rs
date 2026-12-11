#[cfg(target_os = "android")]
mod android;
#[cfg(any(target_os = "android", test))]
mod launch_settings;
// 桌面测试只编译快捷栏本体，调用方在 `android.rs`。
#[cfg(any(target_os = "android", test))]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod quickbar;
