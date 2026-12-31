use crate::canvas::gpu::{
    CanvasUniforms, CompactCurveInstance, ConicInstance, LineVertex, PointInstance,
    PreparedDrawData,
};
use crate::scene::style::CanvasColors;
use eframe::egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor};
use egui::PaintCallbackInfo;
use wgpu::util::DeviceExt;

struct DynamicGpuBuffer {
    buffer: wgpu::Buffer,
    capacity_bytes: u64,
    usage: wgpu::BufferUsages,
    label: &'static str,
}

impl DynamicGpuBuffer {
    fn new(
        device: &wgpu::Device,
        label: &'static str,
        usage: wgpu::BufferUsages,
        init_bytes: u64,
    ) -> Self {
        let cap = init_bytes.max(64);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: cap,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            buffer,
            capacity_bytes: cap,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            label,
        }
    }

    fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let needed = bytes.len() as u64;
        if needed > self.capacity_bytes {
            let new_cap = needed.next_power_of_two();
            self.buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                size: new_cap,
                usage: self.usage,
                mapped_at_creation: false,
            });
            self.capacity_bytes = new_cap;
        }
        queue.write_buffer(&self.buffer, 0, bytes);
    }
}

pub struct CanvasGpuResources {
    uniform_buffer: wgpu::Buffer,
    uniform_bind_group: wgpu::BindGroup,
    _ink_noise_texture: wgpu::Texture,
    _ink_noise_view: wgpu::TextureView,
    _ink_noise_sampler: wgpu::Sampler,

    grid_pipeline: wgpu::RenderPipeline,
    line_pipeline: wgpu::RenderPipeline,
    conic_pipeline: wgpu::RenderPipeline,
    compact_bg_pipeline: wgpu::RenderPipeline,
    compact_curve_pipeline: wgpu::RenderPipeline,
    point_pipeline: wgpu::RenderPipeline,

    line_vbo: DynamicGpuBuffer,
    conic_ibo: DynamicGpuBuffer,
    compact_curve_ibo: DynamicGpuBuffer,
    point_ibo: DynamicGpuBuffer,

    is_compact: bool,
    show_grid: bool,
    show_horizon: bool,
    line_vertex_count: u32,
    axis_vertex_count: u32,
    conic_instance_count: u32,
    compact_axis_count: u32,
    compact_curve_instance_count: u32,
    point_instance_count: u32,
}

