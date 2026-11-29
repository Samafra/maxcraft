//! Workspace layout state, independent of egui and scene engines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Placement {
    Left,
    Right,
    Top,
    Bottom,
    Floating,
}

impl Placement {
    fn code(self) -> &'static str {
        match self {
            Self::Left => "L",
            Self::Right => "R",
            Self::Top => "T",
            Self::Bottom => "B",
            Self::Floating => "F",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "L" => Some(Self::Left),
            "R" => Some(Self::Right),
            "T" => Some(Self::Top),
            "B" => Some(Self::Bottom),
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
    grouped: bool,
    active: DockPanel,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            explorer: Placement::Left,
            command: Placement::Right,
            visible: [true, false, true, true, true],
            grouped: false,
            active: DockPanel::Command,
        }
    }
}

impl Layout {
    fn encode(self) -> String {
        let flags: String = self.visible.into_iter().map(|v| if v { '1' } else { '0' }).collect();
        format!("{},{},{},{},{}", self.explorer.code(), self.command.code(), flags, if self.grouped { "1" } else { "0" }, if self.active == DockPanel::Explorer { "E" } else { "C" })
    }

    fn decode(value: &str, legacy: bool) -> Option<Self> {
        let mut fields = value.split(',');
        let explorer = Placement::parse(fields.next()?)?;
        let command = Placement::parse(fields.next()?)?;
        let flags = fields.next()?.as_bytes();
        if flags.len() != 5 || !flags.iter().all(|&b| matches!(b, b'0' | b'1')) {
            return None;
        }
        let (grouped, active) = if legacy {
            if matches!(explorer, Placement::Top | Placement::Bottom) || matches!(command, Placement::Top | Placement::Bottom) {
                return None;
            }
            (false, DockPanel::Command)
        } else {
            let grouped = match fields.next()? {
                "0" => false,
                "1" => true,
                _ => return None,
            };
            let active = match fields.next()? {
                "E" => DockPanel::Explorer,
                "C" => DockPanel::Command,
                _ => return None,
            };
            if grouped && (explorer != command || explorer == Placement::Floating) {
                return None;
            }
            (grouped, active)
        };
        if fields.next().is_some() {
            return None;
        }
        Some(Self {
            explorer,
            command,
            visible: std::array::from_fn(|i| flags[i] == b'1'),
            grouped,
            active,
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
        format!("maxcraft-layout-v2;{};{};{}", active.encode(), self.saved.encode(), if self.locked { "1" } else { "0" })
    }

    pub(crate) fn decode(value: &str) -> Option<(Self, [bool; 5])> {
        let mut fields = value.trim().split(';');
        let legacy = match fields.next()? {
            "maxcraft-layout-v1" => true,
            "maxcraft-layout-v2" => false,
            _ => return None,
        };
        let layout = Layout::decode(fields.next()?, legacy)?;
        let saved = Layout::decode(fields.next()?, legacy)?;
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
                (DockPanel::Explorer, Placement::Top) => "Dock Scene Explorer Top",
                (DockPanel::Explorer, Placement::Bottom) => "Dock Scene Explorer Bottom",
                (DockPanel::Explorer, Placement::Floating) => "Float Scene Explorer",
                (DockPanel::Command, Placement::Left) => "Dock Command Panel Left",
                (DockPanel::Command, Placement::Right) => "Dock Command Panel Right",
                (DockPanel::Command, Placement::Top) => "Dock Command Panel Top",
                (DockPanel::Command, Placement::Bottom) => "Dock Command Panel Bottom",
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

    pub(crate) fn grouped(&self) -> bool {
        self.layout.grouped
    }

    pub(crate) fn active_tab(&self) -> DockPanel {
        self.layout.active
    }

    pub(crate) fn select_tab(&mut self, panel: DockPanel) {
        self.layout.active = panel;
    }

    pub(crate) fn locked(&self) -> bool {
        self.locked
    }

    pub(crate) fn checked(&self, key: &str) -> Option<bool> {
        match key {
            "Dock Scene Explorer Left" => Some(self.explorer() == Placement::Left),
            "Dock Scene Explorer Right" => Some(self.explorer() == Placement::Right),
            "Dock Scene Explorer Top" => Some(self.explorer() == Placement::Top),
            "Dock Scene Explorer Bottom" => Some(self.explorer() == Placement::Bottom),
            "Float Scene Explorer" => Some(self.explorer() == Placement::Floating),
            "Dock Command Panel Left" => Some(self.command() == Placement::Left),
            "Dock Command Panel Right" => Some(self.command() == Placement::Right),
            "Dock Command Panel Top" => Some(self.command() == Placement::Top),
            "Dock Command Panel Bottom" => Some(self.command() == Placement::Bottom),
            "Group Dock Panels" => Some(self.grouped()),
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
            "Group Dock Panels" => {
                if !self.locked {
                    let placement = if self.command() == Placement::Floating { Placement::Right } else { self.command() };
                    self.layout.explorer = placement;
                    self.layout.command = placement;
                    self.layout.grouped = true;
                    self.layout.active = DockPanel::Command;
                    visible[2] = true;
                    visible[3] = true;
                }
            }
            "Separate Dock Panels" => {
                if !self.locked && self.grouped() {
                    self.layout.grouped = false;
                    self.layout.explorer = if self.command() == Placement::Left { Placement::Right } else { Placement::Left };
                }
            }
            "Dock Scene Explorer Left" | "Dock Scene Explorer Right" | "Dock Scene Explorer Top" | "Dock Scene Explorer Bottom" | "Float Scene Explorer" => {
                if !self.locked {
                    self.layout.grouped = false;
                    self.layout.explorer = match key {
                        "Dock Scene Explorer Left" => Placement::Left,
                        "Dock Scene Explorer Right" => Placement::Right,
                        "Dock Scene Explorer Top" => Placement::Top,
                        "Dock Scene Explorer Bottom" => Placement::Bottom,
                        _ => Placement::Floating,
                    };
                    visible[2] = true;
                }
            }
            "Dock Command Panel Left" | "Dock Command Panel Right" | "Dock Command Panel Top" | "Dock Command Panel Bottom" | "Float Command Panel" => {
                if !self.locked {
                    self.layout.grouped = false;
                    self.layout.command = match key {
                        "Dock Command Panel Left" => Placement::Left,
                        "Dock Command Panel Right" => Placement::Right,
                        "Dock Command Panel Top" => Placement::Top,
                        "Dock Command Panel Bottom" => Placement::Bottom,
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
    fn legacy_layout_and_tab_group_round_trip() {
        let (mut docking, mut visible) = Docking::decode("maxcraft-layout-v1;L,R,10111;L,R,10111;0").unwrap();
        assert!(!docking.grouped());
        docking.action("Dock Command Panel Top", &mut visible);
        docking.action("Group Dock Panels", &mut visible);
        docking.select_tab(DockPanel::Explorer);
        assert_eq!(docking.explorer(), Placement::Top);
        assert!(docking.grouped());
        docking.action("Save Session Workspace", &mut visible);
        let encoded = docking.encode(visible);
        let (mut restored, mut flags) = Docking::decode(&encoded).unwrap();
        assert_eq!(restored.encode(flags), encoded);
        assert_eq!(restored.active_tab(), DockPanel::Explorer);
        restored.action("Separate Dock Panels", &mut flags);
        assert!(!restored.grouped());
        assert_eq!(restored.explorer(), Placement::Left);
        restored.action("Restore Session Workspace", &mut flags);
        assert!(restored.grouped());
        restored.begin_drag(DockPanel::Explorer);
        restored.finish_drag(Placement::Bottom, &mut flags);
        assert!(!restored.grouped());
        assert_eq!(restored.explorer(), Placement::Bottom);
        assert_eq!(restored.command(), Placement::Top);
        assert!(Docking::decode("maxcraft-layout-v2;L,R,10111,1,C;L,R,10111,0,C;0").is_none());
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
