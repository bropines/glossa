//! Direct3D 11 mesh painter. One pipeline and texture atlas serve all viewports.
//! UNORM views keep egui's premultiplied colours in gamma space during blending.

use std::collections::HashMap;
use std::mem::{offset_of, size_of};

use egui::epaint::{Primitive, Vertex};
use egui::{TextureFilter, TextureId, TextureOptions, TextureWrapMode};
use windows::core::{s, Error, Result, PCSTR};
use windows::Win32::Foundation::{E_INVALIDARG, RECT};
use windows::Win32::Graphics::Direct3D::{Fxc::D3DCompile, *};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;

// Keep the shaders within the instruction and interpolator limits of level 9_1.
const SHADERS: &str = r"
struct Interpolated {
    float4 position : SV_Position;
    float2 uv : TEXCOORD0;
    float4 colour : TEXCOORD1;
};
Interpolated vertex(float2 pos : POSITION, float2 uv : TEXCOORD, float4 colour : COLOR) {
    Interpolated v;
    v.position = float4(pos, 0.0, 1.0);
    v.uv = uv;
    v.colour = colour;
    return v;
}
Texture2D atlas : register(t0);
SamplerState filtering : register(s0);
float4 pixel(Interpolated v) : SV_Target {
    return v.colour * atlas.Sample(filtering, v.uv);
}
";

fn compile(entry: PCSTR, profile: PCSTR) -> Result<Vec<u8>> {
    let mut blob = None;
    // SAFETY: the source has the indicated length, both names are static C
    // strings and we copy the bytecode before releasing the owning blob.
    unsafe {
        D3DCompile(
            SHADERS.as_ptr().cast(),
            SHADERS.len(),
            PCSTR::null(),
            None,
            None,
            entry,
            profile,
            0,
            0,
            &mut blob,
            None,
        )?;
        let blob = blob.unwrap();
        Ok(std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()).to_vec())
    }
}

struct Texture {
    image: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    sampler: ID3D11SamplerState,
    size: [u32; 2],
}

pub(super) struct Painter {
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
    layout: ID3D11InputLayout,
    raster: ID3D11RasterizerState,
    blend: ID3D11BlendState,
    buffer: ID3D11Buffer,
    samplers: HashMap<TextureOptions, ID3D11SamplerState>,
    textures: HashMap<TextureId, Texture>,
}

// Keep even a large page of text within the legacy vertex and primitive
// limits. A batch always ends at a triangle boundary.
const BATCH: usize = 12 * 1024;

fn shader_profiles(level: D3D_FEATURE_LEVEL) -> (PCSTR, PCSTR) {
    if level.0 >= D3D_FEATURE_LEVEL_10_0.0 {
        (s!("vs_4_0"), s!("ps_4_0"))
    } else if level == D3D_FEATURE_LEVEL_9_3 {
        (s!("vs_4_0_level_9_3"), s!("ps_4_0_level_9_3"))
    } else {
        (s!("vs_4_0_level_9_1"), s!("ps_4_0_level_9_1"))
    }
}

