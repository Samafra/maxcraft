//! UI-only viewport state and independently drawn orientation control.
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use maxcraft_i18n::Locale;
use maxcraft_theme as theme;
use crate::viewport_navigation::{Pose, Snapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ViewKind {
    Top,
    Front,
    Left,
    Perspective,
    Bottom,
    Back,
    Right,
    Orthographic,
}

impl ViewKind {
    pub(crate) const ALL: [Self; 4] = [Self::Top, Self::Front, Self::Left, Self::Perspective];

    pub(crate) const OPTIONS: [Self; 8] = [
        Self::Top, Self::Front, Self::Left, Self::Perspective,
        Self::Bottom, Self::Back, Self::Right, Self::Orthographic,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Top => "Top",
            Self::Front => "Front",
            Self::Left => "Left",
            Self::Perspective => "Perspective",
            Self::Bottom => "Bottom",
            Self::Back => "Back",
            Self::Right => "Right",
            Self::Orthographic => "Orthographic",
        }
    }

    pub(crate) fn preview_index(self) -> usize {
        match self {
            Self::Top => 0,
            Self::Front => 1,
            Self::Left => 2,
            Self::Perspective => 3,
            Self::Bottom => 4,
            Self::Back => 5,
            Self::Right => 6,
            Self::Orthographic => 7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ViewState {
    pub(crate) kind: ViewKind,
    pub(crate) home: ViewKind,
    pub(crate) grid: bool,
    pub(crate) axes: bool,
    pub(crate) shading: &'static str,
    pub(crate) preset: &'static str,
    pub(crate) pose: Pose,
    pub(crate) saved: Option<Snapshot>,
    pub(crate) display: crate::viewport_display::DisplaySettings,
}

impl ViewState {
    pub(crate) fn new(kind: ViewKind) -> Self {
        Self {
            kind,
            home: kind,
            grid: true,
            axes: true,
            shading: if kind == ViewKind::Perspective { "Default Shading" } else { "Wireframe" },
            preset: "Standard",
            pose: Pose::default(),
            saved: None,
            display: Default::default(),
        }
    }

    pub(crate) fn set_kind(&mut self, kind: ViewKind) {
        if self.kind != kind {
            self.pose = Pose::default();
        }
        self.kind = kind;
        self.shading = if kind == ViewKind::Perspective { "Default Shading" } else { "Wireframe" };
    }

    pub(crate) fn reset_home(&mut self) {
        self.set_kind(self.home);
        self.pose = Pose::default();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CubeVisibility {
    Hidden,
    Active,
    All,
}

impl CubeVisibility {
    pub(crate) fn visible(self, active: bool) -> bool {
        match self {
            Self::Hidden => false,
            Self::Active => active,
            Self::All => true,
        }
    }
}

pub(crate) const SHADING: &[&str] = &["Default Shading", "Wireframe", "Edged Faces", "Clay", "Bounding Box"];
pub(crate) const PRESETS: &[&str] = &["Standard", "High Quality", "Performance"];
pub(crate) const NAVIGATION: &[&str] = &["Zoom", "Zoom All", "Zoom Extents", "Zoom Extents All", "Field of View", "Pan View", "Orbit", "Maximize Viewport"];

fn inside(point: Pos2, polygon: &[Pos2; 4]) -> bool {
    let mut positive = false;
    let mut negative = false;
    for i in 0..4 {
        let a = polygon[i];
        let b = polygon[(i + 1) % 4];
        let cross = (b.x - a.x) * (point.y - a.y) - (b.y - a.y) * (point.x - a.x);
        positive |= cross > 0.0;
        negative |= cross < 0.0;
    }
    !(positive && negative)
}

fn faces(origin: Pos2, size: f32) -> [[Pos2; 4]; 3] {
    let p = |x, y| origin + Vec2::new(x * size, y * size);
    let a = p(0.0, 0.25);
    let b = p(0.5, 0.0);
    let c = p(1.0, 0.25);
    let d = p(0.5, 0.5);
    let e = p(0.0, 0.75);
    let f = p(0.5, 1.0);
    let g = p(1.0, 0.75);
    [[a, b, c, d], [d, c, g, f], [a, d, f, e]]
}

// Original three-face pictogram. Clicking a face selects the corresponding
// static grid preview; this is not a rotating camera or a full 3D ViewCube.
pub(crate) fn orientation_cube(
    ui: &mut egui::Ui,
    viewport: Rect,
    index: usize,
    locale: Locale,
    state: &mut ViewState,
) -> bool {
    let size = theme::CUBE_SIZE;
    if viewport.width() < size * 2.0 || viewport.height() < size * 2.0 {
        return false;
    }
    let origin = viewport.right_top() + Vec2::new(-size - theme::CUBE_MARGIN, theme::CUBE_TOP_OFFSET);
    let bounds = Rect::from_min_size(origin, Vec2::splat(size));
    let response = ui.interact(bounds, ui.id().with(("orientation_cube", index)), egui::Sense::click());
    let hovered = response.hover_pos();
    let clicked = if response.clicked() { response.interact_pointer_pos() } else { None };
    let kinds = [ViewKind::Top, ViewKind::Front, ViewKind::Left];
    let colors = [theme::CUBE_TOP, theme::CUBE_FRONT, theme::CUBE_SIDE];
    let painter = ui.painter_at(viewport);
    for (i, polygon) in faces(origin, size).into_iter().enumerate() {
        let kind = kinds[i];
        let hot = hovered.is_some_and(|point| inside(point, &polygon));
        if clicked.is_some_and(|point| inside(point, &polygon)) {
            state.set_kind(kind);
        }
        let color = if hot || state.kind == kind { theme::CUBE_HOVER } else { colors[i] };
        painter.add(egui::Shape::convex_polygon(
            polygon.to_vec(), color, Stroke::new(theme::ICON_STROKE, theme::CUBE_OUTLINE),
        ));
        let center = origin + polygon.iter().fold(Vec2::ZERO, |sum, point| sum + (*point - origin)) / 4.0;
        painter.text(
            center, egui::Align2::CENTER_CENTER, locale.text(kind.label()).to_uppercase(),
            egui::FontId::proportional(theme::CUBE_LABEL_SIZE), theme::CUBE_TEXT,
        );
    }
    let activated = response.clicked();
    response.on_hover_text(locale.text("Orientation Cube"));
    activated
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_settings_are_independent() {
        let mut views = ViewKind::ALL.map(ViewState::new);
        views[0].grid = false;
        views[0].set_kind(ViewKind::Perspective);
        assert!(views[1..].iter().all(|view| view.grid));
        assert_eq!(views[1].kind, ViewKind::Front);
        views[0].reset_home();
        assert_eq!(views[0].kind, ViewKind::Top);
        assert_eq!(views[0].shading, "Wireframe");
    }

    #[test]
    fn cube_faces_have_distinct_centers() {
        let polygons = faces(Pos2::ZERO, 100.0);
        for (index, polygon) in polygons.iter().enumerate() {
            let center = Pos2::ZERO + polygon.iter().fold(Vec2::ZERO, |sum, p| sum + (*p - Pos2::ZERO)) / 4.0;
            for (other, face) in polygons.iter().enumerate() {
                assert_eq!(inside(center, face), index == other);
            }
        }
        assert!(!CubeVisibility::Hidden.visible(true));
        assert!(!CubeVisibility::Active.visible(false));
        assert!(CubeVisibility::All.visible(false));
    }

    #[test]
    fn new_control_labels_are_localized() {
        for key in SHADING.iter().chain(PRESETS).chain(NAVIGATION) {
            assert!(Locale::Es.has_translation(key), "{key}");
        }
    }
}
