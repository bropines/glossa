//! Direct3D 11 on Windows, with selectable limits for older feature levels.
//! A single device and texture atlas serve all windows on the UI thread.
mod paint;
mod surface;

use egui::{ViewportId, ViewportIdMap, ViewportIdSet};
use glossa_core::config::Renderer;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::Arc;
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::{Direct3D::*, Direct3D11::*};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOREDIRECTIONBITMAP};

struct Target {
    surface: surface::Surface,
    // Drop the surface first. DirectComposition keeps the HWND as its target.
    window: Arc<dyn HasWindowHandle + Send + Sync>,
}

pub struct Device {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    views: ViewportIdMap<Target>,
    painter: paint::Painter,
    max_side: usize,
    pub feature_level: &'static str,
}

impl Device {
    pub fn new(mode: Renderer) -> Result<Self, String> {
        let all = [
            D3D_FEATURE_LEVEL_11_0,
            D3D_FEATURE_LEVEL_10_1,
            D3D_FEATURE_LEVEL_10_0,
            D3D_FEATURE_LEVEL_9_3,
            D3D_FEATURE_LEVEL_9_2,
            D3D_FEATURE_LEVEL_9_1,
        ];
        let levels = match mode {
            Renderer::Dx11 => &all[..],
            Renderer::Dx10 => &all[1..],
            Renderer::Dx9 => &all[3..],
            _ => return Err("Expected a Direct3D 11 compatibility mode".into()),
        };
        let (mut device, mut context, mut level) = (None, None, D3D_FEATURE_LEVEL::default());
        // SAFETY: all outputs and the feature level array outlive the call.
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                Some(&mut level),
                Some(&mut context),
            )
        }
        .map_err(|e| format!("D3D11CreateDevice: {e}"))?;
        let device = device.ok_or("Missing D3D11 device")?;
        let context = context.ok_or("Missing D3D11 immediate context")?;
        let (feature_level, max_side) = match level {
            D3D_FEATURE_LEVEL_11_0 => ("11_0", 16384),
            D3D_FEATURE_LEVEL_10_1 => ("10_1", 8192),
            D3D_FEATURE_LEVEL_10_0 => ("10_0", 8192),
            D3D_FEATURE_LEVEL_9_3 => ("9_3", 4096),
            D3D_FEATURE_LEVEL_9_2 => ("9_2", 2048),
            _ => ("9_1", 2048),
        };
        let painter = paint::Painter::new(&device).map_err(|e| format!("D3D11 shaders: {e}"))?;
        tracing::info!(?mode, feature_level = format_args!("{:#x}", level.0), "Direct3D 11 ready");
        Ok(Self { device, context, views: Default::default(), painter, max_side, feature_level })
    }

    pub fn max_texture_side(&self) -> usize {
        self.max_side
    }

    pub fn attach(
        &mut self,
        id: ViewportId,
        window: Option<Arc<dyn HasWindowHandle + Send + Sync>>,
        size: [u32; 2],
    ) -> Result<(), String> {
        if let Some(old) = self.views.get(&id) {
            if window.as_ref().is_some_and(|new| Arc::ptr_eq(&old.window, new)) {
                return Ok(());
            }
            // DXGI permits only one flip swapchain per HWND. Release the
            // context's own reference before replacing a live surface.
            unsafe {
                self.context.OMSetRenderTargets(None, None);
            }
            self.views.remove(&id);
            unsafe {
                self.context.Flush();
            }
        }
        let Some(window) = window else { return Ok(()) };
        let RawWindowHandle::Win32(raw) = window.window_handle().map_err(|e| e.to_string())?.as_raw() else {
            return Err("Direct3D needs a Win32 window".into());
        };
        let hwnd = raw.hwnd.get();
        // SAFETY: the retained window owns this HWND.
        let style = unsafe { GetWindowLongPtrW(HWND(hwnd as *mut _), GWL_EXSTYLE) };
        let transparent = (style as u32 & WS_EX_NOREDIRECTIONBITMAP.0) != 0;
        let surface = surface::Surface::new(&self.device, hwnd, size.map(|v| v.max(1)), transparent)
            .map_err(|e| format!("D3D11 swap chain: {e}"))?;
        self.views.insert(id, Target { surface, window });
        Ok(())
    }

    pub fn retain(&mut self, active: &ViewportIdSet) {
        self.views.retain(|id, _| active.contains(id));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        id: ViewportId,
        size: [u32; 2],
        ppp: f32,
        clear: [f32; 4],
        meshes: &[egui::ClippedPrimitive],
        textures: &egui::TexturesDelta,
        captures: Vec<egui::ScreenshotCallback>,
    ) -> windows::core::Result<()> {
        let Some(view) = self.views.get_mut(&id) else { return Ok(()) };
        if size.contains(&0) {
            return Ok(());
        }
        view.surface.bind(&self.device, &self.context, size, clear)?;
        self.painter.draw(&self.device, &self.context, size, ppp, meshes, textures)?;
        if !captures.is_empty() {
            let image = Arc::new(view.surface.capture(&self.device, &self.context)?);
            for callback in captures {
                callback.complete(image.clone());
            }
        }
        view.surface.present(id == ViewportId::ROOT)
    }
}
