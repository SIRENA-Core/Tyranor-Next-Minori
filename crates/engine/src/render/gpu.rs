use crate::font::GlyphAtlas;
use crate::render::text::GlyphQuad;
use crate::render::Viewport;
use crate::resource::ResourceStore;
use crate::vfs::Image;
use crate::video::{MovieColorMatrix, MovieFrame, MoviePixels};
use bytemuck::{Pod, Zeroable};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
}
const SPRITE_WGSL: &str = r#"
struct VSOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) color: vec4<f32> };
@vertex fn vs(@location(0) p: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) color: vec4<f32>) -> VSOut {
    var o: VSOut;
    o.pos = vec4<f32>(p, 0.0, 1.0);
    o.uv = uv; o.color = color;
    return o;
}
@group(0) @binding(0) var samp: sampler;
@group(0) @binding(1) var tex: texture_2d<f32>;
@fragment fn fs(in: VSOut) -> @location(0) vec4<f32> {
    return textureSample(tex, samp, in.uv) * in.color;
}
@fragment fn fs_multiply(in: VSOut) -> @location(0) vec4<f32> {
    let p = textureSample(tex, samp, in.uv) * in.color;
    return vec4<f32>(vec3<f32>(1.0) - vec3<f32>(p.a) + p.rgb, 1.0);
}
"#;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SpriteBlend {
    Normal,
    Screen,
    Multiply,
    Additive,
}

/// 按原程序 0x41cee0 规则根据资源文件名后缀判断混合模式：
/// `_sc.png` 滤色、`_ml.png` 正片叠底、`_ad.png` 加法。
pub(crate) fn sprite_blend(name: &str) -> SpriteBlend {
    let base = crate::image_fx::base_name(name);
    let len = base.len();
    if len < 7 || !base.is_char_boundary(len - 7) {
        return SpriteBlend::Normal;
    }
    let tail = &base[len - 7..];
    if tail.eq_ignore_ascii_case("_sc.png") {
        SpriteBlend::Screen
    } else if tail.eq_ignore_ascii_case("_ml.png") {
        SpriteBlend::Multiply
    } else if tail.eq_ignore_ascii_case("_ad.png") {
        SpriteBlend::Additive
    } else {
        SpriteBlend::Normal
    }
}
const GLYPH_WGSL: &str = r#"
struct VSOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) color: vec4<f32> };
@vertex fn vs(@location(0) p: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) color: vec4<f32>) -> VSOut {
    var o: VSOut;
    o.pos = vec4<f32>(p, 0.0, 1.0);
    o.uv = uv; o.color = color;
    return o;
}
@group(0) @binding(0) var samp: sampler;
@group(0) @binding(1) var tex: texture_2d<f32>;
@fragment fn fs(in: VSOut) -> @location(0) vec4<f32> {
    let a = textureSample(tex, samp, in.uv).r;
    return vec4<f32>(in.color.rgb, in.color.a * a);
}
"#;
const MASK_WGSL: &str = r#"
struct VSOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) color: vec4<f32> };
@vertex fn vs(@location(0) p: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) color: vec4<f32>) -> VSOut {
    var o: VSOut;
    o.pos = vec4<f32>(p, 0.0, 1.0);
    o.uv = uv; o.color = color;
    return o;
}
@group(0) @binding(0) var samp: sampler;
@group(0) @binding(1) var tex_new: texture_2d<f32>;
@group(0) @binding(2) var tex_mask: texture_2d<f32>;
@group(0) @binding(3) var prog: texture_2d<f32>; // 1x1 R32Float 进度
@fragment fn fs(in: VSOut) -> @location(0) vec4<f32> {
    let m = textureSample(tex_mask, samp, in.uv).r;
    let p = textureLoad(prog, vec2<i32>(0, 0), 0).r;
    let on = select(0.0, 1.0, m <= p);
    return textureSample(tex_new, samp, in.uv) * vec4<f32>(1.0, 1.0, 1.0, on);
}
"#;
const MOVIE_WGSL: &str = r#"
struct VSOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) color: vec4<f32> };
@vertex fn vs(@location(0) p: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) color: vec4<f32>) -> VSOut {
    var o: VSOut;
    o.pos = vec4<f32>(p, 0.0, 1.0);
    o.uv = uv;
    o.color = color;
    return o;
}
@group(0) @binding(0) var samp: sampler;
@group(0) @binding(1) var luma_tex: texture_2d<f32>;
@group(0) @binding(2) var chroma_tex: texture_2d<f32>;

fn limited_yuv(uv_coord: vec2<f32>) -> vec3<f32> {
    let y = (textureSample(luma_tex, samp, uv_coord).r - 16.0 / 255.0)
        * (255.0 / 219.0);
    let uv = (textureSample(chroma_tex, samp, uv_coord).rg
        - vec2<f32>(128.0 / 255.0)) * (255.0 / 224.0);
    return vec3<f32>(y, uv.x, uv.y);
}

@fragment fn fs_601(in: VSOut) -> @location(0) vec4<f32> {
    let yuv = limited_yuv(in.uv);
    let rgb = vec3<f32>(
        yuv.x + 1.4020 * yuv.z,
        yuv.x - 0.344136 * yuv.y - 0.714136 * yuv.z,
        yuv.x + 1.7720 * yuv.y,
    );
    let a = clamp(in.color.a, 0.0, 1.0);
    return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * a, a);
}

