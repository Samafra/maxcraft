//! Workspace layout state, independent of egui and scene engines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Placement {
    Left,
    Right,
    Floating,
}

impl Placement {
    fn code(self) -> &'static str {
        match self {
            Self::Left => "L",
            Self::Right => "R",
            Self::Floating => "F",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "L" => Some(Self::Left),
            "R" => Some(Self::Right),
            "F" => Some(Self::Floating),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DockPanel {
    Explorer,
    Command,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Layout {
    explorer: Placement,
    command: Placement,
    visible: [bool; 5],
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            explorer: Placement::Left,
            command: Placement::Right,
            visible: [true, false, true, true, true],
        }
    }
}

impl Layout {
    fn encode(self) -> String {
        let flags: String = self.visible.into_iter().map(|v| if v { '1' } else { '0' }).collect();
        format!("{},{},{}", self.explorer.code(), self.command.code(), flags)
    }

    fn decode(value: &str) -> Option<Self> {
        let mut fields = value.split(',');
        let explorer = Placement::parse(fields.next()?)?;
        let command = Placement::parse(fields.next()?)?;
        let flags = fields.next()?.as_bytes();
        if fields.next().is_some() || flags.len() != 5 || !flags.iter().all(|&b| matches!(b, b'0' | b'1')) {
            return None;
        }
        Some(Self {
            explorer,
            command,
            visible: std::array::from_fn(|i| flags[i] == b'1'),
        })
    }
}

#[derive(Default)]
pub(crate) struct Docking {
    layout: Layout,
    saved: Layout,
    locked: bool,
    dragging: Option<DockPanel>,
}

impl Docking {
    pub(crate) fn encode(&self, visible: [bool; 5]) -> String {
        let active = Layout { visible, ..self.layout };
        format!("maxcraft-layout-v1;{};{};{}", active.encode(), self.saved.encode(), if self.locked { "1" } else { "0" })
    }

    pub(crate) fn decode(value: &str) -> Option<(Self, [bool; 5])> {
        let mut fields = value.trim().split(';');
        if fields.next()? != "maxcraft-layout-v1" {
            return None;
        }
        let layout = Layout::decode(fields.next()?)?;
        let saved = Layout::decode(fields.next()?)?;
        let locked = match fields.next()? {
            "0" => false,
            "1" => true,
            _ => return None,
        };
        if fields.next().is_some() {
            return None;
        }
        Some((Self { layout, saved, locked, dragging: None }, layout.visible))
    }

    pub(crate) fn begin_drag(&mut self, panel: DockPanel) {
        if !self.locked {
            self.dragging = Some(panel);
        }
    }

    pub(crate) fn dragging(&self) -> bool {
        self.dragging.is_some()
    }

    pub(crate) fn cancel_drag(&mut self) {
        self.dragging = None;
    }

    pub(crate) fn finish_drag(&mut self, placement: Placement, visible: &mut [bool; 5]) {
        if let Some(panel) = self.dragging.take() {
            let key = match (panel, placement) {
                (DockPanel::Explorer, Placement::Left) => "Dock Scene Explorer Left",
                (DockPanel::Explorer, Placement::Right) => "Dock Scene Explorer Right",
                (DockPanel::Explorer, Placement::Floating) => "Float Scene Explorer",
                (DockPanel::Command, Placement::Left) => "Dock Command Panel Left",
                (DockPanel::Command, Placement::Right) => "Dock Command Panel Right",
                (DockPanel::Command, Placement::Floating) => "Float Command Panel",
            };
            self.action(key, visible);
        }
    }

    pub(crate) fn explorer(&self) -> Placement {
        self.layout.explorer
    }

    pub(crate) fn command(&self) -> Placement {
        self.layout.command
    }

    pub(crate) fn locked(&self) -> bool {
        self.locked
    }

    pub(crate) fn checked(&self, key: &str) -> Option<bool> {
        match key {
            "Dock Scene Explorer Left" => Some(self.explorer() == Placement::Left),
            "Dock Scene Explorer Right" => Some(self.explorer() == Placement::Right),
            "Float Scene Explorer" => Some(self.explorer() == Placement::Floating),
            "Dock Command Panel Left" => Some(self.command() == Placement::Left),
            "Dock Command Panel Right" => Some(self.command() == Placement::Right),
            "Float Command Panel" => Some(self.command() == Placement::Floating),
            "Lock UI Layout" => Some(self.locked),
            _ => None,
        }
    }