impl CanvasGpuResources {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_format: wgpu::TextureFormat,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gmk3_canvas_shaders"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders.wgsl").into()),
        });

        let init_uniforms = CanvasUniforms {
            viewport_px: [800.0, 600.0],
            grid_mode: 2,
            minor_line_px: 1.0,
            grid_inv_col0: [1.0, 0.0, 0.0, 0.0],
            grid_inv_col1: [0.0, 1.0, 0.0, 0.0],
            grid_inv_col2: [0.0, 0.0, 1.0, 0.0],
            grid_minor_color: CanvasColors::DARK.grid_minor,
            grid_major_color: CanvasColors::DARK.grid_major,
            major_line_px: 1.15,
            major_every: 5.0,
            show_horizon: 0,
            horizon_line_px: 0.8,
            horizon_glow_px: 16.0,
            view_kind: 0,
            _pad_compact: 0,
            compact_radius_grid: 1.0,
            horizon_abc: [0.0, 0.0, 1.0, 0.0],
            horizon_color: CanvasColors::DARK.horizon,
            compact_e1: [1.0, 0.0, 0.0, 1.0],
            compact_e2: [0.0, 1.0, 0.0, 1.0],
            compact_normal: [0.0, 0.0, -1.0, 0.0],
            compact_grid_shift: [0.0; 4],
            compact_old_inf_color: CanvasColors::DARK.horizon,
            compact_outer_bg: [
                CanvasColors::DARK.background[0],
                CanvasColors::DARK.background[1],
                CanvasColors::DARK.background[2],
                1.0,
            ],
            line_style: 1,
            pixels_per_point: 1.0,
            ink_freq: 1.0,
            _pad_style: 0.0,
            compact_world: [0.0; 4],
            world_inv_col0: [1.0, 0.0, 0.0, 0.0],
            world_inv_col1: [0.0, 1.0, 0.0, 0.0],
            world_inv_col2: [0.0, 0.0, 1.0, 0.0],
        };
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("gmk3_canvas_uniforms"),
            contents: bytemuck::bytes_of(&init_uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gmk3_canvas_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        // 内置油墨噪声 LUT：512×512 RG8，重复采样 + 双线性过滤。
        let ink_noise_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("gmk3_ink_noise_lut"),
            size: wgpu::Extent3d {
                width: crate::canvas::ink::NOISE_TEX_SIZE,
                height: crate::canvas::ink::NOISE_TEX_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let ink_noise_data = crate::canvas::ink::noise_texture_rg8();
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &ink_noise_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &ink_noise_data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(crate::canvas::ink::NOISE_TEX_SIZE * 2),
                rows_per_image: Some(crate::canvas::ink::NOISE_TEX_SIZE),
            },
            wgpu::Extent3d {
                width: crate::canvas::ink::NOISE_TEX_SIZE,
                height: crate::canvas::ink::NOISE_TEX_SIZE,
                depth_or_array_layers: 1,
            },
        );
        let ink_noise_view = ink_noise_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let ink_noise_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("gmk3_ink_noise_sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let uniform_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gmk3_canvas_bg"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&ink_noise_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&ink_noise_sampler),
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("gmk3_canvas_pipeline_layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let color_target = Some(wgpu::ColorTargetState {
            format: target_format,
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        });

        let grid_pipeline = create_pipeline(
            device,
            "gmk3_grid_pipeline",
            &pipeline_layout,
            &shader,
            "vs_grid",
            "fs_grid",
            &[],
            color_target.clone(),
        );

        let line_pipeline = create_pipeline(
            device,
            "gmk3_line_pipeline",
            &pipeline_layout,
            &shader,
            "vs_line",
            "fs_line",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<LineVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32,
                        offset: 8,
                        shader_location: 1,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32,
                        offset: 12,
                        shader_location: 2,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 16,
                        shader_location: 3,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32,
                        offset: 32,
                        shader_location: 4,
                    },
                ],
            })],
            color_target.clone(),
        );

        let conic_pipeline = create_pipeline(
            device,
            "gmk3_conic_pipeline",
            &pipeline_layout,
            &shader,
            "vs_conic",
            "fs_conic",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<ConicInstance>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 12,
                        shader_location: 1,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32,
                        offset: 24,
                        shader_location: 2,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 28,
                        shader_location: 3,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32,
                        offset: 44,
                        shader_location: 4,
                    },
                ],
            })],
            color_target.clone(),
        );

        let compact_bg_pipeline = create_pipeline(
            device,
            "gmk3_compact_bg_pipeline",
            &pipeline_layout,
            &shader,
            "vs_grid",
            "fs_compact_bg",
            &[],
            color_target.clone(),
        );

        let compact_curve_pipeline = create_pipeline(
            device,
            "gmk3_compact_curve_pipeline",
            &pipeline_layout,
            &shader,
            "vs_compact_curve",
            "fs_compact_curve",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<CompactCurveInstance>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 12,
                        shader_location: 1,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 24,
                        shader_location: 2,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32,
                        offset: 36,
                        shader_location: 3,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 40,
                        shader_location: 4,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32,
                        offset: 56,
                        shader_location: 5,
                    },
                ],
            })],
            color_target.clone(),
        );

        let point_pipeline = create_pipeline(
            device,
            "gmk3_point_pipeline",
            &pipeline_layout,
            &shader,
            "vs_point",
            "fs_point",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<PointInstance>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32,
                        offset: 8,
                        shader_location: 1,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 12,
                        shader_location: 2,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Uint32,
                        offset: 28,
                        shader_location: 3,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Uint32,
                        offset: 32,
                        shader_location: 4,
                    },
                ],
            })],
            color_target,
        );

        Self {
            uniform_buffer,
            uniform_bind_group,
            _ink_noise_texture: ink_noise_texture,
            _ink_noise_view: ink_noise_view,
            _ink_noise_sampler: ink_noise_sampler,
            grid_pipeline,
            line_pipeline,
            conic_pipeline,
            compact_bg_pipeline,
            compact_curve_pipeline,
            point_pipeline,
            line_vbo: DynamicGpuBuffer::new(
                device,
                "gmk3_line_vbo",
                wgpu::BufferUsages::VERTEX,
                4096,
            ),
            conic_ibo: DynamicGpuBuffer::new(
                device,
                "gmk3_conic_ibo",
                wgpu::BufferUsages::VERTEX,
                1024,
            ),
            compact_curve_ibo: DynamicGpuBuffer::new(
                device,
                "gmk3_compact_curve_ibo",
                wgpu::BufferUsages::VERTEX,
                2048,
            ),
            point_ibo: DynamicGpuBuffer::new(
                device,
                "gmk3_point_ibo",
                wgpu::BufferUsages::VERTEX,
                1024,
            ),
            is_compact: false,
            show_grid: true,
            show_horizon: false,
            line_vertex_count: 0,
            axis_vertex_count: 0,
            conic_instance_count: 0,
            compact_axis_count: 0,
            compact_curve_instance_count: 0,
            point_instance_count: 0,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn create_pipeline(
    device: &wgpu::Device,
    label: &'static str,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vs_entry: &'static str,
    fs_entry: &'static str,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
    color_target: Option<wgpu::ColorTargetState>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vs_entry),
            buffers,
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fs_entry),
            targets: &[color_target],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            polygon_mode: wgpu::PolygonMode::Fill,
            unclipped_depth: false,
            conservative: false,
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

