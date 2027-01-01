//! Grafikkarte: zeichnet den Kosmos in eigene Bilder und legt sie unter die Oberfläche.
//! Ablauf je Bild: Loch und Himmel → Sterne, Bahnen, Links → Nachleuchten → Endbild.
use eframe::egui::{PaintCallbackInfo, Rect, Shape};
use eframe::egui_wgpu::{Callback, CallbackResources, CallbackTrait, ScreenDescriptor};
use eframe::wgpu::{self, BindingType, BufferUsages, ShaderStages, TextureFormat, TextureUsages};

const HDR: TextureFormat = TextureFormat::Rgba16Float;
const GLOW: usize = 6;
pub const DUST: u32 = 900;

/// Alles, was ein Bild braucht. Zahlen in Vierergruppen, wie der Shader sie liest.
#[derive(Clone, Default)]
pub struct Frame {
    /// siehe `U` im Shader
    pub u: [[f32; 4]; 7],
    pub rings: Vec<[f32; 4]>,
    pub links: Vec<[f32; 4]>,
    pub stars: Vec<[f32; 4]>,
    /// Auflösung des Lochs im Verhältnis zum Fenster
    pub detail: f32,
}

struct Draw {
    f: Frame,
    fmt: TextureFormat,
    size: [u32; 2],
}

/// Fläche, die den Kosmos zeigt
pub fn shape(r: Rect, ppp: f32, f: Frame, fmt: TextureFormat) -> Shape {
    let s = r.size() * ppp;
    let size = [s.x.round().max(1.0) as u32, s.y.round().max(1.0) as u32];
    Shape::Callback(Callback::new_paint_callback(r, Draw { f, fmt, size }))
}

struct Pic {
    view: wgpu::TextureView,
}

struct Sized {
    size: [u32; 2],
    detail: f32,
    hole: Pic,
    stars: Pic,
    glow: Vec<Pic>,
    b_sky: wgpu::BindGroup,
    b_hole: wgpu::BindGroup,
    b_sum: wgpu::BindGroup,
    b_down: Vec<wgpu::BindGroup>,
    b_up: Vec<wgpu::BindGroup>,
    b_final: wgpu::BindGroup,
}

struct Gpu {
    fmt: TextureFormat,
    uni: wgpu::Buffer,
    b_uni: wgpu::BindGroup,
    l_pic: wgpu::BindGroupLayout,
    l_data: wgpu::BindGroupLayout,
    p_hole: wgpu::RenderPipeline,
    p_ring: wgpu::RenderPipeline,
    p_link: wgpu::RenderPipeline,
    p_star: wgpu::RenderPipeline,
    p_dust: wgpu::RenderPipeline,
    p_sum: wgpu::RenderPipeline,
    p_down: wgpu::RenderPipeline,
    p_up: wgpu::RenderPipeline,
    p_final: wgpu::RenderPipeline,
    haze: Pic,
    black: Pic,
    /// Bahnen, Links, Sterne: Puffer, Platz in Vierergruppen, Anbindung
    data: [Option<(wgpu::Buffer, usize, wgpu::BindGroup)>; 3],
    s: Option<Sized>,
}

fn bytes(v: &[[f32; 4]]) -> Vec<u8> {
    v.iter().flatten().flat_map(|x| x.to_le_bytes()).collect()
}

fn pic(d: &wgpu::Device, size: [u32; 2], label: &str) -> Pic {
    let size = [size[0].max(1), size[1].max(1)];
    let t = d.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: HDR,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    Pic { view: t.create_view(&Default::default()) }
}

/// Ein Durchgang in ein eigenes Bild. `keep`: dazurechnen statt vorher löschen
fn pass<'a>(e: &'a mut wgpu::CommandEncoder, to: &Pic, keep: bool, label: &str) -> wgpu::RenderPass<'a> {
    e.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &to.view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: if keep { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) }, store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    })
}

