//! Adapt Glossa's Windows painter to the existing eframe viewport loop.
use glossa_platform::direct3d::Device;

struct Painter(Device);

pub fn create(mode: glossa_core::config::Renderer) -> Result<Box<dyn eframe::NativePainter>, String> {
    let device = Device::new(mode)?;
    let _ = crate::DIRECT3D_LEVEL.set(Some(device.feature_level));
    Ok(Box::new(Painter(device)))
}

impl eframe::NativePainter for Painter {
    fn max_texture_side(&self) -> usize {
        self.0.max_texture_side()
    }
    fn attach(
        &mut self,
        id: egui::ViewportId,
        window: Option<eframe::NativeDestination>,
        size: [u32; 2],
    ) -> Result<(), String> {
        self.0.attach(id, window, size)
    }
    fn retain(&mut self, active: &egui::ViewportIdSet) {
        self.0.retain(active);
    }
    fn paint(
        &mut self,
        id: egui::ViewportId,
        size: [u32; 2],
        ppp: f32,
        clear: [f32; 4],
        meshes: &[egui::ClippedPrimitive],
        textures: &egui::TexturesDelta,
        captures: Vec<egui::ScreenshotCallback>,
    ) -> Result<(), String> {
        self.0.paint(id, size, ppp, clear, meshes, textures, captures).map_err(|e| e.to_string())
    }
}