pub struct CanvasCallback {
    pub data: PreparedDrawData,
}

impl CanvasGpuResources {
    /// 上传一帧几何数据（供 egui 回调与离屏导出共用）。
    pub(crate) fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        data: &PreparedDrawData,
    ) {
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&data.uniforms));

        self.is_compact = data.uniforms.view_kind == 1;
        self.show_grid = data.uniforms.grid_mode != 0;
        self.show_horizon = data.uniforms.show_horizon != 0;
        self.line_vertex_count = data.line_vertices.len() as u32;
        self.axis_vertex_count = data.axis_vertex_count as u32;
        self.line_vbo
            .write(device, queue, bytemuck::cast_slice(&data.line_vertices));

        self.conic_instance_count = data.conic_instances.len() as u32;
        self.conic_ibo
            .write(device, queue, bytemuck::cast_slice(&data.conic_instances));

        self.compact_axis_count = data.compact_axis_count as u32;
        self.compact_curve_instance_count = data.compact_curve_instances.len() as u32;
        self.compact_curve_ibo.write(
            device,
            queue,
            bytemuck::cast_slice(&data.compact_curve_instances),
        );

        self.point_instance_count = data.point_instances.len() as u32;
        self.point_ibo
            .write(device, queue, bytemuck::cast_slice(&data.point_instances));
    }

    /// 在当前 render pass 中绘制已上传的一帧几何。
    pub(crate) fn draw(&self, render_pass: &mut wgpu::RenderPass<'_>) {
        if self.is_compact {
            // 0. 压缩视图圆盘底图（外部遮罩 + 逆映射网格 + 旧无穷远线 + 圆盘边界）
            render_pass.set_pipeline(&self.compact_bg_pipeline);
            render_pass.set_bind_group(0, &self.uniform_bind_group, &[]);
            render_pass.draw(0..6, 0..1);

            // 1. 坐标轴 + 圆锥曲线 + 用户直线（同管线实例化，按提交顺序绘制）
            if self.compact_curve_instance_count > 0 {
                render_pass.set_pipeline(&self.compact_curve_pipeline);
                render_pass.set_bind_group(0, &self.uniform_bind_group, &[]);
                render_pass.set_vertex_buffer(0, self.compact_curve_ibo.buffer.slice(..));
                render_pass.draw(0..6, 0..self.compact_curve_instance_count);
            }

            // 1.5 紧致视图中的复合对象配对指示线（投影到 NDC 的屏幕空间线段）
            if self.line_vertex_count > 0 {
                render_pass.set_pipeline(&self.line_pipeline);
                render_pass.set_bind_group(0, &self.uniform_bind_group, &[]);
                render_pass.set_vertex_buffer(0, self.line_vbo.buffer.slice(..));
                render_pass.draw(0..self.line_vertex_count, 0..1);
            }
        } else {
            // 0. 底图层：无限射影网格 + 灭线光晕（O(1) 全屏着色器）
            if self.show_grid || self.show_horizon {
                render_pass.set_pipeline(&self.grid_pipeline);
                render_pass.set_bind_group(0, &self.uniform_bind_group, &[]);
                render_pass.draw(0..6, 0..1);
            }

            // 1. 世界坐标轴
            if self.axis_vertex_count > 0 {
                render_pass.set_pipeline(&self.line_pipeline);
                render_pass.set_bind_group(0, &self.uniform_bind_group, &[]);
                render_pass.set_vertex_buffer(0, self.line_vbo.buffer.slice(..));
                render_pass.draw(0..self.axis_vertex_count, 0..1);
            }

            // 2. 圆锥曲线
            if self.conic_instance_count > 0 {
                render_pass.set_pipeline(&self.conic_pipeline);
                render_pass.set_bind_group(0, &self.uniform_bind_group, &[]);
                render_pass.set_vertex_buffer(0, self.conic_ibo.buffer.slice(..));
                render_pass.draw(0..6, 0..self.conic_instance_count);
            }

            // 3. 用户直线
            if self.line_vertex_count > self.axis_vertex_count {
                render_pass.set_pipeline(&self.line_pipeline);
                render_pass.set_bind_group(0, &self.uniform_bind_group, &[]);
                render_pass.set_vertex_buffer(0, self.line_vbo.buffer.slice(..));
                render_pass.draw(self.axis_vertex_count..self.line_vertex_count, 0..1);
            }
        }

        // 4. 点与骈点（两种视图共用）
        if self.point_instance_count > 0 {
            render_pass.set_pipeline(&self.point_pipeline);
            render_pass.set_bind_group(0, &self.uniform_bind_group, &[]);
            render_pass.set_vertex_buffer(0, self.point_ibo.buffer.slice(..));
            render_pass.draw(0..6, 0..self.point_instance_count);
        }
    }
}

