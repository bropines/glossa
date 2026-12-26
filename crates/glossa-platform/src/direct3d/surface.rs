//! One DXGI flip chain per egui viewport. Only transparent windows need
//! a DirectComposition visual. Their HWND must have WS_EX_NOREDIRECTIONBITMAP.

use windows::core::{Interface, Result};
use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, HWND};
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Device, ID3D11DeviceContext, ID3D11RenderTargetView, ID3D11Texture2D, D3D11_CPU_ACCESS_READ,
    D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_READ, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::DirectComposition::{DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_IGNORE, DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIFactory2, IDXGISwapChain1, DXGI_MWA_NO_ALT_ENTER, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};

const SAMPLE: DXGI_SAMPLE_DESC = DXGI_SAMPLE_DESC { Count: 1, Quality: 0 };

pub(super) struct Surface {
    // Keep the visual tree attached until the window drops its surface.
    _composition: Option<(IDCompositionTarget, IDCompositionDevice)>,
    view: Option<ID3D11RenderTargetView>,
    chain: IDXGISwapChain1,
    size: [u32; 2],
}

impl Surface {
    pub fn new(device: &ID3D11Device, hwnd: isize, size: [u32; 2], transparent: bool) -> Result<Self> {
        let hwnd = HWND(hwnd as *mut _);
        // A hidden viewport can start at zero size. Composition chains
        // require explicit, nonzero dimensions even before their first frame.
        let size = size.map(|n| n.max(1));
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: size[0],
            Height: size[1],
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: SAMPLE,
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: if transparent { DXGI_ALPHA_MODE_PREMULTIPLIED } else { DXGI_ALPHA_MODE_IGNORE },
            ..Default::default()
        };
        // SAFETY: the viewport owns the HWND on this thread. All interfaces
        // come from the same device and the descriptor lives through creation.
        unsafe {
            let dxgi: IDXGIDevice = device.cast()?;
            let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let (chain, composition) = if transparent {
                let chain = factory.CreateSwapChainForComposition(device, &desc, None)?;
                let compositor: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
                let target = compositor.CreateTargetForHwnd(hwnd, true)?;
                let visual = compositor.CreateVisual()?;
                visual.SetContent(&chain)?;
                target.SetRoot(&visual)?;
                compositor.Commit()?;
                (chain, Some((target, compositor)))
            } else {
                let chain = factory.CreateSwapChainForHwnd(device, hwnd, &desc, None, None)?;
                let _ = factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER);
                (chain, None)
            };
            Ok(Self { _composition: composition, view: None, chain, size })
        }
    }

    pub fn bind(
        &mut self,
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        size: [u32; 2],
        clear: [f32; 4],
    ) -> Result<()> {
        if size.contains(&0) {
            return Err(E_INVALIDARG.into());
        }
        // SAFETY: the immediate context is exclusive to the renderer. DXGI
        // requires every reference to the old back buffer to be released
        // before resizing, including the one held by the output merger.
        unsafe {
            if self.size != size {
                context.OMSetRenderTargets(None, None);
                self.view = None;
                self.chain.ResizeBuffers(0, size[0], size[1], DXGI_FORMAT_B8G8R8A8_UNORM, Default::default())?;
                self.size = size;
            }
            if self.view.is_none() {
                let buffer: ID3D11Texture2D = self.chain.GetBuffer(0)?;
                device.CreateRenderTargetView(&buffer, None, Some(&mut self.view))?;
            }
            let view = self.view.as_ref().ok_or(E_FAIL)?;
            // Present unbinds the target even when the size stays the same.
            context.OMSetRenderTargets(Some(std::slice::from_ref(&self.view)), None);
            context.ClearRenderTargetView(view, &clear);
        }
        Ok(())
    }

    /// Read the completed frame before Present. Staging memory is allocated
    /// only for an explicit screenshot, never on a normal repaint.
    pub fn capture(&self, device: &ID3D11Device, context: &ID3D11DeviceContext) -> Result<egui::ColorImage> {
        let [width, height] = self.size;
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: SAMPLE,
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..Default::default()
        };
        let size = [width as usize, height as usize];
        let mut pixels = Vec::with_capacity(size[0] * size[1]);
        // SAFETY: both textures share dimensions, format and sample count.
        // Map waits for the copy. Read only the active bytes in each row,
        // using the driver-provided stride, before unmapping subresource 0.
        unsafe {
            let src: ID3D11Texture2D = self.chain.GetBuffer(0)?;
            let mut staging = None;
            device.CreateTexture2D(&desc, None, Some(&mut staging))?;
            let staging = staging.ok_or(E_FAIL)?;
            context.CopyResource(&staging, &src);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            for y in 0..size[1] {
                let row = map.pData.cast::<u8>().add(y * map.RowPitch as usize);
                let bytes = std::slice::from_raw_parts(row, size[0] * 4);
                let (bgra, _) = bytes.as_chunks::<4>();
                pixels.extend(bgra.iter().map(|&[b, g, r, a]| egui::Color32::from_rgba_premultiplied(r, g, b, a)));
            }
            context.Unmap(&staging, 0);
        }
        Ok(egui::ColorImage::new(size, pixels))
    }

    pub fn present(&self, vsync: bool) -> Result<()> {
        // SAFETY: the swap chain remains live throughout presentation.
        unsafe { self.chain.Present(u32::from(vsync), Default::default()).ok() }
    }
}
