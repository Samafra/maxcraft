//! Persisted navigation poses and bounded per-view history; legacy sample controls remain supported.
use crate::viewport_controls::{ViewKind, ViewState};
use eframe::egui::{Rect, Vec2};
use maxcraft_theme as theme;
use maxcraft_core::Vec3;
use maxcraft_viewport::Framing;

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
    // Finite f64 values stored by bits so persisted preferences retain Eq.
    framing: Option<[u64; 4]>,
    // Exact real oblique direction and reference lens for independent FOV.
    direction: Option<[u64; 3]>,
    lens_reference: Option<i32>,
}

impl Default for Pose {
    fn default() -> Self {
        Self { zoom: 1000, x: 0, y: 0, yaw: 0, tilt: 480, depth: 1000, framing: None, direction: None, lens_reference: None }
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

    // Only the real-scene adapter consumes this optional world-space frame.
    pub(crate) fn framing(self) -> Option<Framing> {
        let [x, y, z, span] = self.framing?.map(f64::from_bits);
        Framing::new(Vec3::new(x, y, z).ok()?, span).ok()
    }

    pub(crate) fn set_framing(&mut self, frame: Framing) {
        let [x, y, z] = frame.center().to_array();
        self.framing = Some([x, y, z, frame.span()].map(f64::to_bits));
        self.zoom = 1000;
        self.x = 0;
        self.y = 0;
        self.lens_reference = None;
    }

    // Bake a world pan into the persistent target without changing zoom or lens.
    pub(crate) fn set_target(&mut self, frame: Framing) {
        let [x, y, z] = frame.center().to_array();
        self.framing = Some([x, y, z, frame.span()].map(f64::to_bits));
        self.x = 0;
        self.y = 0;
    }

    pub(crate) fn direction(self) -> Option<Vec3> {
        Vec3::from_array(self.direction?.map(f64::from_bits)).ok()
    }

    pub(crate) fn set_direction(&mut self, direction: Vec3) {
        self.direction = Some(direction.to_array().map(f64::to_bits));
    }

    pub(crate) fn reference_depth(self) -> f64 {
        f64::from(self.lens_reference.unwrap_or(self.depth)) / 1000.0
    }

    pub(crate) fn lock_lens_distance(&mut self) {
        if self.lens_reference.is_none() {
            self.lens_reference = Some(self.depth);
        }
    }

    /// Migration into the preview bank keeps legacy relative values only.
    pub(crate) fn sample_only(self) -> Self {
        Self { framing: None, direction: None, lens_reference: None, ..self }
    }

    // Retain the fitted world target and scale when changing view direction.
    // The existing preview pose still resets exactly as before without a frame.
    pub(crate) fn reset_direction(self) -> Self {
        Self { framing: self.framing, ..Self::default() }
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
        let legacy = format!("{},{},{},{},{},{}", self.zoom, self.x, self.y, self.yaw, self.tilt, self.depth);
        if let Some(frame) = self.framing() {
            let [x, y, z] = frame.center().to_array();
            let framed = format!("{legacy},{x},{y},{z},{}", frame.span());
            if self.direction.is_none() && self.lens_reference.is_none() {
                framed
            } else {
                let direction = self.direction().map_or_else(|| "-".to_owned(), |d| {
                    format!("{},{},{}", d.x(), d.y(), d.z())
                });
                format!("{framed},r,{},{}", self.lens_reference.unwrap_or(0), direction)
            }
        } else {
            legacy
        }
    }

    pub(crate) fn decode(value: &str) -> Option<Self> {
        let mut f = value.split(',');
        let mut p = Self {
            zoom: f.next()?.parse().ok()?, x: f.next()?.parse().ok()?, y: f.next()?.parse().ok()?,
            yaw: f.next()?.parse().ok()?, tilt: f.next()?.parse().ok()?, depth: f.next()?.parse().ok()?,
            framing: None,
            direction: None,
            lens_reference: None,
        };
        // Old records end after six integers. New optional values use the
        // existing comma-separated format (including saved/home poses).
        if let Some(x) = f.next() {
            let center = Vec3::new(x.parse().ok()?, f.next()?.parse().ok()?, f.next()?.parse().ok()?).ok()?;
            let frame = Framing::new(center, f.next()?.parse().ok()?).ok()?;
            let [x, y, z] = frame.center().to_array();
            p.framing = Some([x, y, z, frame.span()].map(f64::to_bits));
            if let Some(tag) = f.next() {
                if tag != "r" { return None; }
                let lens: i32 = f.next()?.parse().ok()?;
                if lens != 0 {
                    if !(250..=2000).contains(&lens) { return None; }
                    p.lens_reference = Some(lens);
                }
                let first = f.next()?;
                if first != "-" {
                    let direction = Vec3::new(first.parse().ok()?, f.next()?.parse().ok()?, f.next()?.parse().ok()?).ok()?;
                    if (direction.length().ok()? - 1.0).abs() > 1e-10 || direction.x().hypot(direction.y()) <= 1e-12 {
                        return None;
                    }
                    p.set_direction(direction);
                }
            }
        }
        if f.next().is_some() || !(125..=8000).contains(&p.zoom) || !(-4000..=4000).contains(&p.x)
            || !(-4000..=4000).contains(&p.y) || !(0..6284).contains(&p.yaw)
            || !(100..=900).contains(&p.tilt) || !(250..=2000).contains(&p.depth) {
            return None;
        }
        Some(p)
    }

    pub(crate) fn zoom_by(&mut self, factor: f64) {
        if factor.is_finite() && factor > 0.0 {
            self.zoom = (f64::from(self.zoom) * factor).round().clamp(125.0, 8000.0) as i32;
        }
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

    /// Screen zoom about the viewport center. Scale the already-applied pan
    /// with the actual bounded zoom factor; optical pose is not touched.
    pub(crate) fn zoom_screen(&mut self, delta: Vec2, extent: f32) {
        let old = self.zoom;
        self.adjust(Mode::Zoom, delta, extent);
        let ratio = f64::from(self.zoom) / f64::from(old);
        self.x = (f64::from(self.x) * ratio).round().clamp(-4000.0, 4000.0) as i32;
        self.y = (f64::from(self.y) * ratio).round().clamp(-4000.0, 4000.0) as i32;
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

/// Navigation-only bank. Display filters, backgrounds, grids and layout
/// are intentionally common to both sources. Shading is banked so switching
/// a real camera orientation cannot reset the sample visual style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CameraState {
    current: Snapshot,
    home: Snapshot,
    saved: Option<Snapshot>,
    screen_mode: bool,
    cube_reverse: bool,
    shading: &'static str,
}

impl CameraState {
    pub(crate) fn from_view(view: ViewState) -> Self {
        Self {
            current: Snapshot::from_view(view),
            home: Snapshot { kind: view.home, pose: view.home_pose, screen: view.home_screen },
            saved: view.saved,
            screen_mode: view.screen_mode,
            cube_reverse: view.cube_reverse,
            shading: view.shading,
        }
    }

    pub(crate) fn apply(self, view: &mut ViewState) {
        // Direct assignment deliberately avoids set_kind's reset side effects.
        view.kind = self.current.kind;
        view.pose = self.current.pose;
        view.screen_pose = self.current.screen;
        view.home = self.home.kind;
        view.home_pose = self.home.pose;
        view.home_screen = self.home.screen;
        view.saved = self.saved;
        view.screen_mode = self.screen_mode;
        view.cube_reverse = self.cube_reverse;
        view.shading = self.shading;
    }

    /// Older preferences stored one shared bank. Retain the real pose as-is;
    /// initialize preview navigation from its legacy relative components.
    pub(crate) fn legacy_sample(view: ViewState) -> Self {
        let mut camera = Self::from_view(view);
        let strip = |s: Snapshot| Snapshot { pose: s.pose.sample_only(), screen: s.screen.sample_only(), ..s };
        camera.current = strip(camera.current);
        camera.home = strip(camera.home);
        camera.saved = camera.saved.map(strip);
        camera
    }

    pub(crate) fn encode(self) -> String {
        let saved = self.saved.map_or_else(|| "-".to_owned(), Snapshot::encode);
        let shading = crate::viewport_controls::SHADING.iter().position(|key| *key == self.shading).unwrap_or(0);
        format!("{}!{}!{}!{}!{}!{}", self.current.encode(), self.home.encode(), saved,
            u8::from(self.screen_mode), u8::from(self.cube_reverse), shading)
    }

    pub(crate) fn decode(value: &str) -> Option<Self> {
        fn flag(value: &str) -> Option<bool> {
            match value { "0" => Some(false), "1" => Some(true), _ => None }
        }
        let mut fields = value.split('!');
        let current = Snapshot::decode(fields.next()?)?;
        let home = Snapshot::decode(fields.next()?)?;
        let saved = match fields.next()? {
            "-" => None,
            value => Some(Snapshot::decode(value)?),
        };
        let screen_mode = flag(fields.next()?)?;
        let cube_reverse = flag(fields.next()?)?;
        let shading = *crate::viewport_controls::SHADING.get(fields.next()?.parse::<usize>().ok()?)?;
        if fields.next().is_some() { return None; }
        let camera = Self { current, home, saved, screen_mode, cube_reverse, shading };
        // This serialized bank is for the preview source only. Reject world
        // anchors, exact 3D directions and optical reference lenses.
        let mut view = ViewState::new(current.kind);
        camera.apply(&mut view);
        if Self::legacy_sample(view) != camera { return None; }
        Some(camera)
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
    fn framing_round_trip_preserves_legacy_and_rejects_bad_suffixes() {
        let legacy = "1000,0,0,0,480,1000";
        assert_eq!(Pose::decode(legacy), Some(Pose::default()));
        assert_eq!(Pose::default().encode(), legacy);
        let mut pose = Pose::default();
        pose.set_framing(Framing::new(Vec3::new(-1234.5, 0.125, 1e8).unwrap(), 25.75).unwrap());
        pose.adjust(Mode::Pan, Vec2::new(30.0, -40.0), 400.0);
        assert_eq!(Pose::decode(&pose.encode()), Some(pose));
        for suffix in [",1,2,3", ",NaN,0,0,1", ",0,0,0,0", ",0,0,0,inf", ",0,0,0,1,extra"] {
            assert!(Pose::decode(&format!("{legacy}{suffix}")).is_none());
        }
    }

    #[test]
    fn framing_survives_history_home_saved_and_preferences() {
        let mut view = ViewState::new(ViewKind::Perspective);
        let before = Snapshot::from_view(view);
        let mut history = History::default();
        history.record(before);
        let frame = Framing::new(Vec3::new(1000.0, -20.0, 7.0).unwrap(), 30.0).unwrap();
        view.pose.set_framing(frame);
        let fitted = Snapshot::from_view(view);
        view.save_home();
        view.saved = Some(fitted);
        let preferences = crate::viewport_configuration::Preferences {
            views: [view, ViewState::new(ViewKind::Front), ViewState::new(ViewKind::Left), ViewState::new(ViewKind::Top)],
            ..Default::default()
        };
        assert_eq!(crate::viewport_configuration::Preferences::decode(&preferences.encode()), Some(preferences));
        view.set_kind(ViewKind::Top);
        assert_eq!(view.pose.framing(), Some(frame));
        view.reset_home();
        assert_eq!(Snapshot::from_view(view), fitted);
        assert_eq!(history.undo(fitted), Some(before));
        before.apply(&mut view);
        assert!(view.pose.framing().is_none());
        assert_eq!(history.redo(before), Some(fitted));
        fitted.apply(&mut view);
        assert_eq!(view.pose.framing(), Some(frame));
        assert_eq!(Snapshot::decode(&fitted.encode()), Some(fitted));
    }

    #[test]
    fn advanced_pose_round_trip_and_invalid_direction() {
        let mut pose = Pose::default();
        pose.set_target(Framing::new(Vec3::new(50.0, 100.0, -20.0).unwrap(), 10.0).unwrap());
        pose.set_direction(Vec3::new(1.0, 1.0, 1.0).unwrap().normalized().unwrap());
        pose.lock_lens_distance();
        pose.adjust(Mode::FieldOfView, Vec2::new(0.0, 50.0), 400.0);
        assert_eq!(pose.reference_depth(), 1.0);
        assert_eq!(Pose::decode(&pose.encode()), Some(pose));
        let legacy = "1000,0,0,0,480,1000,0,0,0,10";
        for suffix in [",r,1000,0,0,1", ",r,1000,0,0,0", ",r,1000,NaN,0,0", ",r,2001,-", ",r,1000,-,extra"] {
            assert!(Pose::decode(&format!("{legacy}{suffix}")).is_none());
        }
    }

    #[test]
    fn sample_bank_migration_strips_only_real_fields() {
        let mut view = ViewState::new(ViewKind::Perspective);
        view.pose.set_framing(Framing::new(Vec3::new(100.0, 20.0, 30.0).unwrap(), 25.0).unwrap());
        view.pose.set_direction(Vec3::new(1.0, 1.0, 1.0).unwrap().normalized().unwrap());
        view.pose.lock_lens_distance();
        view.pose.adjust(Mode::Pan, Vec2::new(40.0, 20.0), 400.0);
        view.screen_mode = true;
        view.cube_reverse = true;
        view.shading = "Graphite";
        view.save_home();
        view.saved = Some(Snapshot::from_view(view));
        let original = view;
        let bank = CameraState::legacy_sample(view);
        assert_eq!(CameraState::decode(&bank.encode()), Some(bank));
        bank.apply(&mut view);
        assert_eq!(view.pose.camera_components(), original.pose.camera_components());
        assert!(view.pose.framing().is_none());
        assert!(view.pose.direction().is_none());
        assert!(view.home_pose.framing().is_none());
        assert!(view.saved.unwrap().pose.framing().is_none());
        assert!(view.screen_mode && view.cube_reverse);
        assert_eq!(view.shading, "Graphite");
        assert!(CameraState::decode(&CameraState::from_view(original).encode()).is_none());
    }

    #[test]
    fn sample_bank_rejects_bad_flags_shading_and_trailing_fields() {
        let bank = CameraState::from_view(ViewState::new(ViewKind::Top));
        let encoded = bank.encode();
        assert_eq!(CameraState::decode(&encoded), Some(bank));
        assert!(CameraState::decode(&format!("{encoded}!extra")).is_none());
        let prefix = encoded.rsplitn(4, '!').last().unwrap();
        for suffix in ["!2!0!1", "!0!9!1", "!0!0!999"] {
            assert!(CameraState::decode(&format!("{prefix}{suffix}")).is_none());
        }
    }

    #[test]
    fn screen_zoom_scales_pan_with_actual_bounded_factor() {
        let mut pose = Pose::default();
        pose.adjust(Mode::Pan, Vec2::new(40.0, 20.0), 400.0);
        pose.zoom_screen(Vec2::new(0.0, -10000.0), 400.0);
        assert_eq!(pose.camera_components()[..3], [8.0, 0.8, 0.4]);
        pose.zoom_screen(Vec2::new(0.0, -10000.0), 400.0);
        assert_eq!(pose.camera_components()[..3], [8.0, 0.8, 0.4]);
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
