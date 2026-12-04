//! Contextual menus for the empty-scene UI preview.
use eframe::egui::{self, Pos2, Rect, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;

struct Group {
    title: &'static str,
    keys: &'static [&'static str],
}

const GROUPS: [[Group; 2]; 5] = [
    [Group { title: "Display", keys: &["Unfreeze All", "Unhide by Name", "Unhide All", "Manage State Sets"] }, Group { title: "Transform", keys: &["Move", "Rotate", "Scale", "Placement", "Select", "Dope Sheet"] }],
    [Group { title: "Grids and Snaps", keys: &["Snaps Toggle", "Angle Snap Toggle", "Percent Snap Toggle", "Spinner Snap Toggle"] }, Group { title: "Snap Settings", keys: &["2D Snap", "2.5D Snap", "3D Snap", "Grid and Snap Settings"] }],
    [Group { title: "Standard Primitives", keys: &["Box", "Sphere", "Cylinder", "Cone", "Plane", "Teapot"] }, Group { title: "Shapes", keys: &["Line", "Rectangle", "Circle", "Ellipse"] }],
    [Group { title: "Animation", keys: &["Auto Key", "Set Key", "Time Configuration"] }, Group { title: "Graph Editors", keys: &["Track View - Curve Editor", "Track View - Dope Sheet"] }],
    [Group { title: "Rendering", keys: &["Render Setup...", "Render", "Render Frame Window"] }, Group { title: "Materials and Lighting", keys: &["Material Editor", "Environment...", "Effects..."] }],
];

/// Editable order and visibility of each existing contextual group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QuadSettings {
    groups: [[Vec<&'static str>; 2]; 5],
}
impl Default for QuadSettings {
    fn default() -> Self {
        Self { groups: std::array::from_fn(|v| std::array::from_fn(|g| GROUPS[v][g].keys.to_vec())) }
    }
}
impl QuadSettings {
    pub(crate) fn encode(&self) -> String {
        self.groups.iter().flatten().map(|keys| keys.iter().filter_map(|key| crate::command_registry::id(key)).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join("/")
    }

    pub(crate) fn decode(value: &str) -> Option<Self> {
        let mut result = Self::default();
        let mut fields = value.split('/');
        for (variant, groups) in result.groups.iter_mut().enumerate() {
            for (group, keys) in groups.iter_mut().enumerate() {
                keys.clear();
                for identity in fields.next()?.split(',').filter(|id| !id.is_empty()) {
                    let key = crate::command_registry::key(identity)?;
                    if !GROUPS[variant][group].keys.contains(&key) || keys.contains(&key) { return None; }
                    keys.push(key);
                }
            }
        }
        if fields.next().is_some() { return None; }
        Some(result)
    }

    pub(crate) fn editor(&mut self, ui: &mut egui::Ui, locale: Locale, variant: &mut usize, group: &mut usize) {
        const VARIANTS: [&str; 5] = ["Default Quad", "Shift", "Ctrl", "Alt", "Ctrl+Alt"];
        egui::ComboBox::from_id_salt("quad_variant").selected_text(locale.text(VARIANTS[*variant])).show_ui(ui, |ui| {
            for (index, label) in VARIANTS.iter().enumerate() {
                ui.selectable_value(variant, index, locale.text(label));
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (index, item) in GROUPS[*variant].iter().enumerate() {
                ui.selectable_value(group, index, locale.text(item.title));
            }
        });
        ui.separator();
        let keys = &mut self.groups[*variant][*group];
        let mut change = None;
        for (index, &key) in keys.iter().enumerate() {
            ui.push_id(index, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(locale.text(key)).on_hover_text(crate::command_registry::id(key).unwrap_or(key));
                    if ui.add_enabled(index > 0, egui::Button::new(locale.text("Move Up"))).clicked() { change = Some((index, Some(index - 1))); }
                    if ui.add_enabled(index + 1 < keys.len(), egui::Button::new(locale.text("Move Down"))).clicked() { change = Some((index, Some(index + 1))); }
                    if ui.button(locale.text("Remove")).clicked() { change = Some((index, None)); }
                });
            });
        }
        if let Some((index, target)) = change {
            if let Some(target) = target { keys.swap(index, target); } else { keys.remove(index); }
        }
        ui.separator();
        ui.label(locale.text("Hidden Quad Commands"));
        for &key in GROUPS[*variant][*group].keys {
            if !keys.contains(&key) && ui.button(locale.text(key)).on_hover_text(locale.text("Add Command")).clicked() {
                keys.push(key);
            }
        }
        if ui.button(locale.text("Reset Quad Menus")).clicked() { *self = Self::default(); }
    }
}