@fragment fn fs_709(in: VSOut) -> @location(0) vec4<f32> {
    let yuv = limited_yuv(in.uv);
    let rgb = vec3<f32>(
        yuv.x + 1.5748 * yuv.z,
        yuv.x - 0.1873 * yuv.y - 0.4681 * yuv.z,
        yuv.x + 1.8556 * yuv.y,
    );
    let a = clamp(in.color.a, 0.0, 1.0);
    return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * a, a);
}
"#;
struct TextureEntry {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    bind: wgpu::BindGroup,
    bytes: u64,
    last_used: u64,
}
struct StageTarget {
    view: wgpu::TextureView,
    bind: wgpu::BindGroup,
    size: wgpu::Extent3d,
}
#[derive(Clone)]
pub(crate) struct StageFade {
    layers: std::ops::Range<usize>,
    progress: f32,
}
impl StageFade {
    /// 逐层淡入会让新背景透过立绘。保留图层自身的不透明度，只对合成结果淡入。
    pub(crate) fn compose<T>(
        sprites: &mut Vec<SpriteDraw>,
        progress: f32,
        has_stands: bool,
        push: impl FnOnce(&mut Vec<SpriteDraw>, f32) -> T,
    ) -> (T, Option<Self>) {
        let start = sprites.len();
        let result = push(sprites, if has_stands { 1.0 } else { progress });
        let fade = has_stands.then_some(Self { layers: start..sprites.len(), progress });
        (result, fade)
    }
}
struct EffectTexture {
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
    width: u32,
    height: u32,
}
enum MovieTextureKind {
    Nv12 { luma: wgpu::Texture, chroma: wgpu::Texture, bind: wgpu::BindGroup },
    Bgra8 { texture: wgpu::Texture, bind: wgpu::BindGroup },
    Rgba8 { texture: wgpu::Texture, bind: wgpu::BindGroup },
    External { texture: Arc<wgpu::Texture>, bind: wgpu::BindGroup },
}
struct MovieTexture {
    revision: u64,
    width: u32,
    height: u32,
    matrix: MovieColorMatrix,
    kind: MovieTextureKind,
}
#[derive(Clone)]
pub struct FrameDraw {
    pub sprites: Vec<SpriteDraw>,
    pub glyphs: Vec<GlyphQuad>,
    pub sprites2: Vec<SpriteDraw>,
    pub glyphs2: Vec<GlyphQuad>,
    pub effects: Vec<EffectSpriteDraw>,
    pub(crate) movie: Option<MovieFrame>,
    pub(crate) layer_movies: Vec<(String, MovieFrame)>,
    /// 整屏绕画面中心的旋转角（弧度），用于 `.shakeScreen O`。
    pub rotation: f32,
    pub(crate) stage_fade: Option<StageFade>,
    pub(crate) fg_rotation: Option<(std::ops::Range<usize>, crate::stage_fx::FgRotation)>,
}
#[derive(Clone)]
pub struct SpriteDraw {
    pub image: String,
    pub rect: [f32; 4],
    pub uv: [f32; 4],
    pub color: [f32; 4],
}
impl SpriteDraw {
    pub fn full_sized(image: impl Into<String>, w: f32, h: f32) -> Self {
        SpriteDraw {
            image: image.into(),
            rect: [0.0, 0.0, w, h],
            uv: [0.0, 0.0, 1.0, 1.0],
            color: [1.0; 4],
        }
    }
    pub fn full(image: impl Into<String>) -> Self {
        Self::full_sized(image, 1024.0, 640.0)
    }
}
#[derive(Clone)]
pub struct EffectSpriteDraw {
    pub image: String,
    pub x: i32,
    pub y: i32,
    pub alpha: u16,
}
/// 在物理像素坐标下把顶点绕游戏画面中心旋转 `angle` 弧度（保持横纵比例不变）。
fn rotate_ndc(vp: &Viewport, verts: &mut [Vertex], angle: f32) {
    let center = [vp.logical_w * 0.5, vp.logical_h * 0.5];
    rotate_about(vp, verts, angle, center, center);
}
fn rotate_about(vp: &Viewport, verts: &mut [Vertex], angle: f32, source: [f32; 2], target: [f32; 2]) {
    let (w, h) = (vp.phys_w.max(1) as f32, vp.phys_h.max(1) as f32);
    let cx = vp.origin_x + source[0] * vp.scale;
    let cy = vp.origin_y + source[1] * vp.scale;
    let tx = vp.origin_x + target[0] * vp.scale;
    let ty = vp.origin_y + target[1] * vp.scale;
    let (sin, cos) = angle.sin_cos();
    for v in verts {
        let px = (v.pos[0] + 1.0) * 0.5 * w - cx;
        let py = (1.0 - v.pos[1]) * 0.5 * h - cy;
        let (rx, ry) = (px * cos - py * sin + tx, px * sin + py * cos + ty);
        v.pos = [rx / w * 2.0 - 1.0, 1.0 - ry / h * 2.0];
    }
}
fn max_effect_pixel(
    dst_value: &mut u32,
    dst_rgba: &mut [u8],
    src_rgba: &[u8],
    object_alpha: u32,
) {
    let src_alpha = src_rgba[3] as u32;
    let alpha = if object_alpha >= 255 {
        src_alpha
    } else {
        object_alpha * src_alpha / 255
    };
    if alpha == 0 {
        return;
    }
    let (r, g, b) = (src_rgba[0] as u32, src_rgba[1] as u32, src_rgba[2] as u32);
    let value = (alpha << 24) | (r << 16) | (g << 8) | b;
    if value <= *dst_value {
        return;
    }
    *dst_value = value;
    dst_rgba[0] = ((r * alpha + 127) / 255) as u8;
    dst_rgba[1] = ((g * alpha + 127) / 255) as u8;
    dst_rgba[2] = ((b * alpha + 127) / 255) as u8;
    dst_rgba[3] = alpha as u8;
}
#[derive(Clone)]
pub struct MaskTransitionDraw {
    pub image: String,
    pub mask: String,
    pub rect: [f32; 4],
    pub progress: f32,
}
/// 宿主控件位图（预乘 alpha 的 RGBA8）。`id` 相同视为内容相同。
pub struct OverlayBitmap {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
/// 画在游戏画面之上的一层，`rect` 是物理像素 x/y/w/h，可落在黑边里。
#[derive(Clone)]
pub struct OverlayLayer {
    pub bitmap: Arc<OverlayBitmap>,
    pub rect: [f32; 4],
    pub alpha: f32,
}
pub struct Renderer {
    overlay: Vec<OverlayLayer>,
    overlay_textures: HashMap<u64, wgpu::BindGroup>,
    overlay_vertex_buffer: Option<wgpu::Buffer>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    surface: Option<wgpu::Surface<'static>>,
    instance: wgpu::Instance,
    config: wgpu::SurfaceConfiguration,
    sprite_pipe: wgpu::RenderPipeline,
    sprite_screen_pipe: wgpu::RenderPipeline,
    sprite_multiply_pipe: wgpu::RenderPipeline,
    sprite_add_pipe: wgpu::RenderPipeline,
    glyph_pipe: wgpu::RenderPipeline,
    mask_pipe: wgpu::RenderPipeline,
    movie_nv12_pipe_601: wgpu::RenderPipeline,
    movie_nv12_pipe_709: wgpu::RenderPipeline,
    movie_bgra_pipe: wgpu::RenderPipeline,
    tex_bgl: wgpu::BindGroupLayout,
    mask_bgl: wgpu::BindGroupLayout,
    movie_bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    progress_tex: wgpu::Texture,
    progress_view: wgpu::TextureView,
    progress_bind: Option<wgpu::BindGroup>,
    stage_target: Option<StageTarget>,
    effect_texture: Option<EffectTexture>,
    movie_texture: Option<MovieTexture>,
    layer_movie_textures: HashMap<String, MovieTexture>,
    textures: HashMap<String, TextureEntry>,
    missing_textures: HashSet<String>,
    texture_bytes: u64,
    texture_clock: u64,
    texture_budget: u64,
    atlas_texture: Option<wgpu::Texture>,
    atlas_bind: Option<wgpu::BindGroup>,
    atlas_uploaded_gen: u64,
    vertex_buffer: Option<wgpu::Buffer>,
}
impl Renderer {
    pub async fn new(
        window: impl wgpu::WindowHandle + 'static,
        phys_w: u32,
        phys_h: u32,
    ) -> anyhow::Result<Self> {
        let backends = std::env::var("EDEN_BACKEND")
            .ok()
            .and_then(|b| wgpu::Backends::from_bits(b.parse::<u32>().unwrap_or(0)))
            .unwrap_or(if cfg!(target_os = "android") {
                // GLES avoids vendor Vulkan debug-utils crashes on Android emulators.
                wgpu::Backends::GL
            } else {
                wgpu::Backends::PRIMARY
            });
        let instance = wgpu::Instance::new(
            &wgpu::InstanceDescriptor {
                backends,
                flags: if cfg!(target_os = "android") {
                    wgpu::InstanceFlags::empty()
                } else {
                    wgpu::InstanceFlags::default()
                },
                ..Default::default()
            },
        );
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Window(Box::new(window)))?;
        let adapter = instance
            .request_adapter(
                &wgpu::RequestAdapterOptions {
                    power_preference: std::env::var_os("EDEN_GPU")
                        .map(|v| {
                            if v == "low" {
                                wgpu::PowerPreference::LowPower
                            } else {
                                wgpu::PowerPreference::HighPerformance
                            }
                        })
                        .unwrap_or(wgpu::PowerPreference::LowPower),
                    compatible_surface: Some(&surface),
                    force_fallback_adapter: false,
                },
            )
            .await?;
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("eden"),
                    ..Default::default()
                },
            )
            .await?;
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| {
                matches!(
                    f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
                )
            })
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: phys_w.max(1),
            height: phys_h.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&device, &config);
        let sampler = device
            .create_sampler(
                &wgpu::SamplerDescriptor {
                    address_mode_u: wgpu::AddressMode::ClampToEdge,
                    address_mode_v: wgpu::AddressMode::ClampToEdge,
                    address_mode_w: wgpu::AddressMode::ClampToEdge,
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    ..Default::default()
                },
            );
        let tex_bgl = device
            .create_bind_group_layout(
                &wgpu::BindGroupLayoutDescriptor {
                    label: Some("tex-bgl"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(
                                wgpu::SamplerBindingType::Filtering,
                            ),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float {
                                    filterable: true,
                                },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                    ],
                },
            );
        let mask_bgl = device
            .create_bind_group_layout(
                &wgpu::BindGroupLayoutDescriptor {
                    label: Some("mask-bgl"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(
                                wgpu::SamplerBindingType::Filtering,
                            ),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float {
                                    filterable: true,
                                },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float {
                                    filterable: true,
                                },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float {
                                    filterable: false,
                                },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                    ],
                },
            );
        let movie_bgl = device
            .create_bind_group_layout(
                &wgpu::BindGroupLayoutDescriptor {
                    label: Some("movie-nv12-bgl"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(
                                wgpu::SamplerBindingType::Filtering,
                            ),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float {
                                    filterable: true,
                                },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float {
                                    filterable: true,
                                },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                    ],
                },
            );
        let vb_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x2, 1 => Float32x2, 2 => Float32x4
            ],
        };
        let make_pipe = |
            wgsl: &str,
            bgl: &wgpu::BindGroupLayout,
            vb_layout: &wgpu::VertexBufferLayout,
            blend: wgpu::BlendState,
            fragment_entry: &str,
        | -> wgpu::RenderPipeline {
            let module = device
                .create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("sprite-wgsl"),
                    source: wgpu::ShaderSource::Wgsl(wgsl.into()),
                });
            let layout = device
                .create_pipeline_layout(
                    &wgpu::PipelineLayoutDescriptor {
                        label: None,
                        bind_group_layouts: &[bgl],
                        push_constant_ranges: &[],
                    },
                );
            device
                .create_render_pipeline(
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("pipe"),
                        layout: Some(&layout),
                        vertex: wgpu::VertexState {
                            module: &module,
                            entry_point: Some("vs"),
                            compilation_options: Default::default(),
                            buffers: &[vb_layout.clone()],
                        },
                        primitive: wgpu::PrimitiveState {
                            topology: wgpu::PrimitiveTopology::TriangleList,
                            ..Default::default()
                        },
                        depth_stencil: None,
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: &module,
                            entry_point: Some(fragment_entry),
                            compilation_options: Default::default(),
                            targets: &[
                                Some(wgpu::ColorTargetState {
                                    format,
                                    blend: Some(blend),
                                    write_mask: wgpu::ColorWrites::ALL,
                                }),
                            ],
                        }),
                        multiview: None,
                        cache: None,
                    },
                )
        };
        let sprite_pipe = make_pipe(
            SPRITE_WGSL,
            &tex_bgl,
            &vb_layout,
            wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            "fs",
        );
        let sprite_screen_pipe = make_pipe(
            SPRITE_WGSL,
            &tex_bgl,
            &vb_layout,
            wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::OneMinusDst,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Zero,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            },
            "fs",
        );
        let sprite_multiply_pipe = make_pipe(
            SPRITE_WGSL,
            &tex_bgl,
            &vb_layout,
            wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Zero,
                    dst_factor: wgpu::BlendFactor::Src,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Zero,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            },
            "fs_multiply",
        );
        let sprite_add_pipe = make_pipe(
            SPRITE_WGSL,
            &tex_bgl,
            &vb_layout,
            wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Zero,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            },
            "fs",
        );
        let glyph_pipe = make_pipe(
            GLYPH_WGSL,
            &tex_bgl,
            &vb_layout,
            wgpu::BlendState::ALPHA_BLENDING,
            "fs",
        );
        let mask_pipe = make_pipe(
            MASK_WGSL,
            &mask_bgl,
            &vb_layout,
            wgpu::BlendState::ALPHA_BLENDING,
            "fs",
        );
        let movie_nv12_pipe_601 = make_pipe(
            MOVIE_WGSL,
            &movie_bgl,
            &vb_layout,
            wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            "fs_601",
        );
        let movie_nv12_pipe_709 = make_pipe(
            MOVIE_WGSL,
            &movie_bgl,
            &vb_layout,
            wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            "fs_709",
        );
        let movie_bgra_pipe = make_pipe(
            SPRITE_WGSL,
            &tex_bgl,
            &vb_layout,
            wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            "fs",
        );
        let progress_tex = device
            .create_texture(
                &wgpu::TextureDescriptor {
                    label: Some("progress"),
                    size: wgpu::Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::R32Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                },
            );
        let progress_view = progress_tex.create_view(&Default::default());
        Ok(Renderer {
            overlay: Vec::new(),
            overlay_textures: HashMap::new(),
            overlay_vertex_buffer: None,
            device,
            queue,
            surface: Some(surface),
            instance,
            config,
            sprite_pipe,
            sprite_screen_pipe,
            sprite_multiply_pipe,
            sprite_add_pipe,
            glyph_pipe,
            mask_pipe,
            movie_nv12_pipe_601,
            movie_nv12_pipe_709,
            movie_bgra_pipe,
            tex_bgl,
            mask_bgl,
            movie_bgl,
            sampler,
            progress_tex,
            progress_view,
            progress_bind: None,
            stage_target: None,
            effect_texture: None,
            movie_texture: None,
            layer_movie_textures: HashMap::new(),
            textures: HashMap::new(),
            missing_textures: HashSet::new(),
            texture_bytes: 0,
            texture_clock: 0,
            texture_budget: 256 * 1024 * 1024,
            atlas_texture: None,
            atlas_bind: None,
            atlas_uploaded_gen: 0,
            vertex_buffer: None,
        })
    }
    pub fn resize(&mut self, w: u32, h: u32) {
        if w > 0 && h > 0 && (self.config.width != w || self.config.height != h) {
            self.config.width = w;
            self.config.height = h;
            if let Some(surface) = &self.surface {
                surface.configure(&self.device, &self.config);
            }
        }
    }
    /// Android destroys its native surface on suspend; keep VM and GPU assets alive.
    pub fn suspend_surface(&mut self) {
        self.surface = None;
    }
    pub fn resume_surface(&mut self, window: impl wgpu::WindowHandle + 'static) -> anyhow::Result<()> {
        let surface = self.instance.create_surface(wgpu::SurfaceTarget::Window(Box::new(window)))?;
        surface.configure(&self.device, &self.config);
        self.surface = Some(surface);
        Ok(())
    }
    pub fn config_width(&self) -> u32 {
        self.config.width
    }
    pub fn config_height(&self) -> u32 {
        self.config.height
    }
    fn ensure_texture(&mut self, name: &str, img: &Image, premultiply: bool) {
        self.texture_clock = self.texture_clock.wrapping_add(1);
        if let Some(entry) = self.textures.get_mut(name) {
            entry.last_used = self.texture_clock;
            return;
        }
        let size = wgpu::Extent3d {
            width: img.w,
            height: img.h,
            depth_or_array_layers: 1,
        };
        let texture = self
            .device
            .create_texture(
                &wgpu::TextureDescriptor {
                    label: Some(name),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                },
            );
        let data: Vec<u8> = if premultiply {
            let mut px = img.rgba.clone();
            for p in px.chunks_exact_mut(4) {
                if p[3] != 255 {
                    let a = p[3] as u16;
                    for c in &mut p[..3] {
                        *c = ((*c as u16 * a + 127) / 255) as u8;
                    }
                }
            }
            px
        } else {
            img.rgba.clone()
        };
        self.queue
            .write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(img.w * 4),
                    rows_per_image: Some(img.h),
                },
                size,
            );
        let view = texture.create_view(&Default::default());
        let bind = self
            .device
            .create_bind_group(
                &wgpu::BindGroupDescriptor {
                    label: Some(name),
                    layout: &self.tex_bgl,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                    ],
                },
            );
        let bytes = u64::from(img.w) * u64::from(img.h) * 4;
        self.texture_bytes = self.texture_bytes.saturating_add(bytes);
        self.textures
            .insert(
                name.to_string(),
                TextureEntry {
                    _texture: texture,
                    view,
                    bind,
                    bytes,
                    last_used: self.texture_clock,
                },
            );
    }
    fn trim_texture_cache(&mut self, pinned: &std::collections::HashSet<String>) {
        while self.texture_bytes > self.texture_budget {
            let candidate = self
                .textures
                .iter()
                .filter(|(name, _)| !pinned.contains(*name))
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(name, _)| name.clone());
            let Some(candidate) = candidate else { break };
            if let Some(entry) = self.textures.remove(&candidate) {
                self.texture_bytes = self.texture_bytes.saturating_sub(entry.bytes);
            }
        }
    }
    pub fn prefetch(&mut self, resources: &dyn ResourceStore, names: &[&str]) {
        for name in names {
            if name.is_empty() || name.starts_with(crate::layer_video::LAYER_MOVIE_PREFIX) {
                continue;
            }
            if self.textures.contains_key(*name) {
                self.texture_clock = self.texture_clock.wrapping_add(1);
                if let Some(entry) = self.textures.get_mut(*name) {
                    entry.last_used = self.texture_clock;
                }
                continue;
            }
            if let Some(img) = resources.request_image(name).ready() {
                self.ensure_texture(name, &img, true);
            } else if self.missing_textures.insert((*name).to_string()) {
                log::warn!("贴图缺失: {name}");
            }
        }
    }
    fn update_effect_texture(
        &mut self,
        vp: &Viewport,
        draws: &[EffectSpriteDraw],
        resources: &dyn ResourceStore,
    ) {
        let w = (vp.logical_w.round() as usize).clamp(1, 3840);
        let h = (vp.logical_h.round() as usize).clamp(1, 2160);
        let recreate = self
            .effect_texture
            .as_ref()
            .is_none_or(|e| e.width != w as u32 || e.height != h as u32);
        if recreate {
            let texture = self
                .device
                .create_texture(
                    &wgpu::TextureDescriptor {
                        label: Some("effect-layer"),
                        size: wgpu::Extent3d {
                            width: w as u32,
                            height: h as u32,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING
                            | wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                    },
                );
            let view = texture.create_view(&Default::default());
            let bind = self
                .device
                .create_bind_group(
                    &wgpu::BindGroupDescriptor {
                        label: Some("effect-layer-bind"),
                        layout: &self.tex_bgl,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view),
                            },
                        ],
                    },
                );
            self.effect_texture = Some(EffectTexture {
                texture,
                bind,
                width: w as u32,
                height: h as u32,
            });
        }
        let mut packed = vec![0u32; w * h];
        let mut rgba = vec![0u8; w * h * 4];
        for draw in draws {
            let Some(image) = resources.request_image(&draw.image).ready() else {
                continue;
            };
            let object_alpha = draw.alpha as u32;
            let logical_w = image.logical_w.max(1.0).round() as i32;
            let logical_h = image.logical_h.max(1.0).round() as i32;
            for ly in 0..logical_h {
                let dy = draw.y + ly;
                if !(0..h as i32).contains(&dy) {
                    continue;
                }
                let sy = ((ly as f32 + 0.5) * image.h as f32 / logical_h as f32)
                    .floor()
                    .clamp(0.0, image.h.saturating_sub(1) as f32) as usize;
                for lx in 0..logical_w {
                    let dx = draw.x + lx;
                    if !(0..w as i32).contains(&dx) {
                        continue;
                    }
                    let sx = ((lx as f32 + 0.5) * image.w as f32 / logical_w as f32)
                        .floor()
                        .clamp(0.0, image.w.saturating_sub(1) as f32) as usize;
                    let src = (sy * image.w as usize + sx) * 4;
                    let dst = dy as usize * w + dx as usize;
                    let out = dst * 4;
                    max_effect_pixel(
                        &mut packed[dst],
                        &mut rgba[out..out + 4],
                        &image.rgba[src..src + 4],
                        object_alpha,
                    );
                }
            }
        }
        self.queue
            .write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.effect_texture.as_ref().unwrap().texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some((w * 4) as u32),
                    rows_per_image: Some(h as u32),
                },
                wgpu::Extent3d {
                    width: w as u32,
                    height: h as u32,
                    depth_or_array_layers: 1,
                },
            );
    }
    fn update_movie_texture(&mut self, frame: Option<&MovieFrame>) {
        let Some(frame) = frame else {
            return;
        };
        Self::upload_movie_texture_slot(
            &self.device,
            &self.queue,
            &self.sampler,
            &self.tex_bgl,
            &self.movie_bgl,
            &mut self.movie_texture,
            frame,
        );
    }
    fn update_layer_movie_textures(&mut self, frames: &[(String, MovieFrame)]) {
        self.layer_movie_textures
            .retain(|key, _| frames.iter().any(|(k, _)| k == key));
        for (key, frame) in frames {
            let mut slot = self.layer_movie_textures.remove(key);
            Self::upload_movie_texture_slot(
                &self.device,
                &self.queue,
                &self.sampler,
                &self.tex_bgl,
                &self.movie_bgl,
                &mut slot,
                frame,
            );
            if let Some(tex) = slot {
                self.layer_movie_textures.insert(key.clone(), tex);
            }
        }
    }
    fn upload_movie_texture_slot(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        sampler: &wgpu::Sampler,
        tex_bgl: &wgpu::BindGroupLayout,
        movie_bgl: &wgpu::BindGroupLayout,
        slot: &mut Option<MovieTexture>,
        frame: &MovieFrame,
    ) {
        let compatible = slot
            .as_ref()
            .is_some_and(|texture| {
                texture.width == frame.width && texture.height == frame.height
                    && match (&texture.kind, &frame.pixels) {
                        (MovieTextureKind::Nv12 { .. }, MoviePixels::Nv12 { .. })
                        | (MovieTextureKind::Bgra8 { .. }, MoviePixels::Bgra8(_))
                        | (MovieTextureKind::Rgba8 { .. }, MoviePixels::Rgba8(_)) => true,
                        (
                            MovieTextureKind::External { texture, .. },
                            MoviePixels::Rgba8Texture(source),
                        ) => Arc::ptr_eq(texture, source),
                        _ => false,
                    }
            });
        if !compatible {
            let size = wgpu::Extent3d {
                width: frame.width,
                height: frame.height,
                depth_or_array_layers: 1,
            };
            let kind = match &frame.pixels {
                MoviePixels::Nv12 { .. } => {
                    let luma = device
                        .create_texture(
                            &wgpu::TextureDescriptor {
                                label: Some("movie-luma"),
                                size,
                                mip_level_count: 1,
                                sample_count: 1,
                                dimension: wgpu::TextureDimension::D2,
                                format: wgpu::TextureFormat::R8Unorm,
                                usage: wgpu::TextureUsages::TEXTURE_BINDING
                                    | wgpu::TextureUsages::COPY_DST,
                                view_formats: &[],
                            },
                        );
                    let chroma = device
                        .create_texture(
                            &wgpu::TextureDescriptor {
                                label: Some("movie-chroma"),
                                size: wgpu::Extent3d {
                                    width: frame.width / 2,
                                    height: frame.height / 2,
                                    depth_or_array_layers: 1,
                                },
                                mip_level_count: 1,
                                sample_count: 1,
                                dimension: wgpu::TextureDimension::D2,
                                format: wgpu::TextureFormat::Rg8Unorm,
                                usage: wgpu::TextureUsages::TEXTURE_BINDING
                                    | wgpu::TextureUsages::COPY_DST,
                                view_formats: &[],
                            },
                        );
                    let luma_view = luma.create_view(&Default::default());
                    let chroma_view = chroma.create_view(&Default::default());
                    let bind = device
                        .create_bind_group(
                            &wgpu::BindGroupDescriptor {
                                label: Some("movie-nv12-bind"),
                                layout: movie_bgl,
                                entries: &[
                                    wgpu::BindGroupEntry {
                                        binding: 0,
                                        resource: wgpu::BindingResource::Sampler(sampler),
                                    },
                                    wgpu::BindGroupEntry {
                                        binding: 1,
                                        resource: wgpu::BindingResource::TextureView(&luma_view),
                                    },
                                    wgpu::BindGroupEntry {
                                        binding: 2,
                                        resource: wgpu::BindingResource::TextureView(&chroma_view),
                                    },
                                ],
                            },
                        );
                    MovieTextureKind::Nv12 {
                        luma,
                        chroma,
                        bind,
                    }
                }
                MoviePixels::Bgra8(_) => {
                    let texture = device
                        .create_texture(
                            &wgpu::TextureDescriptor {
                                label: Some("movie-bgra"),
                                size,
                                mip_level_count: 1,
                                sample_count: 1,
                                dimension: wgpu::TextureDimension::D2,
                                format: wgpu::TextureFormat::Bgra8Unorm,
                                usage: wgpu::TextureUsages::TEXTURE_BINDING
                                    | wgpu::TextureUsages::COPY_DST,
                                view_formats: &[],
                            },
                        );
                    let view = texture.create_view(&Default::default());
                    let bind = device
                        .create_bind_group(
                            &wgpu::BindGroupDescriptor {
                                label: Some("movie-bgra-bind"),
                                layout: tex_bgl,
                                entries: &[
                                    wgpu::BindGroupEntry {
                                        binding: 0,
                                        resource: wgpu::BindingResource::Sampler(sampler),
                                    },
                                    wgpu::BindGroupEntry {
                                        binding: 1,
                                        resource: wgpu::BindingResource::TextureView(&view),
                                    },
                                ],
                            },
                        );
                    MovieTextureKind::Bgra8 {
                        texture,
                        bind,
                    }
                }
                MoviePixels::Rgba8(_) => {
                    let texture = device
                        .create_texture(
                            &wgpu::TextureDescriptor {
                                label: Some("movie-rgba"),
                                size,
                                mip_level_count: 1,
                                sample_count: 1,
                                dimension: wgpu::TextureDimension::D2,
                                format: wgpu::TextureFormat::Rgba8Unorm,
                                usage: wgpu::TextureUsages::TEXTURE_BINDING
                                    | wgpu::TextureUsages::COPY_DST,
                                view_formats: &[],
                            },
                        );
                    let view = texture.create_view(&Default::default());
                    let bind = device
                        .create_bind_group(
                            &wgpu::BindGroupDescriptor {
                                label: Some("movie-rgba-bind"),
                                layout: tex_bgl,
                                entries: &[
                                    wgpu::BindGroupEntry {
                                        binding: 0,
                                        resource: wgpu::BindingResource::Sampler(sampler),
                                    },
                                    wgpu::BindGroupEntry {
                                        binding: 1,
                                        resource: wgpu::BindingResource::TextureView(&view),
                                    },
                                ],
                            },
                        );
                    MovieTextureKind::Rgba8 {
                        texture,
                        bind,
                    }
                }
                MoviePixels::Rgba8Texture(external) => {
                    let view = external.create_view(&Default::default());
                    let bind = device
                        .create_bind_group(
                            &wgpu::BindGroupDescriptor {
                                label: Some("movie-external-bind"),
                                layout: tex_bgl,
                                entries: &[
                                    wgpu::BindGroupEntry {
                                        binding: 0,
                                        resource: wgpu::BindingResource::Sampler(sampler),
                                    },
                                    wgpu::BindGroupEntry {
                                        binding: 1,
                                        resource: wgpu::BindingResource::TextureView(&view),
                                    },
                                ],
                            },
                        );
                    MovieTextureKind::External {
                        texture: Arc::clone(external),
                        bind,
                    }
                }
            };
            *slot = Some(MovieTexture {
                revision: 0,
                width: frame.width,
                height: frame.height,
                matrix: frame.matrix,
                kind,
            });
        }
        let texture = slot.as_mut().unwrap();
        texture.matrix = frame.matrix;
        if texture.revision == frame.revision {
            return;
        }
        match (&texture.kind, &frame.pixels) {
            (
                MovieTextureKind::Nv12 { luma, chroma, .. },
                MoviePixels::Nv12 { luma: y, chroma: uv },
            ) => {
                queue
                    .write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: luma,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        y,
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(frame.width),
                            rows_per_image: Some(frame.height),
                        },
                        wgpu::Extent3d {
                            width: frame.width,
                            height: frame.height,
                            depth_or_array_layers: 1,
                        },
                    );
                queue
                    .write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: chroma,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        uv,
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(frame.width),
                            rows_per_image: Some(frame.height / 2),
                        },
                        wgpu::Extent3d {
                            width: frame.width / 2,
                            height: frame.height / 2,
                            depth_or_array_layers: 1,
                        },
                    );
            }
            (MovieTextureKind::Bgra8 { texture, .. }, MoviePixels::Bgra8(pixels))
            | (MovieTextureKind::Rgba8 { texture, .. }, MoviePixels::Rgba8(pixels)) => {
                queue
                    .write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        pixels,
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(frame.width * 4),
                            rows_per_image: Some(frame.height),
                        },
                        wgpu::Extent3d {
                            width: frame.width,
                            height: frame.height,
                            depth_or_array_layers: 1,
                        },
                    );
            }
            (MovieTextureKind::External { .. }, MoviePixels::Rgba8Texture(_)) => {}
            _ => unreachable!(),
        }
        texture.revision = frame.revision;
    }
    fn ensure_atlas(&mut self, atlas: &mut GlyphAtlas) -> bool {
        let dims = atlas.atlas_dims();
        if self.atlas_texture.is_none() {
            let texture = self
                .device
                .create_texture(
                    &wgpu::TextureDescriptor {
                        label: Some("glyph-atlas"),
                        size: wgpu::Extent3d {
                            width: dims.0,
                            height: dims.1,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::R8Unorm,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING
                            | wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                    },
                );
            let view = texture.create_view(&Default::default());
            let bind = self
                .device
                .create_bind_group(
                    &wgpu::BindGroupDescriptor {
                        label: Some("glyph-bind"),
                        layout: &self.tex_bgl,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view),
                            },
                        ],
                    },
                );
            self.atlas_texture = Some(texture);
            self.atlas_bind = Some(bind);
            atlas.dirty = true;
        }
        if atlas.dirty {
            let size = wgpu::Extent3d {
                width: dims.0,
                height: dims.1,
                depth_or_array_layers: 1,
            };
            self.queue
                .write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: self.atlas_texture.as_ref().unwrap(),
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    atlas.atlas_data(),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(dims.0),
                        rows_per_image: Some(dims.1),
                    },
                    size,
                );
            atlas.dirty = false;
            self.atlas_uploaded_gen += 1;
            true
        } else {
            false
        }
    }
    fn quad_verts(
        vp: &Viewport,
        rect: [f32; 4],
        uv: [f32; 4],
        color: [f32; 4],
    ) -> [Vertex; 6] {
        let [x0, y0, x1, y1] = vp.rect_to_ndc(rect[0], rect[1], rect[2], rect[3]);
        let (u0, v0, u1, v1) = (uv[0], uv[1], uv[0] + uv[2], uv[1] + uv[3]);
        [
            Vertex {
                pos: [x0, y0],
                uv: [u0, v0],
                color,
            },
            Vertex {
                pos: [x1, y0],
                uv: [u1, v0],
                color,
            },
            Vertex {
                pos: [x0, y1],
                uv: [u0, v1],
                color,
            },
            Vertex {
                pos: [x0, y1],
                uv: [u0, v1],
                color,
            },
            Vertex {
                pos: [x1, y0],
                uv: [u1, v0],
                color,
            },
            Vertex {
                pos: [x1, y1],
                uv: [u1, v1],
                color,
            },
        ]
    }
    pub fn render(
        &mut self,
        vp: &Viewport,
        draw: &FrameDraw,
        mask_tr: Option<&MaskTransitionDraw>,
        atlas: &mut GlyphAtlas,
        resources: &dyn ResourceStore,
    ) -> anyhow::Result<()> {
        let Some(surface) = self.surface.as_ref() else { return Ok(()); };
        let frame = match surface.get_current_texture() {
            Ok(f) => f,
            Err(e) => {
                log::warn!("获取表面失败: {e}（重配置后跳过本帧）");
                surface.configure(&self.device, &self.config);
                return Ok(());
            }
        };
        let view = frame.texture.create_view(&Default::default());
        self.submit_to(vp, draw, mask_tr, atlas, resources, &view);
        self.submit_overlay(&view);
        frame.present();
        Ok(())
    }
    pub fn set_overlay(&mut self, layers: Vec<OverlayLayer>) {
        self.overlay = layers;
    }
    /// 只画到屏幕表面：缩略图和离屏截图不带控件。
    fn submit_overlay(&mut self, view: &wgpu::TextureView) {
        self.overlay_textures
            .retain(|id, _| self.overlay.iter().any(|layer| layer.bitmap.id == *id));
        if self.overlay.is_empty() {
            return;
        }
        let (w, h) = (self.config.width, self.config.height);
        let surface = Viewport::with_logical(w, h, w as f32, h as f32);
        let mut verts: Vec<Vertex> = Vec::with_capacity(self.overlay.len() * 6);
        for layer in &self.overlay {
            let a = layer.alpha.clamp(0.0, 1.0);
            verts.extend_from_slice(&Self::quad_verts(
                &surface,
                layer.rect,
                [0.0, 0.0, 1.0, 1.0],
                [a; 4],
            ));
            let bitmap = &layer.bitmap;
            if self.overlay_textures.contains_key(&bitmap.id) {
                continue;
            }
            let size = wgpu::Extent3d {
                width: bitmap.width,
                height: bitmap.height,
                depth_or_array_layers: 1,
            };
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("overlay"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &bitmap.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bitmap.width * 4),
                    rows_per_image: Some(bitmap.height),
                },
                size,
            );
            let view = texture.create_view(&Default::default());
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("overlay-bind"),
                layout: &self.tex_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                ],
            });
            self.overlay_textures.insert(bitmap.id, bind);
        }
        let bytes: &[u8] = bytemuck::cast_slice(&verts);
        let buffer = self
            .overlay_vertex_buffer
            .take()
            .filter(|b| b.size() >= bytes.len() as u64)
            .unwrap_or_else(|| {
                self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("overlay-verts"),
                    size: bytes.len() as u64 * 2,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            });
        self.queue.write_buffer(&buffer, 0, bytes);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("overlay"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.sprite_pipe);
            pass.set_vertex_buffer(0, buffer.slice(..));
            for (index, layer) in self.overlay.iter().enumerate() {
                if let Some(bind) = self.overlay_textures.get(&layer.bitmap.id) {
                    pass.set_bind_group(0, bind, &[]);
                    let start = index as u32 * 6;
                    pass.draw(start..start + 6, 0..1);
                }
            }
        }
        self.queue.submit([encoder.finish()]);
        self.overlay_vertex_buffer = Some(buffer);
    }
    pub fn render_clear(&mut self, rgba: [f64; 4]) -> anyhow::Result<()> {
        let Some(surface) = self.surface.as_ref() else { return Ok(()); };
        let frame = match surface.get_current_texture() {
            Ok(frame) => frame,
            Err(error) => {
                log::warn!("获取表面失败: {error}（重配置后跳过本帧）");
                surface.configure(&self.device, &self.config);
                return Ok(());
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self
            .device
            .create_command_encoder(
                &wgpu::CommandEncoderDescriptor {
                    label: Some("eden-web-smoke-clear"),
                },
            );
        {
            let _pass = encoder
                .begin_render_pass(
                    &wgpu::RenderPassDescriptor {
                        label: Some("eden-web-smoke-pass"),
                        color_attachments: &[
                            Some(wgpu::RenderPassColorAttachment {
                                view: &view,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color {
                                        r: rgba[0],
                                        g: rgba[1],
                                        b: rgba[2],
                                        a: rgba[3],
                                    }),
                                    store: wgpu::StoreOp::Store,
                                },
                                depth_slice: None,
                            }),
                        ],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                    },
                );
        }
        self.queue.submit(Some(encoder.finish()));
        frame.present();
        Ok(())
    }
    pub fn render_offscreen(
        &mut self,
        vp: &Viewport,
        draw: &FrameDraw,
        mask_tr: Option<&MaskTransitionDraw>,
        atlas: &mut GlyphAtlas,
        resources: &dyn ResourceStore,
        out: &Path,
    ) -> anyhow::Result<()> {
        let size = wgpu::Extent3d {
            width: vp.phys_w,
            height: vp.phys_h,
            depth_or_array_layers: 1,
        };
        let texture = self
            .device
            .create_texture(
                &wgpu::TextureDescriptor {
                    label: Some("offscreen"),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: self.config.format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                },
            );
        let view = texture.create_view(&Default::default());
        self.submit_to(vp, draw, mask_tr, atlas, resources, &view);
        let bpr = ((vp.phys_w * 4 + 255) / 256 * 256) as u64;
        let buf = self
            .device
            .create_buffer(
                &wgpu::BufferDescriptor {
                    label: Some("shot"),
                    size: bpr * vp.phys_h as u64,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                },
            );
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bpr as u32),
                    rows_per_image: Some(vp.phys_h),
                },
            },
            size,
        );
        self.queue.submit([enc.finish()]);
        let slice = buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice
            .map_async(
                wgpu::MapMode::Read,
                move |r| {
                    let _ = tx.send(r);
                },
            );
        self.device.poll(wgpu::PollType::Wait)?;
        rx.recv()??;
        let data = slice.get_mapped_range().to_vec();
        let is_bgra = self.config.format == wgpu::TextureFormat::Bgra8Unorm;
        let mut rgba = Vec::with_capacity((vp.phys_w * vp.phys_h * 4) as usize);
        for row in data.chunks_exact(bpr as usize) {
            for px in row[..(vp.phys_w * 4) as usize].chunks_exact(4) {
                if is_bgra {
                    rgba.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
                } else {
                    rgba.extend_from_slice(px);
                }
            }
        }
        let mut png_bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png_bytes, vp.phys_w, vp.phys_h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header()?;
            writer.write_image_data(&rgba)?;
        }
        std::fs::write(out, png_bytes)?;
        log::info!("离屏截图 → {}", out.display());
        Ok(())
    }
    pub fn render_thumbnail_png(
        &mut self,
        draw: &FrameDraw,
        mask_tr: Option<&MaskTransitionDraw>,
        atlas: &mut GlyphAtlas,
        resources: &dyn ResourceStore,
    ) -> anyhow::Result<Vec<u8>> {
        self.render_thumbnail_png_sized(draw, mask_tr, atlas, resources, 1024, 640)
    }
    pub fn render_thumbnail_png_sized(
        &mut self,
        draw: &FrameDraw,
        mask_tr: Option<&MaskTransitionDraw>,
        atlas: &mut GlyphAtlas,
        resources: &dyn ResourceStore,
        logical_w: u32,
        logical_h: u32,
    ) -> anyhow::Result<Vec<u8>> {
        let sw = logical_w.clamp(128, 3840);
        let sh = logical_h.clamp(80, 2160);
        const TW: u32 = 128;
        const TH: u32 = 80;
        let vp = Viewport::with_logical(sw, sh, sw as f32, sh as f32);
        let size = wgpu::Extent3d {
            width: sw,
            height: sh,
            depth_or_array_layers: 1,
        };
        let texture = self
            .device
            .create_texture(
                &wgpu::TextureDescriptor {
                    label: Some("thumb"),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: self.config.format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                },
            );
        let view = texture.create_view(&Default::default());
        self.submit_to(&vp, draw, mask_tr, atlas, resources, &view);
        let padded_bpr = (sw * 4).div_ceil(256) * 256;
        let buf = self
            .device
            .create_buffer(
                &wgpu::BufferDescriptor {
                    label: Some("thumb-buf"),
                    size: (padded_bpr * sh) as u64,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                },
            );
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr),
                    rows_per_image: Some(sh),
                },
            },
            size,
        );
        self.queue.submit([enc.finish()]);
        let slice = buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice
            .map_async(
                wgpu::MapMode::Read,
                move |r| {
                    let _ = tx.send(r);
                },
            );
        self.device.poll(wgpu::PollType::Wait)?;
        rx.recv()??;
        let raw = slice.get_mapped_range().to_vec();
        let is_bgra = self.config.format == wgpu::TextureFormat::Bgra8Unorm;
        let mut rgba = vec![0u8; (TW * TH * 4) as usize];
        for ty in 0..TH {
            let sy0 = ty * sh / TH;
            let sy1 = ((ty + 1) * sh / TH).max(sy0 + 1).min(sh);
            for tx in 0..TW {
                let sx0 = tx * sw / TW;
                let sx1 = ((tx + 1) * sw / TW).max(sx0 + 1).min(sw);
                let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
                for y in sy0..sy1 {
                    let row_base = (y * padded_bpr) as usize;
                    for x in sx0..sx1 {
                        let p = row_base + (x as usize) * 4;
                        if is_bgra {
                            b += raw[p] as u32;
                            g += raw[p + 1] as u32;
                            r += raw[p + 2] as u32;
                        } else {
                            r += raw[p] as u32;
                            g += raw[p + 1] as u32;
                            b += raw[p + 2] as u32;
                        }
                        n += 1;
                    }
                }
                let n = n.max(1);
                let o = ((ty * TW + tx) as usize) * 4;
                rgba[o] = (r / n) as u8;
                rgba[o + 1] = (g / n) as u8;
                rgba[o + 2] = (b / n) as u8;
                rgba[o + 3] = 255;
            }
        }
        let mut png_bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png_bytes, TW, TH);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header()?;
            writer.write_image_data(&rgba)?;
        }
        Ok(png_bytes)
    }
    fn draw_sprites(
        &self,
        rpass: &mut wgpu::RenderPass<'_>,
        sprites: &[(std::ops::Range<usize>, String)],
    ) {
        rpass.set_pipeline(&self.sprite_pipe);
        let mut active_blend = Some(SpriteBlend::Normal);
        for (range, name) in sprites {
            if let Some(movie_key) = name.strip_prefix(crate::layer_video::LAYER_MOVIE_PREFIX) {
                if let Some(texture) = self.layer_movie_textures.get(movie_key) {
                    match &texture.kind {
                        MovieTextureKind::Nv12 { bind, .. } => {
                            rpass.set_pipeline(match texture.matrix {
                                MovieColorMatrix::Bt601Limited => &self.movie_nv12_pipe_601,
                                MovieColorMatrix::Bt709Limited => &self.movie_nv12_pipe_709,
                            });
                            rpass.set_bind_group(0, bind, &[]);
                        }
                        MovieTextureKind::Bgra8 { bind, .. }
                        | MovieTextureKind::Rgba8 { bind, .. }
                        | MovieTextureKind::External { bind, .. } => {
                            rpass.set_pipeline(&self.movie_bgra_pipe);
                            rpass.set_bind_group(0, bind, &[]);
                        }
                    }
                    rpass.draw(range.start as u32..range.end as u32, 0..1);
                    active_blend = None;
                }
                continue;
            }
            let blend = sprite_blend(name);
            if active_blend != Some(blend) {
                rpass.set_pipeline(match blend {
                    SpriteBlend::Normal => &self.sprite_pipe,
                    SpriteBlend::Screen => &self.sprite_screen_pipe,
                    SpriteBlend::Multiply => &self.sprite_multiply_pipe,
                    SpriteBlend::Additive => &self.sprite_add_pipe,
                });
                active_blend = Some(blend);
            }
            if let Some(t) = self.textures.get(name) {
                rpass.set_bind_group(0, &t.bind, &[]);
                rpass.draw(range.start as u32..range.end as u32, 0..1);
            }
        }
    }

    fn ensure_stage_target(&mut self, vp: &Viewport) {
        let size = wgpu::Extent3d {
            width: vp.phys_w,
            height: vp.phys_h,
            depth_or_array_layers: 1,
        };
        if self.stage_target.as_ref().is_some_and(|target| target.size == size) {
            return;
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("stage-fade"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("stage-fade"),
            layout: &self.tex_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
            ],
        });
        self.stage_target = Some(StageTarget { view, bind, size });
    }

    fn submit_to(
        &mut self,
        vp: &Viewport,
        draw: &FrameDraw,
        mask_tr: Option<&MaskTransitionDraw>,
        atlas: &mut GlyphAtlas,
        resources: &dyn ResourceStore,
        view: &wgpu::TextureView,
    ) {
        self.update_movie_texture(draw.movie.as_ref());
        self.update_layer_movie_textures(&draw.layer_movies);
        let mut verts: Vec<Vertex> = Vec::with_capacity(
            draw.sprites.len() * 6 + draw.glyphs.len() * 6 + draw.sprites2.len() * 6
                + draw.glyphs2.len() * 6 + usize::from(draw.movie.is_some()) * 6 + 12,
        );
        let mut sprite_ranges: Vec<(std::ops::Range<usize>, String)> = Vec::new();
        let mut base_sprite_count = 0usize;
        for (i, s) in draw.sprites.iter().enumerate() {
            let start = verts.len();
            verts.extend_from_slice(&Self::quad_verts(vp, s.rect, s.uv, s.color));
            if let Some((range, rot)) = &draw.fg_rotation {
                if range.contains(&i) {
                    rotate_about(vp, &mut verts[start..], rot.angle, rot.source, rot.target);
                }
            }
            sprite_ranges.push((start..verts.len(), s.image.clone()));
            base_sprite_count += 1;
        }
        let glyph_start = verts.len();
        let glyph_end = glyph_start + draw.glyphs.len() * 6;
        let dims = atlas.atlas_dims();
        for g in &draw.glyphs {
            let uv = [
                g.atlas[0] as f32 / dims.0 as f32,
                g.atlas[1] as f32 / dims.1 as f32,
                g.atlas[2] as f32 / dims.0 as f32,
                g.atlas[3] as f32 / dims.1 as f32,
            ];
            verts.extend_from_slice(&Self::quad_verts(vp, g.rect, uv, g.color));
        }
        let mask_range = mask_tr
            .map(|m| {
                let start = verts.len();
                verts
                    .extend_from_slice(
                        &Self::quad_verts(vp, m.rect, [0.0, 0.0, 1.0, 1.0], [1.0; 4]),
                    );
                start..verts.len()
            });
        let effect_range = if draw.effects.is_empty() {
            None
        } else {
            self.update_effect_texture(vp, &draw.effects, resources);
            let start = verts.len();
            verts
                .extend_from_slice(
                    &Self::quad_verts(
                        vp,
                        [0.0, 0.0, vp.logical_w, vp.logical_h],
                        [0.0, 0.0, 1.0, 1.0],
                        [1.0; 4],
                    ),
                );
            Some(start..verts.len())
        };
        for s in &draw.sprites2 {
            let start = verts.len();
            verts.extend_from_slice(&Self::quad_verts(vp, s.rect, s.uv, s.color));
            sprite_ranges.push((start..verts.len(), s.image.clone()));
        }
        let glyph2_start = verts.len();
        for g in &draw.glyphs2 {
            let uv = [
                g.atlas[0] as f32 / dims.0 as f32,
                g.atlas[1] as f32 / dims.1 as f32,
                g.atlas[2] as f32 / dims.0 as f32,
                g.atlas[3] as f32 / dims.1 as f32,
            ];
            verts.extend_from_slice(&Self::quad_verts(vp, g.rect, uv, g.color));
        }
        let glyph2_end = verts.len();
        let movie_range = draw
            .movie
            .as_ref()
            .map(|movie| {
                let start = verts.len();
                verts
                    .extend_from_slice(
                        &Self::quad_verts(vp, movie.rect, [0.0, 0.0, 1.0, 1.0], [1.0; 4]),
                    );
                start..verts.len()
            });
        if draw.rotation != 0.0 {
            let end = movie_range.as_ref().map_or(verts.len(), |r| r.start);
            rotate_ndc(vp, &mut verts[..end], draw.rotation);
        }
        // 震屏和旋转已经作用于舞台顶点，合成时按物理像素一对一采样。
        let composite = draw.stage_fade.as_ref().map(|fade| {
            self.ensure_stage_target(vp);
            let start = verts.len() as u32;
            let (w, h) = (vp.phys_w as f32, vp.phys_h as f32);
            verts.extend(Self::quad_verts(
                &Viewport::with_logical(vp.phys_w, vp.phys_h, w, h),
                [0.0, 0.0, w, h],
                [0.0, 0.0, 1.0, 1.0],
                [fade.progress; 4],
            ));
            (fade, start..verts.len() as u32)
        });
        let mut pinned: std::collections::HashSet<String> = sprite_ranges
            .iter()
            .map(|(_, name)| name.clone())
            .collect();
        if let Some(mask) = mask_tr {
            pinned.insert(mask.image.clone());
            pinned.insert(mask.mask.clone());
        }
        for name in &pinned {
            self.texture_clock = self.texture_clock.wrapping_add(1);
            if let Some(entry) = self.textures.get_mut(name) {
                entry.last_used = self.texture_clock;
            }
        }
        let usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST;
        let buffer = self
            .vertex_buffer
            .take()
            .filter(|b| b.size() >= (verts.len() * std::mem::size_of::<Vertex>()) as u64)
            .unwrap_or_else(|| {
                self.device
                    .create_buffer(
                        &wgpu::BufferDescriptor {
                            label: Some("verts"),
                            size: ((verts.len() + 256) * std::mem::size_of::<Vertex>())
                                as u64,
                            usage,
                            mapped_at_creation: false,
                        },
                    )
            });
        self.queue.write_buffer(&buffer, 0, bytemuck::cast_slice(&verts));
        if let Some(m) = mask_tr {
            self.queue
                .write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.progress_tex,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytemuck::cast_slice(&[m.progress.clamp(0.0, 1.0) + 1.0 / 255.0]),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(4),
                        rows_per_image: Some(1),
                    },
                    wgpu::Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                );
        }
        if let Some(m) = mask_tr {
            if !self.textures.contains_key(&m.image) {
                if let Some(img) = resources.request_image(&m.image).ready() {
                    self.ensure_texture(&m.image, &img, true);
                }
            }
            if !self.textures.contains_key(&m.mask) {
                if let Some(img) = resources.request_image(&m.mask).ready() {
                    self.ensure_texture(&m.mask, &img, false);
                }
            }
            let new_view = self.textures.get(&m.image).map(|e| e.view.clone());
            let mask_view = self.textures.get(&m.mask).map(|e| e.view.clone());
            if let (Some(nv), Some(mv)) = (new_view, mask_view) {
                self.progress_bind = Some(
                    self
                        .device
                        .create_bind_group(
                            &wgpu::BindGroupDescriptor {
                                label: Some("mask-bind"),
                                layout: &self.mask_bgl,
                                entries: &[
                                    wgpu::BindGroupEntry {
                                        binding: 0,
                                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                                    },
                                    wgpu::BindGroupEntry {
                                        binding: 1,
                                        resource: wgpu::BindingResource::TextureView(&nv),
                                    },
                                    wgpu::BindGroupEntry {
                                        binding: 2,
                                        resource: wgpu::BindingResource::TextureView(&mv),
                                    },
                                    wgpu::BindGroupEntry {
                                        binding: 3,
                                        resource: wgpu::BindingResource::TextureView(
                                            &self.progress_view,
                                        ),
                                    },
                                ],
                            },
                        ),
                );
            }
        }
        self.ensure_atlas(atlas);
        self.vertex_buffer = Some(buffer);
        let mut enc = self
            .device
            .create_command_encoder(
                &wgpu::CommandEncoderDescriptor {
                    label: Some("frame"),
                },
            );
        if let Some(fade) = &draw.stage_fade {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("stage-fade"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.stage_target.as_ref().unwrap().view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let (x, y, w, h) = vp.scissor();
            pass.set_scissor_rect(x, y, w.max(1), h.max(1));
            pass.set_vertex_buffer(0, self.vertex_buffer.as_ref().unwrap().slice(..));
            self.draw_sprites(&mut pass, &sprite_ranges[fade.layers.clone()]);
        }
        {
            let mut rpass = enc
                .begin_render_pass(
                    &wgpu::RenderPassDescriptor {
                        label: Some("main"),
                        color_attachments: &[
                            Some(wgpu::RenderPassColorAttachment {
                                view: &view,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                    store: wgpu::StoreOp::Store,
                                },
                                depth_slice: None,
                            }),
                        ],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                    },
                );
            let (sx, sy, sw, sh) = vp.scissor();
            rpass.set_scissor_rect(sx, sy, sw.max(1), sh.max(1));
            rpass.set_vertex_buffer(0, self.vertex_buffer.as_ref().unwrap().slice(..));
            let base = &sprite_ranges[..base_sprite_count];
            if let Some((fade, quad)) = composite {
                self.draw_sprites(&mut rpass, &base[..fade.layers.start]);
                rpass.set_pipeline(&self.sprite_pipe);
                rpass.set_bind_group(0, &self.stage_target.as_ref().unwrap().bind, &[]);
                rpass.draw(quad, 0..1);
                self.draw_sprites(&mut rpass, &base[fade.layers.end..]);
            } else {
                self.draw_sprites(&mut rpass, base);
            }
            if let (Some(range), Some(bind)) = (
                mask_range,
                self.progress_bind.as_ref(),
            ) {
                rpass.set_pipeline(&self.mask_pipe);
                rpass.set_bind_group(0, bind, &[]);
                rpass.draw(range.start as u32..range.end as u32, 0..1);
            }
            if let (Some(range), Some(effect)) = (
                effect_range,
                self.effect_texture.as_ref(),
            ) {
                rpass.set_pipeline(&self.sprite_pipe);
                rpass.set_bind_group(0, &effect.bind, &[]);
                rpass.draw(range.start as u32..range.end as u32, 0..1);
            }
            if !draw.glyphs.is_empty() {
                if let Some(bind) = &self.atlas_bind {
                    rpass.set_pipeline(&self.glyph_pipe);
                    rpass.set_bind_group(0, bind, &[]);
                    rpass.draw(glyph_start as u32..glyph_end as u32, 0..1);
                }
            }
            if let (Some(range), Some(movie), Some(texture)) = (
                movie_range,
                draw.movie.as_ref(),
                self.movie_texture.as_ref(),
            ) {
                match &texture.kind {
                    MovieTextureKind::Nv12 { bind, .. } => {
                        rpass
                            .set_pipeline(
                                match movie.matrix {
                                    MovieColorMatrix::Bt601Limited => &self.movie_nv12_pipe_601,
                                    MovieColorMatrix::Bt709Limited => &self.movie_nv12_pipe_709,
                                },
                            );
                        rpass.set_bind_group(0, bind, &[]);
                    }
                    MovieTextureKind::Bgra8 { bind, .. }
                    | MovieTextureKind::Rgba8 { bind, .. }
                    | MovieTextureKind::External { bind, .. } => {
                        rpass.set_pipeline(&self.movie_bgra_pipe);
                        rpass.set_bind_group(0, bind, &[]);
                    }
                }
                rpass.draw(range.start as u32..range.end as u32, 0..1);
            }
            if base_sprite_count < sprite_ranges.len() {
                let mut active_blend = None;
                for (range, name) in sprite_ranges.iter().skip(base_sprite_count) {
                    let blend = sprite_blend(name);
                    if active_blend != Some(blend) {
                        rpass.set_pipeline(match blend {
                            SpriteBlend::Normal => &self.sprite_pipe,
                            SpriteBlend::Screen => &self.sprite_screen_pipe,
                            SpriteBlend::Multiply => &self.sprite_multiply_pipe,
                            SpriteBlend::Additive => &self.sprite_add_pipe,
                        });
                        active_blend = Some(blend);
                    }
                    if let Some(t) = self.textures.get(name) {
                        rpass.set_bind_group(0, &t.bind, &[]);
                        rpass.draw(range.start as u32..range.end as u32, 0..1);
                    }
                }
            }
            if !draw.glyphs2.is_empty() {
                if let Some(bind) = &self.atlas_bind {
                    rpass.set_pipeline(&self.glyph_pipe);
                    rpass.set_bind_group(0, bind, &[]);
                    rpass.draw(glyph2_start as u32..glyph2_end as u32, 0..1);
                }
            }
        }
        self.queue.submit([enc.finish()]);
        self.trim_texture_cache(&pinned);
    }
}