    pub(crate) fn action(&mut self, key: &str, visible: &mut [bool; 5]) -> bool {
        match key {
            "Lock UI Layout" => {
                self.locked = !self.locked;
                self.cancel_drag();
            }
            "Save Session Workspace" => {
                self.saved = Layout { visible: *visible, ..self.layout };
            }
            "Restore Session Workspace" | "Restore Default Workspace" => {
                if !self.locked {
                    self.layout = if key == "Restore Session Workspace" {
                        self.saved
                    } else {
                        Layout::default()
                    };
                    *visible = self.layout.visible;
                }
            }
            "Dock Scene Explorer Left" | "Dock Scene Explorer Right" | "Float Scene Explorer" => {
                if !self.locked {
                    self.layout.explorer = match key {
                        "Dock Scene Explorer Left" => Placement::Left,
                        "Dock Scene Explorer Right" => Placement::Right,
                        _ => Placement::Floating,
                    };
                    visible[2] = true;
                }
            }
            "Dock Command Panel Left" | "Dock Command Panel Right" | "Float Command Panel" => {
                if !self.locked {
                    self.layout.command = match key {
                        "Dock Command Panel Left" => Placement::Left,
                        "Dock Command Panel Right" => Placement::Right,
                        _ => Placement::Floating,
                    };
                    visible[3] = true;
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_restores_saved_and_default_placements_and_visibility() {
        let mut d = Docking::default();
        let mut visible = Layout::default().visible;
        assert!(d.action("Float Scene Explorer", &mut visible));
        assert!(d.action("Dock Command Panel Left", &mut visible));
        visible[1] = true;
        visible[3] = false;
        assert!(d.action("Save Session Workspace", &mut visible));
        assert!(d.action("Restore Default Workspace", &mut visible));
        assert_eq!(d.explorer(), Placement::Left);
        assert_eq!(d.command(), Placement::Right);
        assert_eq!(visible, Layout::default().visible);
        assert!(d.action("Restore Session Workspace", &mut visible));
        assert_eq!(d.explorer(), Placement::Floating);
        assert_eq!(d.command(), Placement::Left);
        assert_eq!(visible, [true, true, true, false, true]);
    }

    #[test]
    fn drag_requires_start_and_respects_cancel_and_lock() {
        let mut d = Docking::default();
        let mut visible = Layout::default().visible;
        d.finish_drag(Placement::Left, &mut visible);
        assert_eq!(d.command(), Placement::Right);
        d.begin_drag(DockPanel::Command);
        d.cancel_drag();
        d.finish_drag(Placement::Left, &mut visible);
        assert_eq!(d.command(), Placement::Right);
        d.begin_drag(DockPanel::Command);
        d.finish_drag(Placement::Left, &mut visible);
        assert_eq!(d.command(), Placement::Left);
        d.action("Lock UI Layout", &mut visible);
        d.begin_drag(DockPanel::Explorer);
        assert!(!d.dragging());
        d.finish_drag(Placement::Floating, &mut visible);
        assert_eq!(d.explorer(), Placement::Left);
    }

    #[test]
    fn persisted_layout_round_trips_and_invalid_data_is_rejected() {
        let mut d = Docking::default();
        let mut visible = Layout::default().visible;
        d.action("Float Command Panel", &mut visible);
        visible[0] = false;
        d.action("Save Session Workspace", &mut visible);
        d.action("Dock Command Panel Left", &mut visible);
        d.action("Lock UI Layout", &mut visible);
        let encoded = d.encode(visible);
        let (mut restored, mut flags) = Docking::decode(&encoded).unwrap();
        assert_eq!(restored.encode(flags), encoded);
        assert!(restored.locked());
        restored.action("Lock UI Layout", &mut flags);
        restored.action("Restore Session Workspace", &mut flags);
        assert_eq!(restored.command(), Placement::Floating);
        assert!(!flags[0]);
        for invalid in ["", "maxcraft-layout-v2;L,R,10111;L,R,10111;0", "maxcraft-layout-v1;L,R,1011;L,R,10111;0", "maxcraft-layout-v1;L,R,10111;L,R,10111;2", "maxcraft-layout-v1;X,R,10111;L,R,10111;0"] {
            assert!(Docking::decode(invalid).is_none());
        }
    }

    #[test]
    fn lock_blocks_placement_changes_and_restoration() {
        let mut d = Docking::default();
        let mut visible = Layout::default().visible;
        assert!(d.action("Lock UI Layout", &mut visible));
        assert!(d.action("Float Command Panel", &mut visible));
        assert_eq!(d.command(), Placement::Right);
        assert!(d.action("Restore Default Workspace", &mut visible));
        assert!(d.locked());
        assert!(d.action("Lock UI Layout", &mut visible));
        assert!(d.action("Float Command Panel", &mut visible));
        assert_eq!(d.command(), Placement::Floating);
        assert!(!d.action("Box", &mut visible));
    }
}
