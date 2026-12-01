//! UI-only viewport geometry and validated, locale-independent persistence.
use eframe::egui::{self, Pos2, Rect};
use maxcraft_theme as theme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum LayoutKind {
    Single,
    Vertical,
    Horizontal,
    #[default]
    Quad,
    Left,
    Right,
    Top,
    Bottom,
}

impl LayoutKind {
    pub(crate) const ALL: [Self; 8] = [
        Self::Single, Self::Vertical, Self::Horizontal, Self::Quad,
        Self::Left, Self::Right, Self::Top, Self::Bottom,
    ];

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Single => "Single Viewport",
            Self::Vertical => "Two Vertical Viewports",
            Self::Horizontal => "Two Horizontal Viewports",
            Self::Quad => "Four Viewports",
            Self::Left => "Three Viewports Left",
            Self::Right => "Three Viewports Right",
            Self::Top => "Three Viewports Top",
            Self::Bottom => "Three Viewports Bottom",
        }
    }

    // Keep Perspective (index 3) available in every arrangement.
    pub(crate) fn indices(self) -> &'static [usize] {
        match self {
            Self::Single => &[3],
            Self::Vertical | Self::Horizontal => &[0, 3],
            Self::Quad => &[0, 1, 2, 3],
            _ => &[0, 1, 3],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ViewportLayout {
    pub(crate) kind: LayoutKind,
    // Integer thousandths avoid floating-point persistence drift.
    x: u16,
    y: u16,
}

impl Default for ViewportLayout {
    fn default() -> Self {
        Self { kind: LayoutKind::Quad, x: 500, y: 500 }
    }
}

impl ViewportLayout {
    pub(crate) fn for_kind(kind: LayoutKind) -> Self {
        Self { kind, ..Self::default() }
    }

    /// Restore equal divider proportions without changing the selected arrangement.
    pub(crate) fn reset_dividers(self) -> Self {
        Self { kind: self.kind, ..Self::default() }
    }

    pub(crate) fn encode(self) -> String {
        format!("{},{},{}", self.kind as u8, self.x, self.y)
    }

    pub(crate) fn decode(value: &str) -> Option<Self> {
        let mut fields = value.split(',');
        let kind = *LayoutKind::ALL.get(fields.next()?.parse::<usize>().ok()?)?;
        let x = fields.next()?.parse().ok()?;
        let y = fields.next()?.parse().ok()?;
        if fields.next().is_some() || !(200..=800).contains(&x) || !(200..=800).contains(&y) {
            return None;
        }
        Some(Self { kind, x, y })
    }

    // On small windows reduce the effective minimum instead of producing negative rectangles.
    fn split(size: f32, ratio: u16) -> f32 {
        let minimum = theme::VIEW_MIN_SIZE.min(size * 0.5);
        (size * f32::from(ratio) / 1000.0).clamp(minimum, size - minimum)
    }

    fn coordinates(self, rect: Rect) -> (f32, f32, f32, f32) {
        let gx = theme::VIEW_SPLITTER_WIDTH.min(rect.width().max(0.0));
        let gy = theme::VIEW_SPLITTER_WIDTH.min(rect.height().max(0.0));
        let x = rect.left() + Self::split((rect.width() - gx).max(0.0), self.x);
        let y = rect.top() + Self::split((rect.height() - gy).max(0.0), self.y);
        (x, y, gx, gy)
    }

    pub(crate) fn regions(self, rect: Rect) -> Vec<(usize, Rect)> {
        let (x, y, gx, gy) = self.coordinates(rect);
        let r = |l, t, right, bottom| Rect::from_min_max(Pos2::new(l, t), Pos2::new(right, bottom));
        let (l, t, right, bottom) = (rect.left(), rect.top(), rect.right(), rect.bottom());
        let tl = r(l, t, x, y);
        let tr = r(x + gx, t, right, y);
        let bl = r(l, y + gy, x, bottom);
        let br = r(x + gx, y + gy, right, bottom);
        let left = r(l, t, x, bottom);
        let right_half = r(x + gx, t, right, bottom);
        let top = r(l, t, right, y);
        let lower = r(l, y + gy, right, bottom);
        match self.kind {
            LayoutKind::Single => vec![(3, rect)],
            LayoutKind::Vertical => vec![(0, left), (3, right_half)],
            LayoutKind::Horizontal => vec![(0, top), (3, lower)],
            LayoutKind::Quad => vec![(0, tl), (1, tr), (2, bl), (3, br)],
            LayoutKind::Left => vec![(3, left), (0, tr), (1, br)],
            LayoutKind::Right => vec![(0, tl), (1, bl), (3, right_half)],
            LayoutKind::Top => vec![(3, top), (0, bl), (1, br)],
            LayoutKind::Bottom => vec![(0, tl), (1, tr), (3, lower)],
        }
    }

    pub(crate) fn resize(&mut self, ui: &mut egui::Ui, rect: Rect, unlocked: bool) {
        let (x, y, gx, gy) = self.coordinates(rect);
        let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
        let area = |l, t, r, b| Rect::from_min_max(Pos2::new(l, t), Pos2::new(r, b));
        let vertical = match self.kind {
            LayoutKind::Single | LayoutKind::Horizontal => None,
            LayoutKind::Top => Some(area(x, y + gy, x + gx, b)),
            LayoutKind::Bottom => Some(area(x, t, x + gx, y)),
            _ => Some(area(x, t, x + gx, b)),
        };
        let horizontal = match self.kind {
            LayoutKind::Single | LayoutKind::Vertical => None,
            LayoutKind::Left => Some(area(x + gx, y, r, y + gy)),
            LayoutKind::Right => Some(area(l, y, x, y + gy)),
            LayoutKind::Quad => Some(area(l, y, r, y + gy)),
            _ => Some(area(l, y, r, y + gy)),
        };
        for (vertical, region) in [(true, vertical), (false, horizontal)] {
            let Some(region) = region else { continue; };
            let response = ui.interact(region, ui.id().with(("viewport_splitter", vertical)), if unlocked { egui::Sense::drag() } else { egui::Sense::hover() });
            let color = if response.hovered() && unlocked { ui.visuals().widgets.hovered.bg_fill } else { ui.visuals().widgets.inactive.bg_fill };
            ui.painter().rect_filled(region, 0.0, color);
            if unlocked {
                let response = response.on_hover_cursor(if vertical { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical });
                // Absolute pointer position, never accumulated drag_delta on each frame.
                if response.dragged() && ui.input(|input| input.pointer.primary_down()) {
                    if let Some(pos) = response.interact_pointer_pos() {
                        let (offset, available, ratio) = if vertical {
                            (pos.x - l - gx * 0.5, rect.width() - gx, &mut self.x)
                        } else {
                            (pos.y - t - gy * 0.5, rect.height() - gy, &mut self.y)
                        };
                        if available > 0.0 {
                            *ratio = (offset / available * 1000.0).round().clamp(200.0, 800.0) as u16;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_cover_only_valid_nonoverlapping_regions() {
        for kind in LayoutKind::ALL {
            for size in [0.0, 20.0, 200.0, 900.0] {
                let layout = ViewportLayout { kind, x: 200, y: 800 };
                let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(size, size));
                let regions = layout.regions(rect);
                assert_eq!(regions.len(), kind.indices().len());
                for (i, (index, region)) in regions.iter().enumerate() {
                    assert!(kind.indices().contains(index));
                    assert!(region.width() >= 0.0 && region.height() >= 0.0);
                    assert!(rect.contains(region.min) && rect.contains(region.max));
                    for (_, other) in regions.iter().skip(i + 1) {
                        let overlap = region.intersect(*other);
                        assert!(overlap.width() <= 0.0 || overlap.height() <= 0.0);
                    }
                }
                assert_eq!(ViewportLayout::decode(&layout.encode()), Some(layout));
            }
        }
    }

    #[test]
    fn reset_dividers_preserves_arrangement() {
        for kind in LayoutKind::ALL {
            let layout = ViewportLayout { kind, x: 200, y: 800 };
            assert_eq!(layout.reset_dividers(), ViewportLayout { kind, x: 500, y: 500 });
        }
    }

    #[test]
    fn invalid_layout_storage_is_rejected() {
        for value in ["", "8,500,500", "3,199,500", "3,500,801", "3,500,500,0"] {
            assert!(ViewportLayout::decode(value).is_none());
        }
    }
}
