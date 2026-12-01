//! Bounded PNG/JPEG background assets, separate from workspace preference records.
//! Native files and browser storage are local; no network access is performed.
use crate::viewport_display::DisplaySettings;
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use maxcraft_i18n::Locale;
use std::collections::VecDeque;
use std::io::Cursor;

const MAX_FILE: usize = 8 * 1024 * 1024;
const MAX_SIDE: u32 = 4096;
const MAX_PIXELS: u64 = 8 * 1024 * 1024;
const MAX_TEXTURES: usize = 4;
const INVALID: &str = "Image unavailable or invalid";
const TOO_LARGE: &str = "Image exceeds size limit";
const STORAGE: &str = "Image storage unavailable";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ImageRef(u64);

impl ImageRef {
    // Stable content identity, not a cryptographic security primitive.
    fn from_bytes(bytes: &[u8]) -> Self {
        Self(bytes.iter().fold(0xcbf29ce484222325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        }))
    }

    pub(crate) fn encode(self) -> String {
        format!("{:016x}", self.0)
    }

    pub(crate) fn decode(value: &str) -> Option<Self> {
        if value.len() != 16 || !value.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
        Some(Self(u64::from_str_radix(value, 16).ok()?))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Fit {
    #[default]
    Contain,
    Fill,
    Center,
}

impl Fit {
    pub(crate) fn decode(value: &str) -> Option<Self> {
        match value {
            "0" => Some(Self::Contain),
            "1" => Some(Self::Fill),
            "2" => Some(Self::Center),
            _ => None,
        }
    }

    fn destination(self, rect: Rect, size: Vec2) -> Rect {
        let factor = match self {
            Self::Contain => (rect.width() / size.x).min(rect.height() / size.y),
            Self::Fill => (rect.width() / size.x).max(rect.height() / size.y),
            Self::Center => 1.0,
        };
        Rect::from_center_size(rect.center(), size * factor.max(0.0))
    }
}

fn decode(bytes: &[u8]) -> Result<egui::ColorImage, &'static str> {
    if bytes.len() > MAX_FILE { return Err(TOO_LARGE); }
    let format = image::guess_format(bytes).map_err(|_| INVALID)?;
    if !matches!(format, image::ImageFormat::Png | image::ImageFormat::Jpeg) { return Err(INVALID); }
    let dimensions = image::ImageReader::with_format(Cursor::new(bytes), format)
        .into_dimensions().map_err(|_| INVALID)?;
    let (width, height) = dimensions;
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE
        || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(TOO_LARGE);
    }
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let rgba = reader.decode().map_err(|_| INVALID)?.into_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], rgba.as_raw()))
}

#[cfg(not(target_arch = "wasm32"))]
mod storage {
    use super::*;
    use std::{fs, io::{Read, Write}, path::{Path, PathBuf}};

    fn directory() -> Option<PathBuf> {
        use std::env;
        #[cfg(target_os = "macos")]
        let base = PathBuf::from(env::var_os("HOME")?).join("Library/Application Support");
        #[cfg(target_os = "windows")]
        let base = PathBuf::from(env::var_os("APPDATA")?);
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let base = env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from)
            .filter(|v| v.is_absolute()).or_else(|| env::var_os("HOME").map(|v| PathBuf::from(v).join(".config")))?;
        base.is_absolute().then(|| base.join("MaxCraft").join("viewport-images"))
    }

    pub(super) fn read_file(path: &Path) -> Result<Vec<u8>, &'static str> {
        let file = fs::File::open(path).map_err(|_| INVALID)?;
        if !file.metadata().map_err(|_| INVALID)?.is_file() { return Err(INVALID); }
        let mut bytes = Vec::new();
        file.take(MAX_FILE as u64 + 1).read_to_end(&mut bytes).map_err(|_| INVALID)?;
        if bytes.len() > MAX_FILE { return Err(TOO_LARGE); }
        Ok(bytes)
    }

    pub(super) fn load(id: ImageRef) -> Result<Vec<u8>, &'static str> {
        let bytes = read_file(&directory().ok_or(STORAGE)?.join(id.encode()))?;
        if ImageRef::from_bytes(&bytes) != id { return Err(INVALID); }
        Ok(bytes)
    }

    pub(super) fn save(id: ImageRef, bytes: &[u8]) -> Result<(), &'static str> {
        let directory = directory().ok_or(STORAGE)?;
        fs::create_dir_all(&directory).map_err(|_| STORAGE)?;
        let path = directory.join(id.encode());
        // Never replace an existing asset, even in the event of a hash collision.
        if path.exists() {
            return if read_file(&path).is_ok_and(|old| old == bytes) { Ok(()) } else { Err(STORAGE) };
        }
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|_| STORAGE)?;
        let result = file.write_all(bytes).and_then(|()| file.sync_all());
        drop(file);
        if result.is_err() {
            let _ = fs::remove_file(path);
            return Err(STORAGE);
        }
        Ok(())
    }
}