impl Gpu {
    fn new(d: &wgpu::Device, q: &wgpu::Queue, fmt: TextureFormat) -> Gpu {
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("kosmos"), source: wgpu::ShaderSource::Wgsl(include_str!("cosmos.wgsl").into()) });
        let entry = |binding, ty, visibility| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let layout = |label, e: &[wgpu::BindGroupLayoutEntry]| d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: e });
        let both = ShaderStages::VERTEX_FRAGMENT;
        let l_uni = layout(
            "kosmos-werte",
            &[
                entry(0, BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, both),
                entry(1, BindingType::Sampler(wgpu::SamplerBindingType::Filtering), both),
            ],
        );
        let tex = |i| entry(i, BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, ShaderStages::FRAGMENT);
        let l_pic = layout("kosmos-bilder", &[tex(0), tex(1), tex(2)]);
        let l_data = layout("kosmos-daten", &[entry(0, BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None }, ShaderStages::VERTEX)]);
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("kosmos"), bind_group_layouts: &[Some(&l_uni), Some(&l_pic), Some(&l_data)], immediate_size: 0 });
        let one = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        let add = Some(wgpu::BlendState { color: one, alpha: one });
        let pipe = |vs: &str, fs: &str, format, blend, topology| {
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })] }),
                multiview_mask: None,
                cache: None,
            })
        };
        let (tri, strip) = (wgpu::PrimitiveTopology::TriangleList, wgpu::PrimitiveTopology::TriangleStrip);
        let uni = d.create_buffer(&wgpu::BufferDescriptor { label: Some("kosmos-werte"), size: 7 * 16, usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST, mapped_at_creation: false });
        let smp = d.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("kosmos"),
            // der Himmel läuft einmal rundherum
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let b_uni = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kosmos-werte"),
            layout: &l_uni,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uni.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&smp) }],
        });
        let mut g = Gpu {
            fmt,
            p_hole: pipe("vs_full", "fs_hole", HDR, None, tri),
            p_ring: pipe("vs_ring", "fs_ring", HDR, add, strip),
            p_link: pipe("vs_link", "fs_link", HDR, add, strip),
            p_star: pipe("vs_star", "fs_star", HDR, add, strip),
            p_dust: pipe("vs_dust", "fs_dust", HDR, add, strip),
            p_sum: pipe("vs_full", "fs_sum", HDR, None, tri),
            p_down: pipe("vs_full", "fs_down", HDR, None, tri),
            p_up: pipe("vs_full", "fs_up", HDR, add, tri),
            p_final: pipe("vs_full", if fmt.is_srgb() { "fs_final_srgb" } else { "fs_final" }, fmt, None, tri),
            haze: pic(d, [2048, 1024], "milchstrasse"),
            black: pic(d, [1, 1], "schwarz"),
            uni,
            b_uni,
            l_pic,
            l_data,
            data: [None, None, None],
            s: None,
        };
        // die Milchstraße nur ein einziges Mal rechnen
        let p_haze = pipe("vs_full", "fs_haze", HDR, None, tri);
        let b = g.bind(d, &g.black, &g.black, &g.black);
        g.fill(d, 0, &[]);
        let mut e = d.create_command_encoder(&Default::default());
        drop(pass(&mut e, &g.black, false, "schwarz"));
        {
            let mut p = pass(&mut e, &g.haze, false, "milchstrasse");
            g.full(&mut p, &p_haze, &b);
        }
        q.submit([e.finish()]);
        g
    }

    fn bind(&self, d: &wgpu::Device, a: &Pic, b: &Pic, c: &Pic) -> wgpu::BindGroup {
        let e: Vec<_> = [a, b, c].iter().enumerate().map(|(i, p)| wgpu::BindGroupEntry { binding: i as u32, resource: wgpu::BindingResource::TextureView(&p.view) }).collect();
        d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("kosmos-bilder"), layout: &self.l_pic, entries: &e })
    }

    /// Sorgt für genug Platz im Puffer `i`
    fn fill(&mut self, d: &wgpu::Device, i: usize, v: &[[f32; 4]]) {
        if self.data[i].as_ref().is_none_or(|x| x.1 < v.len()) {
            let n = v.len().max(64).next_power_of_two();
            let b = d.create_buffer(&wgpu::BufferDescriptor { label: Some("kosmos-daten"), size: n as u64 * 16, usage: BufferUsages::STORAGE | BufferUsages::COPY_DST, mapped_at_creation: false });
            let g = d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("kosmos-daten"), layout: &self.l_data, entries: &[wgpu::BindGroupEntry { binding: 0, resource: b.as_entire_binding() }] });
            self.data[i] = Some((b, n, g));
        }
    }

    fn full(&self, p: &mut wgpu::RenderPass<'_>, pipe: &wgpu::RenderPipeline, pics: &wgpu::BindGroup) {
        p.set_pipeline(pipe);
        p.set_bind_group(0, &self.b_uni, &[]);
        p.set_bind_group(1, pics, &[]);
        p.set_bind_group(2, &self.data[0].as_ref().unwrap().2, &[]);
        p.draw(0..3, 0..1);
    }

    fn resize(&mut self, d: &wgpu::Device, size: [u32; 2], detail: f32) {
        if self.s.as_ref().is_some_and(|s| s.size == size && s.detail == detail) {
            return;
        }
        let of = |k: f32| [(size[0] as f32 * k).ceil() as u32, (size[1] as f32 * k).ceil() as u32];
        let (hole, stars) = (pic(d, of(detail), "loch"), pic(d, size, "sterne"));
        let glow: Vec<Pic> = (0..GLOW).map(|i| pic(d, of(0.5f32.powi(i as i32 + 1)), "nachleuchten")).collect();
        let k = &self.black;
        self.s = Some(Sized {
            b_sky: self.bind(d, &self.haze, k, k),
            b_hole: self.bind(d, &hole, k, k),
            b_sum: self.bind(d, &hole, &stars, k),
            b_down: (1..GLOW).map(|i| self.bind(d, &glow[i - 1], k, k)).collect(),
            b_up: (1..GLOW).map(|i| self.bind(d, &glow[i], k, k)).collect(),
            b_final: self.bind(d, &hole, &stars, &glow[0]),
            size,
            detail,
            hole,
            stars,
            glow,
        });
    }

    fn frame(&mut self, d: &wgpu::Device, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, f: &Frame, size: [u32; 2]) {
        self.resize(d, size, f.detail);
        q.write_buffer(&self.uni, 0, &bytes(&f.u));
        for (i, v) in [&f.rings, &f.links, &f.stars].into_iter().enumerate() {
            self.fill(d, i, v);
            if !v.is_empty() {
                q.write_buffer(&self.data[i].as_ref().unwrap().0, 0, &bytes(v));
            }
        }
        let s = self.s.as_ref().unwrap();
        self.full(&mut pass(e, &s.hole, false, "loch"), &self.p_hole, &s.b_sky);
        {
            let mut p = pass(e, &s.stars, false, "sterne");
            p.set_bind_group(0, &self.b_uni, &[]);
            p.set_bind_group(1, &s.b_hole, &[]);
            let n = |v: &Vec<[f32; 4]>, k: usize| (v.len() / k) as u32;
            for (pipe, i, verts, count) in [(&self.p_dust, 0, 4, DUST), (&self.p_ring, 0, 402, n(&f.rings, 2)), (&self.p_link, 1, 66, n(&f.links, 5)), (&self.p_star, 2, 4, n(&f.stars, 3))] {
                if count > 0 {
                    p.set_pipeline(pipe);
                    p.set_bind_group(2, &self.data[i].as_ref().unwrap().2, &[]);
                    p.draw(0..verts, 0..count);
                }
            }
        }
        self.full(&mut pass(e, &s.glow[0], false, "summe"), &self.p_sum, &s.b_sum);
        for i in 1..GLOW {
            self.full(&mut pass(e, &s.glow[i], false, "kleiner"), &self.p_down, &s.b_down[i - 1]);
        }
        for i in (1..GLOW).rev() {
            self.full(&mut pass(e, &s.glow[i - 1], true, "weicher"), &self.p_up, &s.b_up[i - 1]);
        }
    }
}

impl CallbackTrait for Draw {
    fn prepare(&self, d: &wgpu::Device, q: &wgpu::Queue, _: &ScreenDescriptor, e: &mut wgpu::CommandEncoder, r: &mut CallbackResources) -> Vec<wgpu::CommandBuffer> {
        if r.get::<Gpu>().is_none_or(|g| g.fmt != self.fmt) {
            r.insert(Gpu::new(d, q, self.fmt));
        }
        // größer als die Karte erlaubt wird nie nötig, soll aber auch nicht abstürzen
        let max = d.limits().max_texture_dimension_2d;
        r.get_mut::<Gpu>().unwrap().frame(d, q, e, &self.f, self.size.map(|x| x.min(max)));
        vec![]
    }
    fn paint(&self, info: PaintCallbackInfo, p: &mut wgpu::RenderPass<'static>, r: &CallbackResources) {
        let Some(g) = r.get::<Gpu>() else { return };
        let v = info.viewport_in_pixels();
        p.set_viewport(v.left_px as f32, v.top_px as f32, v.width_px as f32, v.height_px as f32, 0.0, 1.0);
        g.full(p, &g.p_final, &g.s.as_ref().unwrap().b_final);
    }
}
