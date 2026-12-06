//! Transactional viewport configuration and stable, validated workspace preferences.
use crate::viewport_controls::{CubeVisibility, ViewKind, ViewState, PRESETS, SHADING};
use crate::viewport_layout::{LayoutKind, ViewportLayout};
use crate::viewport_navigation::{CameraState, Pose, Snapshot};
use crate::viewport_display::DisplaySettings;
use crate::viewport_styles::{self, Settings as VisualSettings};
use eframe::egui::{self, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Preferences {
    pub(crate) views: [ViewState; 4],
    // Canonical stored views are real; preview camera bank is optional for
    // old layouts. Configuration drafts edit the currently active views.
    pub(crate) sample_cameras: Option<[CameraState; 4]>,
    pub(crate) cube: CubeVisibility,
    pub(crate) expert: bool,
    pub(crate) selection_tools: crate::main_toolbar::SelectionTools,
    pub(crate) precision: crate::viewport_precision::Record,
    pub(crate) reference: crate::viewport_reference::Settings,
    pub(crate) operations: crate::viewport_operations::Settings,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            views: ViewKind::ALL.map(ViewState::new),
            sample_cameras: None,
            cube: CubeVisibility::Active,
            expert: false,
            selection_tools: Default::default(),
            precision: Default::default(),
            reference: Default::default(),
            operations: Default::default(),
        }
    }
}

impl Preferences {
    // IDs are independent of translated text. Keep existing table order for compatibility.
    pub(crate) fn encode(self) -> String {
        let mut records = vec![match self.cube {
            CubeVisibility::Hidden => "0",
            CubeVisibility::Active => "1",
            CubeVisibility::All => "2",
        }.to_owned()];
        for view in self.views {
            let shading = SHADING.iter().position(|key| *key == view.shading).unwrap_or(0);
            let preset = PRESETS.iter().position(|key| *key == view.preset).unwrap_or(0);
            let saved = view.saved.map_or_else(|| "-".to_owned(), Snapshot::encode);
            records.push(format!("{},{},{},{},{},{}~{}~{}~{}~{},{},{},{},{}~{}~{}", view.kind.preview_index(),
                view.home.preview_index(), u8::from(view.grid), u8::from(view.axes), shading, preset, view.pose.encode(), saved, view.display.encode(), u8::from(view.screen_mode), u8::from(view.cube_reverse), view.screen_pose.encode().replace(',', "/"), view.home_pose.encode().replace(',', "/"), view.home_screen.encode().replace(',', "/"), view.visual.encode(), view.selection.encode()));
        }
        records.push(u8::from(self.expert).to_string());
        records.push(self.selection_tools.encode());
        records.push(self.precision.encode());
        records.push(self.reference.encode());
        records.push(self.operations.encode());
        if let Some(bank) = self.sample_cameras {
            records.push(format!("banks:{}", bank.map(CameraState::encode).join("^")));
        }
        records.join("|")
    }