#[cfg(target_arch = "wasm32")]
mod storage {
    use super::*;
    fn store() -> Result<web_sys::Storage, &'static str> {
        web_sys::window().and_then(|w| w.local_storage().ok().flatten()).ok_or(STORAGE)
    }
    fn key(id: ImageRef) -> String { format!("maxcraft.viewport-image.{}", id.encode()) }
    pub(super) fn load(id: ImageRef) -> Result<Vec<u8>, &'static str> {
        let hex = store()?.get_item(&key(id)).map_err(|_| STORAGE)?.ok_or(INVALID)?;
        if hex.len() > MAX_FILE * 2 || hex.len() % 2 != 0 || !hex.is_ascii() { return Err(INVALID); }
        let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i+2],16))
            .collect::<Result<Vec<_>, _>>().map_err(|_| INVALID)?;
        if ImageRef::from_bytes(&bytes) != id { return Err(INVALID); }
        Ok(bytes)
    }
    pub(super) fn save(id: ImageRef, bytes: &[u8]) -> Result<(), &'static str> {
        use std::fmt::Write as _;
        // Browser quotas vary. A failed write never replaces the previous selection.
        let mut hex = String::with_capacity(bytes.len() * 2);
        for b in bytes { write!(&mut hex, "{b:02x}").map_err(|_| STORAGE)?; }
        let storage = store()?;
        let key = key(id);
        if let Some(old) = storage.get_item(&key).map_err(|_| STORAGE)? {
            return if old == hex { Ok(()) } else { Err(STORAGE) };
        }
        storage.set_item(&key, &hex).map_err(|_| STORAGE)
    }
}

#[derive(Default)]
pub(crate) struct Textures {
    entries: VecDeque<(ImageRef, Result<egui::TextureHandle, &'static str>)>,
}

impl Textures {
    fn insert(&mut self, id: ImageRef, texture: Result<egui::TextureHandle, &'static str>) {
        self.entries.retain(|(key, _)| *key != id);
        while self.entries.len() >= MAX_TEXTURES { self.entries.pop_front(); }
        self.entries.push_back((id, texture));
    }

    fn texture(&mut self, ctx: &egui::Context, id: ImageRef) -> Result<egui::TextureHandle, &'static str> {
        if let Some(index) = self.entries.iter().position(|(key, _)| *key == id) {
            if let Some(entry) = self.entries.remove(index) {
                let result = entry.1.clone();
                self.entries.push_back(entry);
                return result;
            }
        }
        let result = storage::load(id).and_then(|bytes| decode(&bytes))
            .map(|pixels| ctx.load_texture(id.encode(), pixels, egui::TextureOptions::LINEAR));
        self.insert(id, result.clone());
        result
    }

