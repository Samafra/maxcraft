//! Named workspace profiles. Each record contains an independently validated docking layout.
use crate::docking::Docking;

const HEADER: &str = "maxcraft-workspaces-v1";
const DEFAULT_NAME: &str = "Default Workspace";
const MAX_PROFILES: usize = 32;
const MAX_NAME_CHARS: usize = 64;
const MAX_STORAGE_BYTES: usize = 262_144;

struct Profile {
    name: String,
    layout: String,
}

pub(crate) struct Profiles {
    entries: Vec<Profile>,
    active: usize,
}

impl Default for Profiles {
    fn default() -> Self {
        Self::from_legacy(Docking::default().encode([true, false, true, true, true]))
    }
}

impl Profiles {
    fn from_legacy(layout: String) -> Self {
        Self { entries: vec![Profile { name: DEFAULT_NAME.to_owned(), layout }], active: 0 }
    }

    pub(crate) fn decode(value: &str) -> Option<Self> {
        if value.len() > MAX_STORAGE_BYTES {
            return None;
        }
        if !value.starts_with(HEADER) {
            let (docking, visible) = Docking::decode(value)?;
            return Some(Self::from_legacy(docking.encode(visible)));
        }
        let mut lines = value.lines();
        if lines.next()? != HEADER {
            return None;
        }
        let active = lines.next()?.parse::<usize>().ok()?;
        let mut profiles = Self { entries: Vec::new(), active };
        for line in lines {
            let (name, layout) = line.split_once('\t')?;
            if profiles.entries.len() >= MAX_PROFILES
                || (profiles.entries.is_empty() && name != DEFAULT_NAME)
                || (!profiles.entries.is_empty() && !profiles.valid_name(name, None))
            {
                return None;
            }
            let (docking, visible) = Docking::decode(layout)?;
            profiles.entries.push(Profile { name: name.to_owned(), layout: docking.encode(visible) });
        }
        if active >= profiles.entries.len() {
            return None;
        }
        Some(profiles)
    }

    pub(crate) fn encode(&self) -> String {
        use std::fmt::Write as _;
        let mut result = format!("{HEADER}\n{}\n", self.active);
        for entry in &self.entries {
            let _ = writeln!(result, "{}\t{}", entry.name, entry.layout);
        }
        result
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
        self.entries.push(Profile { name: name.trim().to_owned(), layout: current });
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
    fn invalid_storage_is_rejected_without_partial_profiles() {
        let p = Profiles::default();
        let encoded = p.encode();
        assert!(Profiles::decode(&encoded.replace("v1\n0", "v1\n99")).is_none());
        assert!(Profiles::decode(&(encoded.clone() + "Broken\tinvalid\n")).is_none());
        assert!(Profiles::decode(&encoded.replace(DEFAULT_NAME, "Other")).is_none());
        assert!(Profiles::decode(&(encoded.clone() + encoded.lines().nth(2).unwrap())).is_none());
    }
}