impl Painter {
    pub fn new(device: &ID3D11Device) -> Result<Self> {
        // SAFETY: all descriptors, bytecode and out-pointers live through
        // their creation calls. The layout uses egui's repr(C) vertex.
        unsafe {
            let (vs, ps) = shader_profiles(device.GetFeatureLevel());
            let vs = compile(s!("vertex"), vs)?;
            let ps = compile(s!("pixel"), ps)?;
            let (mut vertex, mut pixel, mut layout) = (None, None, None);
            device.CreateVertexShader(&vs, None, Some(&mut vertex))?;
            device.CreatePixelShader(&ps, None, Some(&mut pixel))?;
            let element = |name, format, offset| D3D11_INPUT_ELEMENT_DESC {
                SemanticName: name,
                Format: format,
                AlignedByteOffset: offset as u32,
                ..Default::default()
            };
            let elements = [
                element(s!("POSITION"), DXGI_FORMAT_R32G32_FLOAT, offset_of!(Vertex, pos)),
                element(s!("TEXCOORD"), DXGI_FORMAT_R32G32_FLOAT, offset_of!(Vertex, uv)),
                element(s!("COLOR"), DXGI_FORMAT_R8G8B8A8_UNORM, offset_of!(Vertex, color)),
            ];
            device.CreateInputLayout(&elements, &vs, Some(&mut layout))?;
            let mut raster = None;
            device.CreateRasterizerState(
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    ScissorEnable: true.into(),
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                Some(&mut raster),
            )?;
            let mut blend = None;
            let target = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            device.CreateBlendState(
                &D3D11_BLEND_DESC { RenderTarget: [target; 8], ..Default::default() },
                Some(&mut blend),
            )?;
            let mut buffer = None;
            device.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: (BATCH * size_of::<Vertex>()) as u32,
                    Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                    CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut buffer),
            )?;
            Ok(Self {
                vertex: vertex.unwrap(),
                pixel: pixel.unwrap(),
                layout: layout.unwrap(),
                raster: raster.unwrap(),
                blend: blend.unwrap(),
                buffer: buffer.unwrap(),
                samplers: HashMap::new(),
                textures: HashMap::new(),
            })
        }
    }

    fn sampler(&mut self, device: &ID3D11Device, options: TextureOptions) -> Result<ID3D11SamplerState> {
        if let Some(s) = self.samplers.get(&options) {
            return Ok(s.clone());
        }
        let address = match options.wrap_mode {
            TextureWrapMode::ClampToEdge => D3D11_TEXTURE_ADDRESS_CLAMP,
            TextureWrapMode::Repeat => D3D11_TEXTURE_ADDRESS_WRAP,
            TextureWrapMode::MirroredRepeat => D3D11_TEXTURE_ADDRESS_MIRROR,
        };
        use TextureFilter::{Linear, Nearest};
        let filter = match (options.minification, options.magnification) {
            (Linear, Linear) => D3D11_FILTER_MIN_MAG_LINEAR_MIP_POINT,
            (Nearest, Nearest) => D3D11_FILTER_MIN_MAG_MIP_POINT,
            (Linear, Nearest) => D3D11_FILTER_MIN_LINEAR_MAG_MIP_POINT,
            (Nearest, Linear) => D3D11_FILTER_MIN_POINT_MAG_LINEAR_MIP_POINT,
        };
        let desc = D3D11_SAMPLER_DESC {
            Filter: filter,
            AddressU: address,
            AddressV: address,
            AddressW: address,
            ComparisonFunc: D3D11_COMPARISON_NEVER,
            MaxAnisotropy: 1,
            ..Default::default()
        };
        let mut sampler = None;
        // SAFETY: both pointers are valid through the call.
        unsafe {
            device.CreateSamplerState(&desc, Some(&mut sampler))?;
        }
        let sampler = sampler.unwrap();
        self.samplers.insert(options, sampler.clone());
        Ok(sampler)
    }

    fn upload(
        &mut self,
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        id: TextureId,
        delta: &egui::epaint::ImageDelta,
    ) -> Result<()> {
        let egui::ImageData::Color(image) = &delta.image;
        let [w, h] = image.size;
        if w == 0 || h == 0 || w > 16384 || h > 16384 || image.pixels.len() != w * h {
            return Err(Error::from(E_INVALIDARG));
        }
        let (w, h) = (w as u32, h as u32);
        let sampler = self.sampler(device, delta.options)?;
        let data =
            D3D11_SUBRESOURCE_DATA { pSysMem: image.pixels.as_ptr().cast(), SysMemPitch: w * 4, SysMemSlicePitch: 0 };
        // SAFETY: Color32 is four RGBA bytes, with w*h pixels verified
        // above. Both upload calls copy the data before returning.
        unsafe {
            if let Some([x, y]) = delta.pos {
                let Some(texture) = self.textures.get_mut(&id) else { return Err(Error::from(E_INVALIDARG)) };
                if x.saturating_add(w as usize) > texture.size[0] as usize
                    || y.saturating_add(h as usize) > texture.size[1] as usize
                {
                    return Err(Error::from(E_INVALIDARG));
                }
                texture.sampler = sampler;
                let region = D3D11_BOX {
                    left: x as u32,
                    top: y as u32,
                    right: x as u32 + w,
                    bottom: y as u32 + h,
                    front: 0,
                    back: 1,
                };
                context.UpdateSubresource(&texture.image, 0, Some(&region), data.pSysMem, data.SysMemPitch, 0);
            } else {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: w,
                    Height: h,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    ..Default::default()
                };
                let (mut image, mut view) = (None, None);
                device.CreateTexture2D(&desc, Some(&data), Some(&mut image))?;
                let image = image.unwrap();
                device.CreateShaderResourceView(&image, None, Some(&mut view))?;
                self.textures.insert(id, Texture { image, view: view.unwrap(), sampler, size: [w, h] });
            }
        }
        Ok(())
    }

    pub fn draw(
        &mut self,
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        size: [u32; 2],
        ppp: f32,
        meshes: &[egui::ClippedPrimitive],
        textures: &egui::TexturesDelta,
    ) -> Result<()> {
        for (id, updates) in &textures.set {
            for delta in updates {
                self.upload(device, context, *id, delta)?;
            }
        }
        if !size.contains(&0) && !meshes.is_empty() {
            self.paint(context, size, ppp, meshes)?;
        }
        for id in &textures.free {
            self.textures.remove(id);
        }
        Ok(())
    }

    fn paint(
        &self,
        ctx: &ID3D11DeviceContext,
        [width, height]: [u32; 2],
        ppp: f32,
        meshes: &[egui::ClippedPrimitive],
    ) -> Result<()> {
        let (w, h) = (width as f32, height as f32);
        let (sx, sy) = (2.0 * ppp / w, 2.0 * ppp / h);
        // SAFETY: this painter owns all bound resources. D3D retains its own
        // references and copies viewport, stride, offset and scissor values.
        unsafe {
            ctx.IASetInputLayout(&self.layout);
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.IASetVertexBuffers(
                0,
                1,
                Some(&Some(self.buffer.clone())),
                Some(&(size_of::<Vertex>() as u32)),
                Some(&0),
            );
            ctx.VSSetShader(&self.vertex, None);
            ctx.PSSetShader(&self.pixel, None);
            ctx.OMSetBlendState(&self.blend, None, u32::MAX);
            ctx.RSSetState(&self.raster);
            ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w, Height: h, MaxDepth: 1.0, ..Default::default() }]));
            let mut used = BATCH;
            for primitive in meshes {
                let Primitive::Mesh(mesh) = &primitive.primitive else { continue };
                let Some(texture) = self.textures.get(&mesh.texture_id) else { continue };
                let clip = primitive.clip_rect;
                let pixel = |v: f32, max: f32| (v * ppp).round().clamp(0.0, max) as i32;
                let rect = RECT {
                    left: pixel(clip.min.x, w),
                    top: pixel(clip.min.y, h),
                    right: pixel(clip.max.x, w),
                    bottom: pixel(clip.max.y, h),
                };
                if rect.left >= rect.right || rect.top >= rect.bottom || !mesh.is_valid() {
                    continue;
                }
                ctx.RSSetScissorRects(Some(&[rect]));
                ctx.PSSetShaderResources(0, Some(&[Some(texture.view.clone())]));
                ctx.PSSetSamplers(0, Some(&[Some(texture.sampler.clone())]));
                // Expanding triangles avoids 32-bit index buffers on level
                // 9_1. Each mapping holds BATCH vertices. Never read from
                // write-combined memory or hold the mapping across a draw.
                for indices in mesh.indices.chunks(BATCH) {
                    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                    // A discard costs a whole new buffer while older draws
                    // are in flight. Fill its unused tail first.
                    let mode = if used + indices.len() > BATCH {
                        used = 0;
                        D3D11_MAP_WRITE_DISCARD
                    } else {
                        D3D11_MAP_WRITE_NO_OVERWRITE
                    };
                    ctx.Map(&self.buffer, 0, mode, 0, Some(&mut mapped))?;
                    let dest = mapped.pData.cast::<Vertex>().add(used);
                    for (i, &index) in indices.iter().enumerate() {
                        let mut v = mesh.vertices[index as usize];
                        v.pos = egui::pos2(v.pos.x * sx - 1.0, 1.0 - v.pos.y * sy);
                        dest.add(i).write(v);
                    }
                    ctx.Unmap(&self.buffer, 0);
                    ctx.Draw(indices.len() as u32, used as u32);
                    used += indices.len();
                }
            }
            ctx.PSSetShaderResources(0, Some(&[None]));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_stages_compile_for_every_shader_profile() {
        for level in [D3D_FEATURE_LEVEL_9_1, D3D_FEATURE_LEVEL_9_3, D3D_FEATURE_LEVEL_10_0] {
            let (vs, ps) = shader_profiles(level);
            assert!(!compile(s!("vertex"), vs).unwrap().is_empty());
            assert!(!compile(s!("pixel"), ps).unwrap().is_empty());
        }
    }
}
