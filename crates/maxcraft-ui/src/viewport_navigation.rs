//! Bounded navigation of UI grid previews; no camera or scene engine.
use crate::viewport_controls::{ViewKind, ViewState};
use eframe::egui::{Rect, Vec2};
use maxcraft_theme as theme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    #[default]
    None,
    Zoom,
    ZoomAll,
    Pan,
    Orbit,
    OrbitHorizontal,
    OrbitVertical,
    FieldOfView,
    ZoomRegion,
}

impl Mode {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::None => "", Self::Zoom => "Zoom", Self::ZoomAll => "Zoom All", Self::Pan => "Pan View",
            Self::Orbit => "Orbit", Self::OrbitHorizontal => "Orbit Horizontal", Self::OrbitVertical => "Orbit Vertical",
            Self::FieldOfView => "Field of View", Self::ZoomRegion => "Zoom Region",
        }
    }

    pub(crate) fn for_action(key: &str) -> Option<Self> {
        match key {
            "Zoom" => Some(Self::Zoom),
            "Zoom All" => Some(Self::ZoomAll),
            "Pan View" => Some(Self::Pan),
            "Orbit" => Some(Self::Orbit),
            "Orbit Horizontal" => Some(Self::OrbitHorizontal),
            "Orbit Vertical" => Some(Self::OrbitVertical),
            "Field of View" => Some(Self::FieldOfView),
            "Zoom Region" => Some(Self::ZoomRegion),
            _ => None,
        }
    }
}

// Quantized normalized coordinates keep profile serialization deterministic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Pose {
    zoom: i32,
    x: i32,
    y: i32,
    yaw: i32,
    tilt: i32,
    depth: i32,
}

impl Default for Pose {
    fn default() -> Self {
        Self { zoom: 1000, x: 0, y: 0, yaw: 0, tilt: 480, depth: 1000 }
    }
}

impl Pose {
    // Decode the stored fixed-point values directly in double precision for
    // real camera math. Do not widen the rounded f32 preview coordinates.
    // Order: zoom, normalized X/Y offset, yaw, tilt, depth.
    pub(crate) fn camera_components(self) -> [f64; 6] {
        [self.zoom, self.x, self.y, self.yaw, self.tilt, self.depth]
            .map(|value| f64::from(value) / 1000.0)
    }

    pub(crate) fn scale(self) -> f32 { self.zoom as f32 / 1000.0 }
    pub(crate) fn angle(self) -> f32 { self.yaw as f32 / 1000.0 }
    pub(crate) fn tilt(self) -> f32 { self.tilt as f32 / 1000.0 }
    pub(crate) fn depth(self) -> f32 { self.depth as f32 / 1000.0 }
    pub(crate) fn offset(self, extent: f32) -> Vec2 {
        Vec2::new(self.x as f32, self.y as f32) * (extent / 1000.0)
    }

    pub(crate) fn snap(&mut self, direction: [i32; 3]) {
        let [x, y, z] = direction;
        let angle = (y as f32).atan2(x as f32).rem_euclid(std::f32::consts::TAU);
        self.yaw = (angle * 1000.0).round() as i32 % 6284;
        self.tilt = match z { -1 => 250, 1 => 750, _ => 480 };
    }

    // Compose screen-space framing without changing the saved orientation pose.
    pub(crate) fn with_screen(self, screen: Self) -> Self {
        let scale = screen.scale();
        Self {
            zoom: (self.zoom as f32 * scale).round() as i32,
            x: (self.x as f32 * scale).round() as i32 + screen.x,
            y: (self.y as f32 * scale).round() as i32 + screen.y,
            ..self
        }
    }

    pub(crate) fn transform_rect(self, viewport: Rect, content: Rect) -> Rect {
        let extent = viewport.width().min(viewport.height()).max(1.0);
        let center = viewport.center() + (content.center() - viewport.center()) * self.scale() + self.offset(extent);
        Rect::from_center_size(center, content.size() * self.scale())
    }

    pub(crate) fn encode(self) -> String {
        format!("{},{},{},{},{},{}", self.zoom, self.x, self.y, self.yaw, self.tilt, self.depth)
    }

    pub(crate) fn decode(value: &str) -> Option<Self> {
        let mut f = value.split(',');
        let p = Self {
            zoom: f.next()?.parse().ok()?, x: f.next()?.parse().ok()?, y: f.next()?.parse().ok()?,
            yaw: f.next()?.parse().ok()?, tilt: f.next()?.parse().ok()?, depth: f.next()?.parse().ok()?,
        };
        if f.next().is_some() || !(125..=8000).contains(&p.zoom) || !(-4000..=4000).contains(&p.x)
            || !(-4000..=4000).contains(&p.y) || !(0..6284).contains(&p.yaw)
            || !(100..=900).contains(&p.tilt) || !(250..=2000).contains(&p.depth) {
            return None;
        }
        Some(p)
    }

