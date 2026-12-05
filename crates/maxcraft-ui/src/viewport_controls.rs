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
    pub(crate) screen_mode: bool,
    pub(crate) screen_pose: Pose,
    pub(crate) home_pose: Pose,
    pub(crate) home_screen: Pose,
    pub(crate) cube_reverse: bool,
    pub(crate) visual: crate::viewport_styles::Settings,
    pub(crate) selection: crate::viewport_selection::Settings,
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
            screen_mode: false,
            screen_pose: Pose::default(),
            home_pose: Pose::default(),
            home_screen: Pose::default(),
            cube_reverse: false,
            visual: Default::default(),
            selection: Default::default(),
        }
    }

    pub(crate) fn set_kind(&mut self, kind: ViewKind) {
        if self.kind != kind {
            self.pose = self.pose.reset_direction();
        }
        self.kind = kind;
        self.shading = if kind == ViewKind::Perspective { "Default Shading" } else { "Wireframe" };
    }

    pub(crate) fn reset_home(&mut self) {
        self.set_kind(self.home);
        self.pose = self.home_pose;
        self.screen_pose = self.home_screen;
    }

    pub(crate) fn save_home(&mut self) {
        self.home = self.kind;
        self.home_pose = self.pose;
        self.home_screen = self.screen_pose;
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

// Preserve the first five IDs for existing workspace files.
pub(crate) const SHADING: &[&str] = &[
    "Default Shading", "Wireframe", "Edged Faces", "Clay", "Bounding Box",
    "Realistic", "Shaded", "Consistent Colors", "Hidden Line",
    "Graphite", "Color Pencil", "Ink", "Color Ink", "Acrylic", "Pastel", "Tech",
];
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

// Two complementary projections expose every face, edge and corner.
// Directions are illustrative grid orientations, not a scene camera.
const VERTEX_DIRECTIONS: [[i32; 3]; 7] = [
    [-1, -1, 1], [-1, 1, 1], [1, 1, 1], [1, -1, 1],
    [-1, -1, -1], [1, -1, -1], [1, 1, -1],
];
const EDGES: [(usize, usize); 9] = [
    (0, 1), (1, 2), (2, 3), (3, 0), (0, 4), (3, 5), (2, 6), (4, 5), (5, 6),
];

fn cube_vertices(origin: Pos2, size: f32) -> [Pos2; 7] {
    let [top, right, left] = faces(origin, size);
    [top[0], top[1], top[2], top[3], left[3], right[3], right[2]]
}

fn edge_points(vertices: &[Pos2; 7]) -> [Pos2; 9] {
    EDGES.map(|(a, b)| vertices[a] + (vertices[b] - vertices[a]) * 0.5)
}

fn snap_direction(state: &mut ViewState, direction: [i32; 3]) {
    let sign = if state.cube_reverse { -1 } else { 1 };
    state.set_kind(ViewKind::Orthographic);
    state.pose = state.pose.reset_direction();
    state.pose.snap(direction.map(|value| sign * value));
}

fn orient_cube(state: &mut ViewState, direction: [i32; 3], real: bool) {
    if real {
        let sign = if state.cube_reverse { -1 } else { 1 };
        if let Ok(candidate) = crate::real_viewport::orient(*state, ViewKind::Orthographic, Some(direction.map(|v| sign * v))) {
            *state = candidate;
        }
    } else { snap_direction(state, direction); }
}

pub(crate) fn cube_bounds(viewport: Rect) -> Rect {
    let size = theme::CUBE_SIZE;
    let origin = viewport.right_top() + Vec2::new(-size - theme::CUBE_MARGIN, theme::CUBE_TOP_OFFSET);
    Rect::from_min_size(origin, Vec2::new(size, size + theme::CUBE_BUTTON_HEIGHT))
}
pub(crate) fn orientation_cube(
    ui: &mut egui::Ui,
    viewport: Rect,
    index: usize,
    locale: Locale,
    state: &mut ViewState,
    real: bool,
) -> (bool, Option<Snapshot>) {
    let size = theme::CUBE_SIZE;
    if viewport.width() < size * 2.0 || viewport.height() < size * 2.0 {
        return (false, None);
    }
    let origin = viewport.right_top() + Vec2::new(-size - theme::CUBE_MARGIN, theme::CUBE_TOP_OFFSET);
    let bounds = Rect::from_min_size(origin, Vec2::splat(size));
    let response = ui.interact(bounds, ui.id().with(("orientation_cube", index)), egui::Sense::click_and_drag());
    let before = Snapshot::from_view(*state);
    let mut record = None;
    if response.drag_started_by(egui::PointerButton::Primary) { record = Some(before); }
    if response.dragged_by(egui::PointerButton::Primary) {
        let delta = ui.input(|input| input.pointer.delta());
        if real {
            if let Ok(candidate) = crate::real_viewport::navigate(*state, crate::viewport_navigation::Mode::Orbit, delta, viewport) {
                *state = candidate;
            }
        } else {
            if !matches!(state.kind, ViewKind::Perspective | ViewKind::Orthographic) { state.set_kind(ViewKind::Orthographic); }
            state.pose.adjust(crate::viewport_navigation::Mode::Orbit, delta, size);
        }
    }
    let hovered = response.hover_pos();
    let clicked = if response.clicked() { response.interact_pointer_pos() } else { None };
    let kinds = if state.cube_reverse { [ViewKind::Bottom, ViewKind::Back, ViewKind::Right] } else { [ViewKind::Top, ViewKind::Front, ViewKind::Left] };
    let vertices = cube_vertices(origin, size);
    let edges = edge_points(&vertices);
    let radius = theme::CUBE_TARGET_RADIUS;
    let corner_hit = clicked.and_then(|point| vertices.iter().position(|v| point.distance(*v) <= radius));
    let edge_hit = clicked.and_then(|point| edges.iter().position(|v| point.distance(*v) <= radius));
    if let Some(i) = corner_hit {
        orient_cube(state, VERTEX_DIRECTIONS[i], real);
    } else if let Some(i) = edge_hit {
        let (a, b) = EDGES[i];
        let direction = std::array::from_fn(|axis| (VERTEX_DIRECTIONS[a][axis] + VERTEX_DIRECTIONS[b][axis]) / 2);
        orient_cube(state, direction, real);
    }
    let colors = [theme::CUBE_TOP, theme::CUBE_FRONT, theme::CUBE_SIDE];
    let painter = ui.painter_at(viewport);
    for (i, polygon) in faces(origin, size).into_iter().enumerate() {
        let kind = kinds[i];
        let hot = hovered.is_some_and(|point| inside(point, &polygon));
        if corner_hit.is_none() && edge_hit.is_none() && clicked.is_some_and(|point| inside(point, &polygon)) {
            if real {
                if let Ok(candidate) = crate::real_viewport::orient(*state, kind, None) { *state = candidate; }
            } else { state.set_kind(kind); }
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
    // Draw discrete targets so face clicks and edge/corner clicks are distinguishable.
    for point in edges {
        let hot = hovered.is_some_and(|p| p.distance(point) <= radius);
        painter.circle_filled(point, radius * 0.62, if hot { theme::CUBE_HOVER } else { theme::CUBE_OUTLINE });
    }
    for point in vertices {
        let hot = hovered.is_some_and(|p| p.distance(point) <= radius);
        painter.rect_filled(Rect::from_center_size(point, Vec2::splat(radius * 1.15)), 0.0,
            if hot { theme::CUBE_HOVER } else { theme::CUBE_OUTLINE });
    }
    let mut activated = response.clicked() || response.dragged_by(egui::PointerButton::Primary);
    if response.clicked() && before != Snapshot::from_view(*state) { record = Some(before); }
    response.on_hover_text(locale.text("Orientation Cube"));
    // A separate row keeps Home and opposite-face controls reachable by trackpad.
    let row = Rect::from_min_size(bounds.left_bottom(), Vec2::new(size, theme::CUBE_BUTTON_HEIGHT));
    let mut controls = ui.new_child(egui::UiBuilder::new().id_salt(("cube_buttons", index))
        .max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
    controls.set_clip_rect(viewport.intersect(ui.clip_rect()));
    controls.spacing_mut().item_spacing.x = 1.0;
    if controls.small_button("⌂").on_hover_text(locale.text("Home")).clicked() {
        let before = Snapshot::from_view(*state);
        state.reset_home();
        if before != Snapshot::from_view(*state) { record = Some(before); }
        activated = true;
    }
    if controls.small_button("↔").on_hover_text(locale.text("Opposite Cube Faces")).clicked() {
        state.cube_reverse = !state.cube_reverse;
        activated = true;
    }
    (activated, record)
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
    fn cube_complementary_targets_are_distinct() {
        let vertices = cube_vertices(Pos2::ZERO, 66.0);
        let edges = edge_points(&vertices);
        for (i, a) in vertices.iter().enumerate() {
            assert!(vertices.iter().skip(i + 1).all(|b| a.distance(*b) > 1.0));
            assert!(edges.iter().all(|b| a.distance(*b) > 1.0));
        }
        for (i, a) in edges.iter().enumerate() {
            assert!(edges.iter().skip(i + 1).all(|b| a.distance(*b) > 1.0));
        }
        let mut view = ViewState::new(ViewKind::Top);
        snap_direction(&mut view, VERTEX_DIRECTIONS[0]);
        let first = view.pose;
        view.cube_reverse = true;
        snap_direction(&mut view, VERTEX_DIRECTIONS[0]);
        assert_ne!(view.pose, first);
        assert_eq!(view.kind, ViewKind::Orthographic);
    }

    #[test]
    fn new_control_labels_are_localized() {
        for key in SHADING.iter().chain(PRESETS).chain(NAVIGATION) {
            assert!(Locale::Es.has_translation(key), "{key}");
        }
    }
}
