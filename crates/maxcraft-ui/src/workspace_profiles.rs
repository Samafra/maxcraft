//! Named workspace profiles. Each record contains an independently validated docking layout.
use crate::docking::Docking;
use maxcraft_i18n::Locale;

const HEADER: &str = "maxcraft-workspaces-v4";
const V3_HEADER: &str = "maxcraft-workspaces-v3";
const V2_HEADER: &str = "maxcraft-workspaces-v2";
const LEGACY_HEADER: &str = "maxcraft-workspaces-v1";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}
impl ThemeChoice {
    pub(crate) const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];
    pub(crate) fn label(self) -> &'static str {
        match self { Self::System => "System", Self::Light => "Light", Self::Dark => "Dark" }
    }
    fn decode(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|choice| choice.label() == value)
    }
    pub(crate) fn apply(self, ctx: &eframe::egui::Context) {
        use eframe::egui::ThemePreference;
        ctx.set_theme(match self {
            Self::System => ThemePreference::System,
            Self::Light => ThemePreference::Light,
            Self::Dark => ThemePreference::Dark,
        });
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ToolbarPlacement {
    #[default]
    Top,
    Bottom,
    Floating,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ProjectBar {
    pub(crate) visible: bool,
    pub(crate) placement: ToolbarPlacement,
}
impl ProjectBar {
    fn encode(self) -> &'static str {
        match (self.visible, self.placement) {
            (false, ToolbarPlacement::Top) => "0T", (true, ToolbarPlacement::Top) => "1T",
            (false, ToolbarPlacement::Bottom) => "0B", (true, ToolbarPlacement::Bottom) => "1B",
            (false, ToolbarPlacement::Floating) => "0F", (true, ToolbarPlacement::Floating) => "1F",
        }
    }
    fn decode(value: &str) -> Option<Self> {
        let (visible, placement) = match value {
            "0T" => (false, ToolbarPlacement::Top), "1T" => (true, ToolbarPlacement::Top),
            "0B" => (false, ToolbarPlacement::Bottom), "1B" => (true, ToolbarPlacement::Bottom),
            "0F" => (false, ToolbarPlacement::Floating), "1F" => (true, ToolbarPlacement::Floating),
            _ => return None,
        };
        Some(Self { visible, placement })
    }
}
const DEFAULT_NAME: &str = "Default Workspace";
const MAX_PROFILES: usize = 32;
const MAX_NAME_CHARS: usize = 64;
const MAX_STORAGE_BYTES: usize = 262_144;

struct Profile {
    name: String,
    layout: String,
    project_bar: ProjectBar,
    saved_project_bar: ProjectBar,
    // These identities belong to the live document session only. They
    // are intentionally omitted from the workspace serialization.
    pick_slots:[Option<maxcraft_core::NodeId>;3],
}

pub(crate) struct Profiles {
    entries: Vec<Profile>,
    active: usize,
    pub(crate) theme: ThemeChoice,
    pub(crate) locale: Locale,
    pub(crate) commands: crate::customization::CommandSettings,
}

impl Default for Profiles {
    fn default() -> Self {
        Self::from_legacy(Docking::default().encode([true, false, true, true, true]))
    }
}

impl Profiles {
    fn from_legacy(layout: String) -> Self {
        Self { entries: vec![Profile { name: DEFAULT_NAME.to_owned(), layout, project_bar: ProjectBar::default(), saved_project_bar: ProjectBar::default(),pick_slots:[None;3] }], active: 0, theme: ThemeChoice::default(), locale: Locale::default(), commands: Default::default() }
    }

    pub(crate) fn decode(value: &str) -> Option<Self> {
        if value.len() > MAX_STORAGE_BYTES {
            return None;
        }
        let mut lines = value.lines();
        let version = match lines.next()? {
            HEADER => 4,
            V3_HEADER => 3,
            V2_HEADER => 2,
            LEGACY_HEADER => 1,
            _ => {
                let (docking, visible) = Docking::decode(value)?;
                return Some(Self::from_legacy(docking.encode(visible)));
            }
        };
        let active = lines.next()?.parse::<usize>().ok()?;
        let theme = if version >= 2 { ThemeChoice::decode(lines.next()?)? } else { ThemeChoice::default() };
        let commands = if version >= 3 { crate::customization::CommandSettings::decode(lines.next()?)? } else { Default::default() };
        let locale = if version >= 4 { Locale::from_code(lines.next()?)? } else { Locale::default() };
        let mut profiles = Self { entries: Vec::new(), active, theme, locale, commands };
        for line in lines {
            let (name, rest) = line.split_once('\t')?;
            let (layout, project_bar, saved_project_bar) = if version >= 2 {
                let (layout, bars) = rest.split_once('\t')?;
                let (bar, saved) = bars.split_once('\t')?;
                (layout, ProjectBar::decode(bar)?, ProjectBar::decode(saved)?)
            } else { (rest, ProjectBar::default(), ProjectBar::default()) };
            if profiles.entries.len() >= MAX_PROFILES
                || (profiles.entries.is_empty() && name != DEFAULT_NAME)
                || (!profiles.entries.is_empty() && !profiles.valid_name(name, None))
            {
                return None;
            }
            let (docking, visible) = Docking::decode(layout)?;
            profiles.entries.push(Profile { name: name.to_owned(), layout: docking.encode(visible), project_bar, saved_project_bar,pick_slots:[None;3] });
        }
        if active >= profiles.entries.len() {
            return None;
        }
        Some(profiles)
    }

    pub(crate) fn encode(&self) -> String {
        use std::fmt::Write as _;
        let mut result = format!("{HEADER}\n{}\n{}\n{}\n{}\n", self.active, self.theme.label(), self.commands.encode(), self.locale.code());
        for entry in &self.entries {
            let _ = writeln!(result, "{}\t{}\t{}\t{}", entry.name, entry.layout, entry.project_bar.encode(), entry.saved_project_bar.encode());
        }
        result
    }

    pub(crate) fn pick_slots(&self)->[Option<maxcraft_core::NodeId>;3] {self.entries[self.active].pick_slots}

    pub(crate) fn set_pick_slots(&mut self,slots:[Option<maxcraft_core::NodeId>;3]) {
        self.entries[self.active].pick_slots=slots;
    }

    pub(crate) fn clear_pick_slots(&mut self) {
        for entry in &mut self.entries {entry.pick_slots.fill(None);}
    }

    pub(crate) fn project_bar(&self) -> ProjectBar { self.entries[self.active].project_bar }

    pub(crate) fn set_project_bar(&mut self, bar: ProjectBar) {
        self.entries[self.active].project_bar = bar;
    }

    pub(crate) fn save_project_bar(&mut self) {
        self.entries[self.active].saved_project_bar = self.project_bar();
    }

    pub(crate) fn restore_project_bar(&mut self, factory: bool) {
        let entry = &mut self.entries[self.active];
        entry.project_bar = if factory { ProjectBar::default() } else { entry.saved_project_bar };
    }

    pub(crate) fn count(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn active(&self) -> usize {
        self.active
    }

    pub(crate) fn name(&self, index: usize) -> &str {
        &self.entries[index].name
    }

    pub(crate) fn active_layout(&self) -> Option<(Docking, [bool; 5])> {
        Docking::decode(&self.entries[self.active].layout)
    }

    pub(crate) fn capture(&mut self, layout: String) {
        self.entries[self.active].layout = layout;
    }

    fn valid_name(&self, name: &str, except: Option<usize>) -> bool {
        !name.is_empty() && name.trim() == name
            && name.chars().count() <= MAX_NAME_CHARS
            && !name.chars().any(char::is_control)
            && !name.eq_ignore_ascii_case(DEFAULT_NAME)
            && name.to_lowercase() != "espacio de trabajo predeterminado"
            && !self.entries.iter().enumerate().any(|(index, entry)| {
                Some(index) != except && entry.name.to_lowercase() == name.to_lowercase()
            })
    }

    pub(crate) fn can_create(&self, name: &str) -> bool {
        self.count() < MAX_PROFILES && self.valid_name(name.trim(), None)
    }

    pub(crate) fn can_rename(&self, name: &str) -> bool {
        self.active != 0 && self.valid_name(name.trim(), Some(self.active))
    }

    pub(crate) fn activate(&mut self, index: usize, current: String) -> Option<(Docking, [bool; 5])> {
        let (source, _) = Docking::decode(&current)?;
        if source.locked() || index == self.active {
            return None;
        }
        let target = Docking::decode(&self.entries.get(index)?.layout)?;
        self.capture(current);
        self.active = index;
        Some(target)
    }

    pub(crate) fn create(&mut self, name: &str, current: String) -> bool {
        let Some((source, _)) = Docking::decode(&current) else { return false; };
        if source.locked() || !self.can_create(name) {
            return false;
        }
        self.capture(current.clone());
        let project_bar = self.project_bar();
        let saved_project_bar = self.entries[self.active].saved_project_bar;
        let pick_slots=self.pick_slots();
        self.entries.push(Profile { name: name.trim().to_owned(), layout: current, project_bar, saved_project_bar,pick_slots });
        self.active = self.entries.len() - 1;
        true
    }

    pub(crate) fn rename(&mut self, name: &str) -> bool {
        if !self.can_rename(name) {
            return false;
        }
        self.entries[self.active].name = name.trim().to_owned();
        true
    }

    pub(crate) fn delete_active(&mut self, current: &str) -> Option<(Docking, [bool; 5])> {
        let (source, _) = Docking::decode(current)?;
        if self.active == 0 || source.locked() {
            return None;
        }
        let target = Docking::decode(&self.entries[0].layout)?;
        self.entries.remove(self.active);
        self.active = 0;
        Some(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docking::DockPanel;

    #[test]
    fn legacy_layouts_preserve_active_and_saved_geometry() {
        for old in [
            "maxcraft-layout-v1;L,R,10111;L,R,10111;0",
            "maxcraft-layout-v2;R,R,10111,1,E;L,R,10111,0,C;0",
        ] {
            let p = Profiles::decode(old).unwrap();
            let (expected, flags) = Docking::decode(old).unwrap();
            let (actual, restored) = p.active_layout().unwrap();
            assert_eq!(actual.encode(restored), expected.encode(flags));
        }
        let mut docking = Docking::default();
        let visible = [true, false, true, true, true];
        docking.remember_dimension(DockPanel::Explorer, false, false, 250.0);
        let encoded = docking.encode(visible);
        let p = Profiles::decode(&encoded).unwrap();
        let (actual, flags) = p.active_layout().unwrap();
        assert_eq!(actual.encode(flags), encoded);
    }

    #[test]
    fn profiles_switch_round_trip_and_keep_independent_layouts() {
        let mut p = Profiles::default();
        let (mut d, mut v) = p.active_layout().unwrap();
        let original = d.encode(v);
        assert!(p.create("Modelado ñ", original.clone()));
        d.action("Float Command Panel", &mut v);
        let changed = d.encode(v);
        let (restored, flags) = p.activate(0, changed.clone()).unwrap();
        assert_eq!(restored.encode(flags), original);
        let p = Profiles::decode(&p.encode()).unwrap();
        assert_eq!(p.count(), 2);
        let mut p = p;
        let (restored, flags) = p.activate(1, original).unwrap();
        assert_eq!(restored.encode(flags), changed);
        assert_eq!(p.name(1), "Modelado ñ");
        assert_eq!(Profiles::decode(&p.encode()).unwrap().active(), 1);
    }

    #[test]
    fn name_validation_lock_and_default_protection() {
        let mut p = Profiles::default();
        let (mut d, mut v) = p.active_layout().unwrap();
        assert!(!p.rename("Other"));
        assert!(p.delete_active(&d.encode(v)).is_none());
        for name in ["", "Default Workspace", "Espacio de trabajo predeterminado", "a\tb", "a\nb"] {
            assert!(!p.create(name, d.encode(v)));
        }
        assert!(p.create("Scene", d.encode(v)));
        assert!(!p.can_create("scene"));
        assert!(p.rename("Escena"));
        d.action("Lock UI Layout", &mut v);
        assert!(p.activate(0, d.encode(v)).is_none());
        assert!(!p.create("Locked", d.encode(v)));
        assert!(p.delete_active(&d.encode(v)).is_none());
        d.action("Lock UI Layout", &mut v);
        assert!(p.delete_active(&d.encode(v)).is_some());
        assert_eq!(p.count(), 1);
        assert_eq!(p.active(), 0);
    }

    #[test]
    fn theme_and_secondary_toolbar_migrate_and_round_trip() {
        let mut profiles = Profiles::default();
        let (docking, visible) = profiles.active_layout().unwrap();
        let layout = docking.encode(visible);
        let old = format!("{LEGACY_HEADER}\n0\n{DEFAULT_NAME}\t{layout}\n");
        let migrated = Profiles::decode(&old).unwrap();
        assert_eq!(migrated.theme, ThemeChoice::System);
        assert_eq!(migrated.project_bar(), ProjectBar::default());
        let bar = ProjectBar { visible: true, placement: ToolbarPlacement::Bottom };
        profiles.set_project_bar(bar);
        profiles.save_project_bar();
        profiles.theme = ThemeChoice::Dark;
        assert!(profiles.create("Project layout", layout.clone()));
        profiles.set_project_bar(ProjectBar::default());
        assert!(profiles.activate(0, layout.clone()).is_some());
        assert_eq!(profiles.project_bar(), bar);
        let mut restored = Profiles::decode(&profiles.encode()).unwrap();
        assert_eq!(restored.theme, ThemeChoice::Dark);
        restored.restore_project_bar(true);
        assert_eq!(restored.project_bar(), ProjectBar::default());
        restored.restore_project_bar(false);
        assert_eq!(restored.project_bar(), bar);
        assert!(restored.activate(1, layout).is_some());
        assert_eq!(restored.project_bar(), ProjectBar::default());
        assert_eq!(restored.theme, ThemeChoice::Dark);
    }

    #[test]
    fn v2_profiles_migrate_without_changing_theme_or_toolbar() {
        let profiles = Profiles::default();
        let (docking, visible) = profiles.active_layout().unwrap();
        let old = format!("{V2_HEADER}\n0\nDark\n{DEFAULT_NAME}\t{}\t1B\t0T\n", docking.encode(visible));
        let migrated = Profiles::decode(&old).unwrap();
        assert_eq!(migrated.theme, ThemeChoice::Dark);
        assert!(migrated.project_bar().visible);
        assert_eq!(migrated.project_bar().placement, ToolbarPlacement::Bottom);
        assert_eq!(migrated.commands, Default::default());
        let restored = Profiles::decode(&migrated.encode()).unwrap();
        assert_eq!(restored.commands, migrated.commands);
        assert_eq!(restored.project_bar(), migrated.project_bar());
    }

    #[test]
    fn v3_migration_and_v4_locale_preserve_theme_commands_and_profiles() {
        let mut profiles = Profiles { locale: Locale::Es, theme: ThemeChoice::Dark, ..Default::default() };
        let (docking, visible) = profiles.active_layout().unwrap();
        let layout = docking.encode(visible);
        profiles.set_project_bar(ProjectBar { visible: true, placement: ToolbarPlacement::Bottom });
        assert!(profiles.create("Modelado", layout.clone()));
        let mut restored = Profiles::decode(&profiles.encode()).unwrap();
        assert_eq!(restored.locale, Locale::Es);
        assert_eq!(restored.theme, ThemeChoice::Dark);
        assert_eq!(restored.commands, profiles.commands);
        assert_eq!(restored.project_bar(), profiles.project_bar());
        assert_eq!(restored.active(), 1);
        assert!(restored.activate(0, layout).is_some());
        assert_eq!(restored.locale, Locale::Es);
        let old = profiles.encode().lines().enumerate().filter_map(|(index, line)| {
            match index { 0 => Some(V3_HEADER), 4 => None, _ => Some(line) }
        }).collect::<Vec<_>>().join("\n");
        let migrated = Profiles::decode(&old).unwrap();
        assert_eq!(migrated.locale, Locale::En);
        assert_eq!(migrated.commands, profiles.commands);
        assert_eq!(migrated.theme, profiles.theme);
        assert_eq!(migrated.project_bar(), profiles.project_bar());
        assert_eq!(migrated.count(), 2);
        assert!(Profiles::decode(&profiles.encode().replace("\nes\n", "\nunknown\n")).is_none());
    }

    #[test]
    fn invalid_storage_is_rejected_without_partial_profiles() {
        let p = Profiles::default();
        let encoded = p.encode();
        assert!(Profiles::decode(&encoded.replace("v4\n0", "v4\n99")).is_none());
        assert!(Profiles::decode(&(encoded.clone() + "Broken\tinvalid\n")).is_none());
        assert!(Profiles::decode(&encoded.replace(DEFAULT_NAME, "Other")).is_none());
        assert!(Profiles::decode(&(encoded.clone() + encoded.lines().nth(5).unwrap())).is_none());
    }
}