    pub(crate) fn decode(value: &str) -> Option<Self> {
        fn flag(value: &str) -> Option<bool> {
            match value {
                "0" => Some(false),
                "1" => Some(true),
                _ => None,
            }
        }
        let mut records = value.split('|');
        let cube = match records.next()? {
            "0" => CubeVisibility::Hidden,
            "1" => CubeVisibility::Active,
            "2" => CubeVisibility::All,
            _ => return None,
        };
        let mut views = ViewKind::ALL.map(ViewState::new);
        for view in &mut views {
            let mut parts = records.next()?.split('~');
            let mut fields = parts.next()?.split(',');
            let kind = *ViewKind::OPTIONS.get(fields.next()?.parse::<usize>().ok()?)?;
            let home = *ViewKind::OPTIONS.get(fields.next()?.parse::<usize>().ok()?)?;
            let grid = flag(fields.next()?)?;
            let axes = flag(fields.next()?)?;
            let shading = *SHADING.get(fields.next()?.parse::<usize>().ok()?)?;
            let preset = *PRESETS.get(fields.next()?.parse::<usize>().ok()?)?;
            if fields.next().is_some() {
                return None;
            }
            // Legacy v5 records have no navigation suffix.
            let (pose, saved, display, tools, visual, selection) = if let Some(value) = parts.next() {
                let pose = Pose::decode(value)?;
                let saved = match parts.next()? {
                    "-" => None,
                    value => Some(Snapshot::decode(value)?),
                };
                let display = match parts.next() {
                    Some(value) => DisplaySettings::decode(value)?,
                    None => DisplaySettings::default(),
                };
                let tools = parts.next();
                let visual = match parts.next() {
                    Some(value) => VisualSettings::decode(value)?,
                    None => VisualSettings::default(),
                };
                let selection = match parts.next() {
                    Some(value) => crate::viewport_selection::Settings::decode(value)?,
                    None => Default::default(),
                };
                if parts.next().is_some() { return None; }
                (pose, saved, display, tools, visual, selection)
            } else {
                (Pose::default(), None, DisplaySettings::default(), None, VisualSettings::default(), Default::default())
            };
            let (screen_mode, cube_reverse, screen_pose, home_pose, home_screen) = if let Some(tools) = tools {
                let mut fields = tools.split(',');
                let screen_mode = flag(fields.next()?)?;
                let cube_reverse = flag(fields.next()?)?;
                let screen_pose = Pose::decode(&fields.next()?.replace('/', ","))?;
                let home_pose = Pose::decode(&fields.next()?.replace('/', ","))?;
                let home_screen = Pose::decode(&fields.next()?.replace('/', ","))?;
                if fields.next().is_some() { return None; }
                (screen_mode, cube_reverse, screen_pose, home_pose, home_screen)
            } else {
                (false, false, Pose::default(), Pose::default(), Pose::default())
            };
            *view = ViewState { kind, home, grid, axes, shading, preset, pose, saved, display, screen_mode, screen_pose, home_pose, home_screen, cube_reverse, visual, selection };
        }
        let expert = match records.next() {
            Some(value) => flag(value)?,
            None => false,
        };
        let selection_tools = match records.next() {
            Some(value) => crate::main_toolbar::SelectionTools::decode(value)?,
            None => Default::default(),
        };
        let precision = match records.next() {
            Some(value) => crate::viewport_precision::Record::decode(value)?,
            None => Default::default(),
        };
        let reference = match records.next() {
            Some(value) => crate::viewport_reference::Settings::decode(value)?,
            None => Default::default(),
        };
        let operations = match records.next() {
            Some(value) => crate::viewport_operations::Settings::decode(value)?,
            None => Default::default(),
        };
        let sample_cameras = match records.next() {
            Some(value) => {
                let mut cameras = value.strip_prefix("banks:")?.split('^');
                let mut bank = views.map(CameraState::legacy_sample);
                for camera in &mut bank {
                    *camera = CameraState::decode(cameras.next()?)?;
                }
                if cameras.next().is_some() { return None; }
                Some(bank)
            }
            None => None,
        };
        if records.next().is_some() { return None; }
        Some(Self { views, sample_cameras, cube, expert, selection_tools, precision, reference, operations })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tab {
    #[default]
    Layout,
    PerView,
    Style,
    Performance,
    Background,
    Display,
    Filters,
    Selection,
}

impl Tab {
    pub(crate) fn for_action(action: &str) -> Option<Self> {
        match action {
            "Configure Viewports" | "Layout" => Some(Self::Layout),
            "Viewport Per-View Settings" => Some(Self::PerView),
            "Visual Style" => Some(Self::Style),
            "Display Performance" => Some(Self::Performance),
            "Configure Viewport Background" => Some(Self::Background),
            "Viewport Display" => Some(Self::Display),
            "Display Filters" => Some(Self::Filters),
            "Selection and Gizmos" => Some(Self::Selection),
            _ => None,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Layout => "Layout",
            Self::PerView => "Viewport Per-View Settings",
            Self::Style => "Visual Style",
            Self::Performance => "Display Performance",
            Self::Background => "Viewport Background",
            Self::Display => "Viewport Display",
            Self::Filters => "Display Filters",
            Self::Selection => "Selection and Gizmos",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Draft {
    pub(crate) layout: ViewportLayout,
    pub(crate) preferences: Preferences,
}

#[derive(Default)]
pub(crate) struct Configuration {
    draft: Option<Draft>,
    tab: Tab,
    slot: usize,
    image_import: crate::viewport_images::ImportUi,
}

impl Configuration {
    pub(crate) fn is_open(&self) -> bool {
        self.draft.is_some()
    }

    pub(crate) fn open(&mut self, tab: Tab, slot: usize, layout: ViewportLayout, preferences: Preferences) {
        // Switching tabs via another menu must not discard an existing draft.
        if self.draft.is_none() {
            self.draft = Some(Draft { layout, preferences });
            self.slot = slot.min(3);
            self.image_import = Default::default();
        }
        self.tab = tab;
    }

    pub(crate) fn cancel(&mut self) {
        self.draft = None;
        self.image_import = Default::default();
    }

    fn layout_options(ui: &mut egui::Ui, locale: Locale, draft: &mut Draft, locked: bool) {
        ui.add_enabled_ui(!locked, |ui| {
            ui.horizontal_wrapped(|ui| {
                for kind in LayoutKind::ALL {
                    // Draw original geometry thumbnails rather than using proprietary artwork.
                    ui.vertical(|ui| {
                        let (rect, response) = ui.allocate_exact_size(
                            Vec2::new(theme::VIEW_LAYOUT_THUMB_WIDTH, theme::VIEW_LAYOUT_THUMB_HEIGHT),
                            egui::Sense::click(),
                        );
                        let preview = ViewportLayout::for_kind(kind);
                        let painter = ui.painter_at(rect);
                        for (index, region) in preview.regions(rect) {
                            let background = if draft.preferences.views[index].kind == ViewKind::Perspective {
                                theme::VIEW_PERSPECTIVE
                            } else {
                                theme::VIEW_ORTHOGRAPHIC
                            };
                            painter.rect_filled(region, 0.0, background);
                            painter.rect_stroke(region, 0.0, Stroke::new(theme::VIEW_BORDER, theme::INACTIVE_BORDER), egui::StrokeKind::Inside);
                        }
                        if draft.layout.kind == kind || response.hovered() {
                            painter.rect_stroke(rect, 0.0, Stroke::new(theme::VIEW_BORDER, theme::ACTIVE_BORDER), egui::StrokeKind::Inside);
                        }
                        let thumbnail_clicked = response.on_hover_text(locale.text(kind.key())).clicked();
                        let label_clicked = ui.selectable_label(draft.layout.kind == kind, locale.text(kind.key())).clicked();
                        if thumbnail_clicked || label_clicked {
                            draft.layout.kind = kind;
                        }
                    });
                }
            });
            if ui.button(locale.text("Reset Viewport Dividers")).clicked() {
                draft.layout = draft.layout.reset_dividers();
            }
        });
    }

    fn choose_slot(ui: &mut egui::Ui, locale: Locale, slot: &mut usize) {
        ui.horizontal_wrapped(|ui| {
            ui.label(locale.text("Viewport Slot"));
            for index in 0..4 {
                ui.selectable_value(slot, index, (index + 1).to_string());
            }
        });
    }

    pub(crate) fn show(&mut self, ctx: &egui::Context, locale: Locale, locked: bool, images: &mut crate::viewport_images::Textures) -> Option<Draft> {
        let mut draft = self.draft?;
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.cancel();
            return None;
        }
        let mut open = true;
        let mut accept = false;
        let mut cancel = false;
        let screen = ctx.screen_rect().size();
        egui::Window::new(locale.text("Viewport Configuration"))
            .id(egui::Id::new("viewport_configuration"))
            .open(&mut open)
            .collapsible(false)
            .constrain(true)
            .min_size(theme::dialog_min_size(screen))
            .max_size(theme::dialog_max_size(screen))
            .default_width(theme::dialog_default_width(screen, theme::DIALOG_WIDTH))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for tab in [Tab::Layout, Tab::PerView, Tab::Style, Tab::Performance, Tab::Background, Tab::Display, Tab::Filters, Tab::Selection] {
                        ui.selectable_value(&mut self.tab, tab, locale.text(tab.key()));
                    }
                });
                ui.separator();
                let width = ui.available_width().max(1.0);
                let height = theme::dialog_body_height(screen.y, ui.available_height());
                egui::ScrollArea::both().max_width(width).max_height(height).show(ui, |ui| {
                    ui.set_max_width(width);
                    if self.tab == Tab::Layout {
                        Self::layout_options(ui, locale, &mut draft, locked);
                    } else {
                        Self::choose_slot(ui, locale, &mut self.slot);
                        let view = &mut draft.preferences.views[self.slot];
                        match self.tab {
                            Tab::PerView => {
                                ui.label(locale.text("View Type"));
                                egui::ComboBox::from_id_salt("view_type").selected_text(locale.text(view.kind.label())).show_ui(ui, |ui| {
                                    for kind in ViewKind::OPTIONS {
                                        if ui.selectable_label(view.kind == kind, locale.text(kind.label())).clicked() {
                                            view.set_kind(kind);
                                        }
                                    }
                                });
                                ui.label(locale.text("Home View"));
                                egui::ComboBox::from_id_salt("home_view").selected_text(locale.text(view.home.label())).show_ui(ui, |ui| {
                                    for kind in ViewKind::OPTIONS {
                                        if ui.selectable_value(&mut view.home, kind, locale.text(kind.label())).changed() {
                                            view.home_pose = Pose::default();
                                            view.home_screen = Pose::default();
                                        }
                                    }
                                });
                                ui.checkbox(&mut view.grid, locale.text("Show Grids"));
                                ui.checkbox(&mut view.axes, locale.text("Show Viewport Axes"));
                                if ui.button(locale.text("Reset View Settings")).clicked() {
                                    *view = ViewState::new(ViewKind::ALL[self.slot]);
                                }
                                ui.separator();
                                ui.label(locale.text("Orientation Cube"));
                                for (key, value) in [
                                    ("Hide Orientation Cube", CubeVisibility::Hidden),
                                    ("Show for Active View", CubeVisibility::Active),
                                    ("Show for All Views", CubeVisibility::All),
                                ] {
                                    ui.radio_value(&mut draft.preferences.cube, value, locale.text(key));
                                }
                            }
                            Tab::Style => {
                                viewport_styles::style_selector(ui, locale, &mut view.shading);
                                ui.separator();
                                view.visual.lighting_ui(ui, locale);
                                view.visual.surface_ui(ui, locale);
                                ui.checkbox(&mut view.visual.show_sample, locale.text("Show Style Sample"));
                                viewport_styles::sample_ui(ui, locale, view.shading, view.visual);
                                if ui.button(locale.text("Reset Visual Style")).clicked() {
                                    view.shading = ViewState::new(view.kind).shading;
                                    view.visual.reset_style();
                                }
                            }
                            Tab::Filters => {
                                view.visual.filters_ui(ui, locale);
                                ui.checkbox(&mut view.visual.show_sample, locale.text("Show Style Sample"));
                                viewport_styles::sample_ui(ui, locale, view.shading, view.visual);
                            }
                            Tab::Performance => {
                                for key in PRESETS {
                                    ui.radio_value(&mut view.preset, *key, locale.text(key));
                                }
                            }
                            Tab::Background => {
                                view.display.background_ui(ui, locale);
                                self.image_import.show(ui, locale, &mut view.display, images);
                            }
                            Tab::Display => view.display.display_ui(ui, locale),
                            Tab::Selection => view.selection.ui(ui, locale),
                            Tab::Layout => {}
                        }
                    }
                    if self.tab == Tab::Display {
                        ui.separator();
                        ui.checkbox(&mut draft.preferences.expert, locale.text("Expert Mode"));
                    }
                    ui.weak(locale.text("Viewport configuration affects previews only; no 3D rendering engine is active."));
                });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    accept = ui.button(locale.text("OK")).clicked();
                    cancel = ui.button(locale.text("Cancel")).clicked();
                });
            });
        if accept {
            self.cancel();
            Some(draft)
        } else if cancel || !open {
            self.cancel();
            None
        } else {
            self.draft = Some(draft);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn additional_real_styles_round_trip_with_independent_sample_bank() {
        let mut p = Preferences::default();
        let mut samples = p.views;
        samples[0].shading = "Graphite";
        samples[1].shading = "Realistic";
        p.views[0].shading = "Bounding Box";
        p.views[1].shading = "Clay";
        p.views[2].shading = "Consistent Colors";
        p.sample_cameras = Some(samples.map(CameraState::from_view));
        assert_eq!(Preferences::decode(&p.encode()), Some(p));
        assert_eq!(&SHADING[..5], &["Default Shading", "Wireframe", "Edged Faces", "Clay", "Bounding Box"]);
    }

    #[test]
    fn preferences_round_trip_and_reject_invalid_storage() {
        let mut p = Preferences::default();
        p.views[1].set_kind(ViewKind::Perspective);
        p.views[1].home = ViewKind::Left;
        p.views[1].grid = false;
        p.views[1].axes = false;
        p.views[1].shading = SHADING[2];
        p.views[1].preset = PRESETS[2];
        p.cube = CubeVisibility::All;
        let encoded = p.encode();
        assert_eq!(Preferences::decode(&encoded), Some(p));
        assert!(Preferences::decode(&format!("{encoded}|extra")).is_none());
        assert!(Preferences::decode(&encoded.replacen("2|", "9|", 1)).is_none());
        assert!(Preferences::decode("1|0,0,1,1,0,0").is_none());
    }

    #[test]
    fn legacy_preferences_and_navigation_round_trip() {
        let legacy = "1|0,0,1,1,1,0|1,1,1,1,1,0|2,2,1,1,1,0|3,3,1,1,0,0";
        assert_eq!(Preferences::decode(legacy), Some(Preferences::default()));
        let mut p = Preferences::default();
        p.views[0].set_kind(ViewKind::Back);
        p.views[0].pose.adjust(crate::viewport_navigation::Mode::Pan, egui::vec2(20.0, 10.0), 300.0);
        p.views[0].saved = Some(Snapshot::from_view(p.views[0]));
        assert_eq!(Preferences::decode(&p.encode()), Some(p));
    }

    #[test]
    fn display_preferences_migrate_and_round_trip() {
        let old = "1|0,0,1,1,1,0~1000,0,0,0,480,1000~-|1,1,1,1,1,0~1000,0,0,0,480,1000~-|2,2,1,1,1,0~1000,0,0,0,480,1000~-|3,3,1,1,0,0~1000,0,0,0,480,1000~-";
        assert_eq!(Preferences::decode(old), Some(Preferences::default()));
        let mut p = Preferences { expert: true, ..Default::default() };
        p.views[1].display.safe_frames = true;
        p.views[2].display.enabled = false;
        assert_eq!(Preferences::decode(&p.encode()), Some(p));
    }

    #[test]
    fn navigation_tools_round_trip_and_home_pose() {
        let mut p = Preferences::default();
        let view = &mut p.views[3];
        view.screen_mode = true;
        view.cube_reverse = true;
        view.screen_pose.adjust(crate::viewport_navigation::Mode::Pan, egui::vec2(20.0, 15.0), 300.0);
        view.pose.adjust(crate::viewport_navigation::Mode::Zoom, egui::vec2(0.0, -35.0), 300.0);
        view.save_home();
        let saved = Snapshot::from_view(*view);
        view.pose = Pose::default();
        view.screen_pose = Pose::default();
        view.reset_home();
        assert_eq!(Snapshot::from_view(*view), saved);
        assert_eq!(Preferences::decode(&p.encode()), Some(p));
    }

    #[test]
    fn visual_settings_round_trip_and_v9_migration() {
        let defaults = Preferences::default();
        let old = defaults.encode().split('|').take(6).enumerate().map(|(i, part)| {
            if (1..=4).contains(&i) { part.rsplitn(3,'~').last().unwrap().to_owned() }
            else { part.to_owned() }
        }).collect::<Vec<_>>().join("|");
        assert_eq!(Preferences::decode(&old), Some(defaults));
        let mut p = defaults;
        p.views[1].shading = "Graphite";
        p.views[1].visual.show_sample = true;
        p.views[1].visual.shadows = true;
        p.views[1].visual.set_visible(0, false);
        assert_eq!(Preferences::decode(&p.encode()), Some(p));
        assert_eq!(p.views[0], defaults.views[0]);
        assert_eq!(p.views[2], defaults.views[2]);
    }

    #[test]
    fn selection_preferences_round_trip_and_v10_migration() {
        let defaults = Preferences::default();
        let old = defaults.encode().split('|').take(6).enumerate().map(|(i, part)| {
            if (1..=4).contains(&i) { part.rsplit_once('~').unwrap().0.to_owned() }
            else { part.to_owned() }
        }).collect::<Vec<_>>().join("|");
        assert_eq!(Preferences::decode(&old), Some(defaults));
        let mut p = defaults;
        p.views[1].selection.sample = true;
        p.views[1].selection.gizmo = false;
        p.selection_tools.region = 3;
        assert_eq!(Preferences::decode(&p.encode()), Some(p));
        assert_eq!(p.views[0], defaults.views[0]);
    }

    #[test]
    fn precision_preferences_round_trip_and_v11_migration() {
        let defaults = Preferences::default();
        let encoded = defaults.encode();
        assert_eq!(Preferences::decode(encoded.rsplitn(4,'|').last().unwrap()), Some(defaults));
        let mut p = defaults;
        let grid = crate::viewport_precision::GridSettings { angle: 15.0, ..Default::default() };
        let tools = crate::viewport_precision::SnapTools { position: true, mode: 1, ..Default::default() };
        p.precision = crate::viewport_precision::Record::new(grid, tools);
        assert_eq!(Preferences::decode(&p.encode()), Some(p));
    }

    #[test]
    fn reference_round_trip_and_v12_migration() {
        let defaults = Preferences::default();
        let encoded = defaults.encode();
        assert_eq!(Preferences::decode(encoded.rsplitn(3,'|').last().unwrap()),Some(defaults));
        let mut p = defaults;
        p.reference.activate("User Grid 2");
        p.reference.use_pivot = true;
        p.reference.auto_grid = true;
        assert_eq!(Preferences::decode(&p.encode()),Some(p));
    }

    #[test]
    fn operation_preferences_migrate_v13_and_round_trip() {
        let defaults = Preferences::default();
        let encoded = defaults.encode();
        assert_eq!(Preferences::decode(encoded.rsplit_once('|').unwrap().0),Some(defaults));
        let mut p = defaults;
        p.operations = crate::viewport_operations::Settings::decode("3,1,1,1,0,0,0,0,2,2,10,5,0,3,2,2,10,10,5,0,0,100,3,10,0").unwrap();
        assert_ne!(p.operations,defaults.operations);
        assert_eq!(Preferences::decode(&p.encode()),Some(p));
    }

    #[test]
    fn independent_camera_banks_round_trip_and_legacy_migration() {
        let mut p = Preferences::default();
        let mut samples = p.views;
        samples[0].set_kind(ViewKind::Perspective);
        samples[0].pose.adjust(crate::viewport_navigation::Mode::Zoom, egui::vec2(0.0, -50.0), 400.0);
        samples[0].screen_mode = true;
        samples[0].save_home();
        samples[0].saved = Some(Snapshot::from_view(samples[0]));
        samples[0].shading = "Graphite";
        p.views[0].set_kind(ViewKind::Back);
        let legacy = p.encode();
        assert_eq!(Preferences::decode(&legacy), Some(p));
        p.sample_cameras = Some(samples.map(CameraState::from_view));
        let encoded = p.encode();
        assert_eq!(Preferences::decode(&encoded), Some(p));
        let mut restored = p.views[0];
        p.sample_cameras.unwrap()[0].apply(&mut restored);
        assert_eq!(CameraState::from_view(restored), CameraState::from_view(samples[0]));
        assert!(Preferences::decode(&format!("{encoded}|extra")).is_none());
        assert!(Preferences::decode(&encoded.replace("banks:", "unknown:")).is_none());
        let (prefix, bank) = encoded.rsplit_once('|').unwrap();
        let short = bank.rsplit_once('^').unwrap().0;
        assert!(Preferences::decode(&format!("{prefix}|{short}")).is_none());
        assert!(Preferences::decode(&format!("{encoded}^{}", samples.map(CameraState::from_view)[0].encode())).is_none());
    }

    #[test]
    fn draft_is_independent_and_cancel_discards_it() {
        let original = Preferences::default();
        let mut dialog = Configuration::default();
        dialog.open(Tab::Layout, 0, ViewportLayout::default(), original);
        dialog.draft.as_mut().unwrap().preferences.views[0].grid = false;
        dialog.open(Tab::PerView, 1, ViewportLayout::default(), original);
        assert!(!dialog.draft.unwrap().preferences.views[0].grid);
        dialog.cancel();
        assert!(!dialog.is_open());
        assert!(original.views[0].grid);
    }
}