fn variant(m: egui::Modifiers) -> Option<usize> {
    match (m.shift, m.ctrl, m.alt, m.mac_cmd) {
        (false, false, false, false) => Some(0),
        (true, false, false, false) => Some(1),
        (false, true, false, false) => Some(2),
        (false, false, true, false) => Some(3),
        (false, true, true, false) => Some(4),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct Invocation {
    at: Pos2,
    variant: usize,
    viewport: usize,
}

#[derive(Default)]
pub(crate) struct QuadMenu {
    invocation: Option<Invocation>,
    just_opened: bool,
    recent: [[Option<&'static str>; 2]; 5],
}

fn position(screen: Rect, at: Pos2, width: f32, above: f32, below: f32) -> Pos2 {
    let x = at.x.clamp(screen.left(), (screen.right() - width).max(screen.left()));
    let y = (at.y - above).clamp(screen.top(), (screen.bottom() - above - below).max(screen.top()));
    Pos2::new(x, y)
}

impl QuadMenu {
    pub(crate) fn is_open(&self) -> bool {
        self.invocation.is_some()
    }

    pub(crate) fn open(&mut self, at: Pos2, viewport: usize, modifiers: egui::Modifiers) {
        if let Some(variant) = variant(modifiers) {
            self.invocation = Some(Invocation { at, variant, viewport });
            self.just_opened = true;
        }
    }

    pub(crate) fn show(&mut self, ctx: &egui::Context, locale: Locale, settings: &QuadSettings, checked: impl Fn(&str) -> Option<bool>, enabled: impl Fn(usize, &str) -> bool) -> Option<(usize, &'static str)> {
        let invocation = self.invocation?;
        let initial = std::mem::take(&mut self.just_opened);
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.invocation = None;
            return None;
        }
        let groups = &GROUPS[invocation.variant];
        let keys = &settings.groups[invocation.variant];
        let screen = ctx.screen_rect().shrink(theme::QUAD_MARGIN);
        let width = theme::QUAD_WIDTH.min(screen.width().max(1.0));
        let height = |keys: &[&str]| (keys.len() + 1) as f32 * theme::QUAD_ROW_HEIGHT + theme::QUAD_GAP / 2.0;
        let origin = position(screen, invocation.at, width, height(&keys[0]), height(&keys[1]));
        let recent = &mut self.recent[invocation.variant];
        let mut chosen = None;
        let response = egui::Area::new(egui::Id::new("viewport_quad_menu"))
            .order(egui::Order::Foreground)
            .movable(false)
            .fixed_pos(origin)
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                egui::ScrollArea::vertical().max_height(screen.height().max(1.0)).show(ui, |ui| {
                    for (index, group) in groups.iter().enumerate() {
                        if index != 0 {
                            ui.add_space(theme::QUAD_GAP);
                        }
                        let last = recent[index].filter(|key| keys[index].contains(key) && enabled(invocation.viewport, key));
                        let header = egui::Button::new(egui::RichText::new(locale.text(group.title)).strong()).fill(theme::quad_header_fill(ui.visuals().dark_mode));
                        let response = ui.add_sized([width, theme::QUAD_ROW_HEIGHT], header);
                        if let (true, Some(key)) = (response.clicked(), last) {
                            chosen = Some(key);
                        }
                        if last.is_some() {
                            response.on_hover_text(locale.text("Repeat Last Command"));
                        }
                        for &key in &keys[index] {
                            let active = checked(key) == Some(true);
                            let label = if active { format!("{}: {}", locale.text("On"), locale.text(key)) } else { locale.text(key).to_owned() };
                            let fill = theme::quad_row_fill(ui.visuals().dark_mode, active || last == Some(key));
                            let response = ui.add_enabled_ui(enabled(invocation.viewport, key), |ui| {
                                ui.add_sized([width, theme::QUAD_ROW_HEIGHT], egui::Button::new(label).fill(fill))
                            }).inner;
                            if response.clicked() {
                                recent[index] = Some(key);
                                chosen = Some(key);
                            }
                        }
                    }
                });
            }).response;
        let dismiss = !initial && ctx.input(|input| {
            input.pointer.button_clicked(egui::PointerButton::Secondary)
                || (input.pointer.button_clicked(egui::PointerButton::Primary)
                    && input.pointer.interact_pos().is_some_and(|point| !response.rect.contains(point)))
        });
        if chosen.is_some() || dismiss {
            self.invocation = None;
        }
        chosen.map(|key| (invocation.viewport, key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quad_order_and_visibility_round_trip() {
        let mut settings = QuadSettings::default();
        settings.groups[0][0].swap(0, 1);
        settings.groups[0][1].remove(0);
        let encoded = settings.encode();
        assert_eq!(QuadSettings::decode(&encoded), Some(settings));
        assert!(QuadSettings::decode("invalid").is_none());
    }

    #[test]
    fn modifiers_and_empty_scene_context() {
        for (shift, ctrl, alt, expected) in [(false,false,false,Some(0)),(true,false,false,Some(1)),(false,true,false,Some(2)),(false,false,true,Some(3)),(false,true,true,Some(4)),(true,true,false,None)] {
            assert_eq!(variant(egui::Modifiers { shift, ctrl, alt, ..Default::default() }), expected);
        }
        assert_eq!(GROUPS[0][0].title, "Display");
        assert_eq!(GROUPS[0][1].title, "Transform");
        assert!(GROUPS[0].iter().all(|group| !group.keys.contains(&"Object Properties")));
    }

    #[test]
    fn position_is_bounded_at_screen_edges() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        for at in [screen.left_top(), screen.right_top(), screen.left_bottom(), screen.right_bottom(), screen.center()] {
            let p = position(screen, at, 200.0, 100.0, 160.0);
            assert!(screen.contains(p));
            assert!(screen.contains(p + Vec2::new(200.0, 260.0)));
        }
    }

    #[test]
    fn every_quad_label_is_localized() {
        for groups in &GROUPS {
            for group in groups {
                assert!(Locale::Es.has_translation(group.title));
                for key in group.keys {
                    assert!(Locale::Es.has_translation(key), "{key}");
                }
            }
        }
        assert!(Locale::Es.has_translation("Repeat Last Command"));
        assert!(Locale::Es.has_translation("On"));
    }
}