impl CallbackTrait for CanvasCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(res) = callback_resources.get_mut::<CanvasGpuResources>() {
            res.upload(device, queue, &self.data);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &CallbackResources,
    ) {
        if let Some(res) = callback_resources.get::<CanvasGpuResources>() {
            res.draw(render_pass);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    /// 用 naga 在编译期校验着色器（设备上才会暴露的校验错误提前在这里报出来），
    /// 并把 WGSL 的 `CanvasUniforms` 结构大小与 Rust 侧逐一比对，
    /// 防止 vec3 对齐（16）/ padding 等跨语言布局错位。
    /// Chrome/WebGPU 的 Tint 要求导数内置函数只能出现在 uniform control flow；
    /// 油墨 LOD 已改为解析像素足迹，禁止在条件分支/`discard` 后重新引入导数函数。
    #[test]
    fn shaders_do_not_use_derivative_builtins() {
        let source = include_str!("shaders.wgsl");
        for builtin in ["fwidth(", "dpdx(", "dpdy("] {
            assert!(
                !source.contains(builtin),
                "WGSL 中不应使用 {builtin}（Chrome Tint 的 uniformity 校验会拒绝）"
            );
        }
    }

    #[test]
    fn shaders_wgsl_validates() {
        let source = include_str!("shaders.wgsl");
        let module = wgpu::naga::front::wgsl::parse_str(source).expect("WGSL 解析失败");
        let mut validator = wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        );
        validator
            .validate(&module)
            .expect("WGSL 校验失败（顶点/片元 I/O 不匹配等）");

        // 跨语言布局一致性：WGSL 结构大小必须等于 Rust 结构大小
        let mut layouter = wgpu::naga::proc::Layouter::default();
        layouter
            .update(wgpu::naga::proc::GlobalCtx {
                types: &module.types,
                constants: &module.constants,
                overrides: &module.overrides,
                global_expressions: &module.global_expressions,
            })
            .expect("WGSL 布局计算失败");
        let (handle, ty) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("CanvasUniforms"))
            .expect("应存在 CanvasUniforms 结构");
        assert!(matches!(ty.inner, wgpu::naga::TypeInner::Struct { .. }));
        assert_eq!(
            layouter[handle].size as usize,
            size_of::<CanvasUniforms>(),
            "WGSL 与 Rust 的 CanvasUniforms 结构大小不一致（检查 vec3 对齐 / padding）"
        );
    }
}
