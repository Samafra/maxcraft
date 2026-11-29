//! Workspace layout state, independent of egui and scene engines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Placement {
    Left,
    Right,
    Floating,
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

#[derive(Default)]
pub(crate) struct Docking {
    layout: Layout,
    saved: Layout,
    locked: bool,
}

impl Docking {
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
            "Lock UI Layout" => self.locked = !self.locked,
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
