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

    pub(crate) fn show(&mut self, ctx: &egui::Context, locale: Locale, checked: impl Fn(&str) -> Option<bool>) -> Option<(usize, &'static str)> {
        let invocation = self.invocation?;
        let initial = std::mem::take(&mut self.just_opened);
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.invocation = None;
            return None;
        }
        let groups = &GROUPS[invocation.variant];
        let screen = ctx.screen_rect().shrink(theme::QUAD_MARGIN);
        let width = theme::QUAD_WIDTH.min(screen.width().max(1.0));
        let height = |group: &Group| (group.keys.len() + 1) as f32 * theme::QUAD_ROW_HEIGHT + theme::QUAD_GAP / 2.0;
        let origin = position(screen, invocation.at, width, height(&groups[0]), height(&groups[1]));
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
                        let last = recent[index];
                        let header = egui::Button::new(egui::RichText::new(locale.text(group.title)).strong()).fill(theme::quad_header_fill(ui.visuals().dark_mode));
                        let response = ui.add_sized([width, theme::QUAD_ROW_HEIGHT], header);
                        if let (true, Some(key)) = (response.clicked(), last) {
                            chosen = Some(key);
                        }
                        if last.is_some() {
                            response.on_hover_text(locale.text("Repeat Last Command"));
                        }
                        for &key in group.keys {
                            let active = checked(key) == Some(true);
                            let label = if active { format!("{}: {}", locale.text("On"), locale.text(key)) } else { locale.text(key).to_owned() };
                            let fill = theme::quad_row_fill(ui.visuals().dark_mode, active || last == Some(key));
                            let response = ui.add_enabled_ui(crate::menu_ui::enabled(key), |ui| {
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