#[cfg(test)]
mod blend_tests {
    use super::{sprite_blend, SpriteBlend, SpriteDraw, StageFade};

    #[test]
    fn stand_fade_groups_only_the_new_stage_and_preserves_layer_opacity() {
        let mut sprites = vec![SpriteDraw::full("old")];
        let (_, fade) = StageFade::compose(&mut sprites, 0.5, true, |sprites, opacity| {
            for (name, alpha) in [("bg", 1.0), ("stand", 1.0), ("overlay", 0.3)] {
                let mut sprite = SpriteDraw::full(name);
                sprite.color = [alpha * opacity; 4];
                sprites.push(sprite);
            }
        });
        sprites.push(SpriteDraw::full("panel"));
        let fade = fade.unwrap();
        assert_eq!(fade.layers, 1..4);
        assert_eq!(fade.progress, 0.5);
        assert_eq!(sprites[1].color, [1.0; 4]);
        assert_eq!(sprites[2].color, [1.0; 4]);
        assert_eq!(sprites[3].color, [0.3; 4]);
    }

    #[test]
    fn background_only_fade_keeps_direct_blending() {
        let (opacity, fade) = StageFade::compose(&mut Vec::new(), 0.4, false, |_, a| a);
        assert!(fade.is_none());
        assert_eq!(opacity, 0.4);
    }

    #[test]
    fn detects_blend_mode_from_resource_suffix_ignoring_case_and_fx() {
        assert_eq!(sprite_blend("filmnoise_ani_ml.png"), SpriteBlend::Multiply);
        assert_eq!(sprite_blend("robo_bg_ray_normal_ad.png"), SpriteBlend::Additive);
        assert_eq!(sprite_blend("scroll\\bg01_SC.PNG"), SpriteBlend::Screen);
        assert_eq!(sprite_blend("bg01.png"), SpriteBlend::Normal);
        assert_eq!(sprite_blend("a.png"), SpriteBlend::Normal);
        let fx = crate::image_fx::LayerFx {
            kind: crate::image_fx::LayerKind::Stand,
            sat: -10,
            val: 5,
            overlay: String::new(),
            screen: String::new(),
        };
        let decorated = crate::image_fx::decorate("filmnoise_ani_ml.png", &fx);
        assert_eq!(sprite_blend(&decorated), SpriteBlend::Multiply);
    }
}