    fn import(&mut self, ctx: &egui::Context, bytes: &[u8]) -> Result<ImageRef, &'static str> {
        let pixels = decode(bytes)?;
        let id = ImageRef::from_bytes(bytes);
        storage::save(id, bytes)?;
        self.insert(id, Ok(ctx.load_texture(id.encode(), pixels, egui::TextureOptions::LINEAR)));
        Ok(id)
    }

    pub(crate) fn paint(&mut self, ctx: &egui::Context, painter: &egui::Painter, rect: Rect, id: ImageRef, placement: (Fit, crate::viewport_navigation::Pose), locale: Locale) {
        match self.texture(ctx, id) {
            Ok(texture) => {
                let (fit, screen) = placement;
                let dest = screen.transform_rect(rect, fit.destination(rect, texture.size_vec2()));
                painter.with_clip_rect(rect.intersect(painter.clip_rect())).image(texture.id(), dest,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            Err(error) => {
                painter.text(rect.center(), egui::Align2::CENTER_CENTER, locale.text(error),
                    egui::FontId::proportional(maxcraft_theme::VIEW_LABEL_SIZE), maxcraft_theme::SAFE_FRAME_COLOR);
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct ImportUi {
    #[cfg(not(target_arch = "wasm32"))]
    path: String,
    #[cfg(not(target_arch = "wasm32"))]
    folder: Option<std::path::PathBuf>,
    error: Option<&'static str>,
}

impl ImportUi {
    fn apply(&mut self, ctx: &egui::Context, bytes: Result<Vec<u8>, &'static str>, display: &mut DisplaySettings, textures: &mut Textures) {
        match bytes.and_then(|bytes| textures.import(ctx, &bytes)) {
            Ok(id) => {
                display.set_image(id);
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    pub(crate) fn show(&mut self, ui: &mut egui::Ui, locale: Locale, display: &mut DisplaySettings, textures: &mut Textures) {
        ui.separator();
        ui.label(locale.text("Drop a PNG or JPEG file here"));
        // Accept dropped files only while this tab is open. Do not read arbitrary paths on WebAssembly.
        let dropped = ui.input(|input| input.raw.dropped_files.first().cloned());
        if let Some(file) = dropped {
            let bytes = if let Some(bytes) = file.bytes {
                if bytes.len() <= MAX_FILE { Ok(bytes.to_vec()) } else { Err(TOO_LARGE) }
            } else {
                #[cfg(not(target_arch = "wasm32"))]
                { file.path.as_deref().ok_or(INVALID).and_then(storage::read_file) }
                #[cfg(target_arch = "wasm32")]
                { Err(INVALID) }
            };
            self.apply(ui.ctx(), bytes, display, textures);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            ui.label(locale.text("Image File Path"));
            ui.text_edit_singleline(&mut self.path);
            if ui.button(locale.text("Load Background Image")).clicked() {
                let bytes = storage::read_file(std::path::Path::new(self.path.trim()));
                self.apply(ui.ctx(), bytes, display, textures);
            }
            if ui.button(locale.text("Choose Image File")).clicked() {
                self.folder = if self.folder.is_some() { None } else {
                    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(std::path::PathBuf::from)
                        .or_else(|| std::env::current_dir().ok())
                };
            }
            if let Some(folder) = self.folder.clone() {
                ui.label(folder.display().to_string());
                if ui.button(locale.text("Parent Folder")).clicked() {
                    if let Some(parent) = folder.parent() { self.folder = Some(parent.to_owned()); }
                }
                let mut entries = std::fs::read_dir(&folder).into_iter().flatten().take(512)
                    .filter_map(Result::ok).map(|entry| entry.path())
                    .filter(|path| path.is_dir() || path.extension().and_then(|v| v.to_str())
                        .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg")))
                    .collect::<Vec<_>>();
                entries.sort();
                egui::ScrollArea::vertical().id_salt("background_browser").max_height(140.0).show(ui, |ui| {
                    for path in entries {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        if ui.button(name.as_ref()).clicked() {
                            if path.is_dir() {
                                self.folder = Some(path);
                            } else {
                                self.path = path.to_string_lossy().into_owned();
                                let bytes = storage::read_file(&path);
                                self.apply(ui.ctx(), bytes, display, textures);
                                self.folder = None;
                            }
                        }
                    }
                });
            }
        }
        if let Some(error) = self.error { ui.colored_label(maxcraft_theme::SAFE_FRAME_COLOR, locale.text(error)); }
        if let Some(id) = display.image {
            ui.label(locale.text("Image stored locally"));
            for (key, fit) in [("Fit Image", Fit::Contain), ("Fill Viewport", Fit::Fill), ("Center Image", Fit::Center)] {
                ui.radio_value(&mut display.image_fit, fit, locale.text(key));
            }
            if ui.button(locale.text("Reload Image")).clicked() {
                textures.entries.retain(|(key, _)| *key != id);
            }
            let width = ui.available_width().clamp(1.0, 240.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 120.0), egui::Sense::hover());
            textures.paint(ui.ctx(), ui.painter(), rect, id, (display.image_fit, Default::default()), locale);
            if ui.button(locale.text("Remove Background Image")).clicked() {
                display.remove_image();
                self.error = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_ids_and_validation() {
        let id = ImageRef::from_bytes(b"background");
        assert_eq!(ImageRef::decode(&id.encode()), Some(id));
        assert!(ImageRef::decode("../not-an-asset!").is_none());
        assert!(decode(b"not an image").is_err());
    }

    #[test]
    fn png_and_jpeg_decoding() {
        let mut png = Cursor::new(Vec::new());
        let source = image::DynamicImage::new_rgb8(8, 4);
        source.write_to(&mut png, image::ImageFormat::Png).unwrap();
        assert_eq!(decode(png.get_ref()).unwrap().size, [8, 4]);
        let mut jpeg = Cursor::new(Vec::new());
        source.write_to(&mut jpeg, image::ImageFormat::Jpeg).unwrap();
        assert_eq!(decode(jpeg.get_ref()).unwrap().size, [8, 4]);
    }

    #[test]
    fn image_fit_preserves_aspect() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 100.0));
        let size = Vec2::new(100.0, 100.0);
        assert_eq!(Fit::Contain.destination(rect, size).size(), Vec2::splat(100.0));
        assert_eq!(Fit::Fill.destination(rect, size).size(), Vec2::splat(200.0));
        assert_eq!(Fit::Center.destination(rect, size).center(), rect.center());
    }
}