    pub(crate) fn adjust(&mut self, mode: Mode, delta: Vec2, extent: f32) {
        if !delta.x.is_finite() || !delta.y.is_finite() || !extent.is_finite() || extent <= 0.0 { return; }
        match mode {
            Mode::Zoom | Mode::ZoomAll => {
                let factor = (-delta.y * theme::VIEW_ZOOM_SENSITIVITY).clamp(-4.0, 4.0).exp();
                self.zoom = (self.zoom as f32 * factor).round().clamp(125.0, 8000.0) as i32;
            }
            Mode::Pan => {
                self.x = (self.x as f32 + delta.x * 1000.0 / extent).round().clamp(-4000.0, 4000.0) as i32;
                self.y = (self.y as f32 + delta.y * 1000.0 / extent).round().clamp(-4000.0, 4000.0) as i32;
            }
            Mode::Orbit | Mode::OrbitHorizontal | Mode::OrbitVertical => {
                if mode != Mode::OrbitVertical {
                    self.yaw = ((self.yaw as f32 + delta.x * theme::VIEW_ORBIT_SENSITIVITY * 1000.0).round() as i32).rem_euclid(6284);
                }
                if mode != Mode::OrbitHorizontal {
                    self.tilt = (self.tilt as f32 + delta.y * 4.0).round().clamp(100.0, 900.0) as i32;
                }
            }
            Mode::FieldOfView => {
                self.depth = (self.depth as f32 + delta.y * 8.0).round().clamp(250.0, 2000.0) as i32;
            }
            Mode::None | Mode::ZoomRegion => {}
        }
    }

    pub(crate) fn zoom_region(&mut self, viewport: Rect, region: Rect) {
        let extent = viewport.width().min(viewport.height()).max(1.0);
        let previous = self.scale();
        let factor = (viewport.width() / region.width()).min(viewport.height() / region.height());
        self.zoom = (self.zoom as f32 * factor).round().clamp(125.0, 8000.0) as i32;
        let offset = (self.offset(extent) + (viewport.center() - region.center())) * (self.scale() / previous);
        self.x = (offset.x / extent * 1000.0).round().clamp(-4000.0, 4000.0) as i32;
        self.y = (offset.y / extent * 1000.0).round().clamp(-4000.0, 4000.0) as i32;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Snapshot {
    kind: ViewKind,
    pose: Pose,
    screen: Pose,
}

impl Snapshot {
    pub(crate) fn from_view(view: ViewState) -> Self {
        Self { kind: view.kind, pose: view.pose, screen: view.screen_pose }
    }

    pub(crate) fn apply(self, view: &mut ViewState) {
        if view.kind != self.kind { view.set_kind(self.kind); }
        view.pose = self.pose;
        view.screen_pose = self.screen;
    }

    pub(crate) fn encode(self) -> String {
        format!("{}:{}/{}", self.kind.preview_index(), self.pose.encode(), self.screen.encode())
    }

    pub(crate) fn decode(value: &str) -> Option<Self> {
        let (kind, pose) = value.split_once(':')?;
        let (pose, screen) = match pose.split_once('/') {
            Some((pose, screen)) => (Pose::decode(pose)?, Pose::decode(screen)?),
            None => (Pose::decode(pose)?, Pose::default()),
        };
        Some(Self { kind: *ViewKind::OPTIONS.get(kind.parse::<usize>().ok()?)?, pose, screen })
    }
}

// Undo/redo is intentionally session-local and bounded; saved views are persistent.
#[derive(Default)]
pub(crate) struct History {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

impl History {
    pub(crate) fn record(&mut self, value: Snapshot) {
        if self.undo.last() != Some(&value) {
            if self.undo.len() == 32 { self.undo.remove(0); }
            self.undo.push(value);
        }
        self.redo.clear();
    }

    pub(crate) fn undo(&mut self, current: Snapshot) -> Option<Snapshot> {
        while let Some(value) = self.undo.pop() {
            if value != current {
                self.redo.push(current);
                return Some(value);
            }
        }
        None
    }

    pub(crate) fn redo(&mut self, current: Snapshot) -> Option<Snapshot> {
        let value = self.redo.pop()?;
        self.undo.push(current);
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_pose_round_trip_and_invalid_data() {
        let mut pose = Pose::default();
        for _ in 0..100 {
            pose.adjust(Mode::Zoom, Vec2::new(0.0, -100.0), 300.0);
            pose.adjust(Mode::Pan, Vec2::new(100.0, -100.0), 300.0);
            pose.adjust(Mode::Orbit, Vec2::new(-100.0, 100.0), 300.0);
        }
        assert_eq!(pose.scale(), 8.0);
        assert_eq!(Pose::decode(&pose.encode()), Some(pose));
        assert!(Pose::decode("0,0,0,0,480,1000").is_none());
    }

    #[test]
    fn undo_redo_and_saved_view() {
        let mut view = ViewState::new(ViewKind::Perspective);
        let original = Snapshot::from_view(view);
        let mut h = History::default();
        h.record(original);
        view.pose.adjust(Mode::Pan, Vec2::new(20.0, 30.0), 300.0);
        let changed = Snapshot::from_view(view);
        assert_eq!(h.undo(changed), Some(original));
        assert_eq!(h.redo(original), Some(changed));
        assert_eq!(Snapshot::decode(&changed.encode()), Some(changed));
        original.apply(&mut view);
        assert_eq!(Snapshot::from_view(view), original);
    }
}
