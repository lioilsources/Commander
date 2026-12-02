//! Action settings, presets and the one-shot safety rules (plan 6.1, 6.2, 12.3).

use crate::filter::FilterSpec;
use crate::text::Msg;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub struct Preset<T> {
    pub key: &'static str,
    pub value: T,
}

pub trait ActionSettings: Serialize + DeserializeOwned + Default + Clone + PartialEq {
    fn presets() -> Vec<Preset<Self>>;
    /// Second line of the chip.
    fn summary(&self) -> Msg;
    /// Red frame on the chip.
    fn is_dangerous(&self) -> bool;
    /// Called after every drop and before every save.
    fn clear_one_shot(&mut self);
    fn ready(&self) -> Result<(), Msg> {
        Ok(())
    }
    /// Key of the preset matching the current value, or "preset.custom".
    fn preset_key(&self) -> &'static str {
        Self::presets().into_iter().find(|p| &p.value == self).map(|p| p.key).unwrap_or("preset.custom")
    }
}

// ---------------------------------------------------------------- Copy, Move
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OnConflict {
    #[default]
    KeepBoth,
    Skip,
    Replace,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TransferSettings {
    pub on_conflict: OnConflict,
}

impl ActionSettings for TransferSettings {
    fn presets() -> Vec<Preset<Self>> {
        vec![
            Preset { key: "conflict.keep_both", value: TransferSettings { on_conflict: OnConflict::KeepBoth } },
            Preset { key: "conflict.skip", value: TransferSettings { on_conflict: OnConflict::Skip } },
            Preset { key: "conflict.replace", value: TransferSettings { on_conflict: OnConflict::Replace } },
        ]
    }
    fn summary(&self) -> Msg {
        Msg::new(conflict_key(self.on_conflict))
    }
    fn is_dangerous(&self) -> bool {
        self.on_conflict == OnConflict::Replace
    }
    fn clear_one_shot(&mut self) {
        if self.on_conflict == OnConflict::Replace {
            self.on_conflict = OnConflict::KeepBoth;
        }
    }
}

pub fn conflict_key(c: OnConflict) -> &'static str {
    match c {
        OnConflict::KeepBoth => "conflict.keep_both",
        OnConflict::Skip => "conflict.skip",
        OnConflict::Replace => "conflict.replace",
    }
}

// ---------------------------------------------------------------- Sync
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncSettings {
    pub update_changed: bool,
    pub delete_extra: bool,
    pub overwrite_newer: bool,
    pub include_hidden: bool,
}

impl Default for SyncSettings {
    fn default() -> Self {
        SyncSettings { update_changed: true, delete_extra: false, overwrite_newer: false, include_hidden: false }
    }
}

impl ActionSettings for SyncSettings {
    fn presets() -> Vec<Preset<Self>> {
        let d = SyncSettings::default();
        vec![
            Preset { key: "sync.add", value: d.clone() },
            Preset { key: "sync.only_new", value: SyncSettings { update_changed: false, ..d.clone() } },
            Preset { key: "sync.mirror", value: SyncSettings { delete_extra: true, ..d } },
        ]
    }
    fn summary(&self) -> Msg {
        let k = self.preset_key();
        let base = if k == "preset.custom" { Msg::new("preset.custom") } else { Msg::new(k) };
        if self.is_dangerous() { Msg::new("summary.deletes").m("base", base) } else { base }
    }
    fn is_dangerous(&self) -> bool {
        self.delete_extra || self.overwrite_newer
    }
    fn clear_one_shot(&mut self) {
        self.delete_extra = false;
        self.overwrite_newer = false;
    }
}

// ---------------------------------------------------------------- Shelve
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ShelveInto {
    #[default]
    Current,
    New,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ShelveSettings {
    pub into: ShelveInto,
}

impl ActionSettings for ShelveSettings {
    fn presets() -> Vec<Preset<Self>> {
        vec![
            Preset { key: "shelve.current", value: ShelveSettings { into: ShelveInto::Current } },
            Preset { key: "shelve.new", value: ShelveSettings { into: ShelveInto::New } },
        ]
    }
    /// The UI builds the chip line from the model (plan 6.1); this is the fallback.
    fn summary(&self) -> Msg {
        Msg::new(self.preset_key())
    }
    fn is_dangerous(&self) -> bool {
        false
    }
    fn clear_one_shot(&mut self) {
        self.into = ShelveInto::Current;
    }
}

// ---------------------------------------------------------------- New folder
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FolderName {
    #[default]
    Ask,
    Today,
    YearMonth,
    Custom(String),
}

impl ActionSettings for FolderName {
    fn presets() -> Vec<Preset<Self>> {
        vec![
            Preset { key: "newfolder.ask", value: FolderName::Ask },
            Preset { key: "newfolder.today", value: FolderName::Today },
            Preset { key: "newfolder.yearmonth", value: FolderName::YearMonth },
        ]
    }
    fn summary(&self) -> Msg {
        match self {
            FolderName::Custom(s) => Msg::new("summary.literal").a("text", s.clone()),
            _ => Msg::new(self.preset_key()),
        }
    }
    fn is_dangerous(&self) -> bool {
        false
    }
    fn clear_one_shot(&mut self) {}
    fn ready(&self) -> Result<(), Msg> {
        match self {
            FolderName::Custom(s) if s.trim().is_empty() => Err(Msg::new("hint.name_empty")),
            _ => Ok(()),
        }
    }
}

// ---------------------------------------------------------------- Pack
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ArchiveFormat {
    #[default]
    Zip,
    TarGz,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Compression {
    None,
    Fast,
    #[default]
    Normal,
    Smallest,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ArchiveName {
    #[default]
    Auto,
    AutoWithDate,
    Custom(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PackOutput {
    #[default]
    Here,
    OtherPanel,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PackSettings {
    pub format: ArchiveFormat,
    pub compression: Compression,
    pub name: ArchiveName,
    pub output: PackOutput,
    pub trash_originals: bool,
}

impl ActionSettings for PackSettings {
    fn presets() -> Vec<Preset<Self>> {
        let d = PackSettings::default();
        vec![
            Preset { key: "pack.zip", value: d.clone() },
            Preset { key: "pack.zip_store", value: PackSettings { compression: Compression::None, ..d.clone() } },
            Preset { key: "pack.targz", value: PackSettings { format: ArchiveFormat::TarGz, ..d } },
        ]
    }
    fn summary(&self) -> Msg {
        let fmt = match self.format {
            ArchiveFormat::Zip => "ZIP",
            ArchiveFormat::TarGz => "TAR.GZ",
        };
        let comp = match self.compression {
            Compression::None => "compression.none",
            Compression::Fast => "compression.fast",
            Compression::Normal => "compression.normal",
            Compression::Smallest => "compression.smallest",
        };
        let base = Msg::new("summary.pack").a("fmt", fmt).m("comp", Msg::new(comp));
        if self.trash_originals { Msg::new("summary.trashes").m("base", base) } else { base }
    }
    fn is_dangerous(&self) -> bool {
        self.trash_originals
    }
    fn clear_one_shot(&mut self) {
        self.trash_originals = false;
    }
    fn ready(&self) -> Result<(), Msg> {
        match &self.name {
            ArchiveName::Custom(s) if s.trim().is_empty() => Err(Msg::new("hint.name_empty")),
            _ => Ok(()),
        }
    }
}

// ---------------------------------------------------------------- Unpack
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UnpackInto {
    #[default]
    OwnFolderHere,
    DirectlyHere,
    OwnFolderOtherPanel,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct UnpackSettings {
    pub into: UnpackInto,
    pub on_conflict: OnConflict,
    pub trash_archive: bool,
}

impl ActionSettings for UnpackSettings {
    fn presets() -> Vec<Preset<Self>> {
        let d = UnpackSettings::default();
        vec![
            Preset { key: "unpack.own", value: d.clone() },
            Preset { key: "unpack.here", value: UnpackSettings { into: UnpackInto::DirectlyHere, ..d } },
        ]
    }
    fn summary(&self) -> Msg {
        let k = match self.into {
            UnpackInto::OwnFolderHere => "unpack.own",
            UnpackInto::DirectlyHere => "unpack.here",
            UnpackInto::OwnFolderOtherPanel => "unpack.other",
        };
        if self.is_dangerous() { Msg::new("summary.deletes").m("base", Msg::new(k)) } else { Msg::new(k) }
    }
    fn is_dangerous(&self) -> bool {
        self.trash_archive || self.on_conflict == OnConflict::Replace
    }
    fn clear_one_shot(&mut self) {
        self.trash_archive = false;
        if self.on_conflict == OnConflict::Replace {
            self.on_conflict = OnConflict::KeepBoth;
        }
    }
}

// ---------------------------------------------------------------- Permissions, Owner
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PermPreset {
    #[default]
    OwnerWritesOthersRead,
    OnlyMe,
    GroupWrites,
    Executable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermSpec {
    Preset(PermPreset),
    Exact { file_mode: u32, dir_mode: u32 },
}

impl Default for PermSpec {
    fn default() -> Self {
        PermSpec::Preset(PermPreset::default())
    }
}

impl PermSpec {
    /// (file, dir) modes; None for "Executable" (adds x where r is).
    pub fn modes(self) -> Option<(u32, u32)> {
        match self {
            PermSpec::Preset(PermPreset::OnlyMe) => Some((0o600, 0o700)),
            PermSpec::Preset(PermPreset::OwnerWritesOthersRead) => Some((0o644, 0o755)),
            PermSpec::Preset(PermPreset::GroupWrites) => Some((0o664, 0o775)),
            PermSpec::Preset(PermPreset::Executable) => None,
            PermSpec::Exact { file_mode, dir_mode } => Some((file_mode, dir_mode)),
        }
    }

    /// The new permission bits for an item with `old` bits ("Spustitelný" adds x where r is).
    pub fn apply(self, old: u32, is_dir: bool) -> u32 {
        match self.modes() {
            Some((f, d)) => (old & !0o777) | if is_dir { d } else { f },
            None if is_dir => old,
            None => old | ((old & 0o444) >> 2),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PermSettings {
    pub spec: PermSpec,
    pub recursive: bool,
    pub ack_owner_unreadable: bool,
}

impl ActionSettings for PermSettings {
    fn presets() -> Vec<Preset<Self>> {
        let p = |k, pp| Preset { key: k, value: PermSettings { spec: PermSpec::Preset(pp), ..Default::default() } };
        vec![
            p("perm.owner_writes", PermPreset::OwnerWritesOthersRead),
            p("perm.only_me", PermPreset::OnlyMe),
            p("perm.group_writes", PermPreset::GroupWrites),
            p("perm.executable", PermPreset::Executable),
        ]
    }
    fn summary(&self) -> Msg {
        let base = match self.spec.modes() {
            Some((f, d)) => Msg::new("summary.literal").a("text", format!("{f:o} / {d:o}")),
            None => Msg::new("perm.executable"),
        };
        if self.recursive { Msg::new("summary.recursive").m("base", base) } else { base }
    }
    fn is_dangerous(&self) -> bool {
        self.recursive
    }
    fn clear_one_shot(&mut self) {
        self.recursive = false;
        self.ack_owner_unreadable = false;
    }
    fn ready(&self) -> Result<(), Msg> {
        if let Some((f, _)) = self.spec.modes()
            && f & 0o400 == 0
            && !self.ack_owner_unreadable
        {
            return Err(Msg::new("hint.perm_unreadable"));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct OwnerSettings {
    pub user: Option<String>,
    pub group: Option<String>,
    pub recursive: bool,
}

impl ActionSettings for OwnerSettings {
    fn presets() -> Vec<Preset<Self>> {
        vec![]
    }
    fn summary(&self) -> Msg {
        let base = match (&self.user, &self.group) {
            (None, None) => Msg::new("owner.unchanged"),
            (u, g) => Msg::new("summary.literal")
                .a("text", format!("{}:{}", u.clone().unwrap_or_else(|| "–".into()), g.clone().unwrap_or_else(|| "–".into()))),
        };
        if self.recursive { Msg::new("summary.recursive").m("base", base) } else { base }
    }
    fn is_dangerous(&self) -> bool {
        self.recursive
    }
    fn clear_one_shot(&mut self) {
        self.recursive = false;
    }
    fn ready(&self) -> Result<(), Msg> {
        if self.user.is_none() && self.group.is_none() { Err(Msg::new("hint.owner_none")) } else { Ok(()) }
    }
}

impl ActionSettings for FilterSpec {
    fn presets() -> Vec<Preset<Self>> {
        FilterSpec::ALL.iter().map(|f| Preset { key: filter_key(*f), value: *f }).collect()
    }
    fn summary(&self) -> Msg {
        Msg::new(filter_key(*self))
    }
    fn is_dangerous(&self) -> bool {
        false
    }
    fn clear_one_shot(&mut self) {}
}

pub fn filter_key(f: FilterSpec) -> &'static str {
    match f {
        FilterSpec::Images => "filter.images",
        FilterSpec::Videos => "filter.videos",
        FilterSpec::Music => "filter.music",
        FilterSpec::Documents => "filter.documents",
        FilterSpec::Archives => "filter.archives",
        FilterSpec::Folders => "filter.folders",
        FilterSpec::Today => "filter.today",
        FilterSpec::ThisWeek => "filter.week",
        FilterSpec::ThisYear => "filter.year",
        FilterSpec::OlderThanYear => "filter.older",
        FilterSpec::Large => "filter.large",
        FilterSpec::Huge => "filter.huge",
    }
}

/// Settings of every action; one per app, the last one survives restarts (plan 6.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct AllSettings {
    pub copy: TransferSettings,
    pub mv: TransferSettings,
    pub sync: SyncSettings,
    pub filter: FilterSpec,
    pub shelve: ShelveSettings,
    pub new_folder: FolderName,
    pub pack: PackSettings,
    pub unpack: UnpackSettings,
    pub perms: PermSettings,
    pub owner: OwnerSettings,
}

impl AllSettings {
    /// Rows for the `action_settings` table, with one-shot values already cleared.
    pub fn to_rows(&self) -> Vec<(&'static str, String)> {
        let mut s = self.clone();
        s.clear_one_shot();
        let j = |v: &dyn erased::Ser| v.json();
        vec![
            ("copy", j(&s.copy)),
            ("move", j(&s.mv)),
            ("sync", j(&s.sync)),
            ("filter", j(&s.filter)),
            ("shelve", j(&s.shelve)),
            ("new_folder", j(&s.new_folder)),
            ("pack", j(&s.pack)),
            ("unpack", j(&s.unpack)),
            ("perms", j(&s.perms)),
            ("owner", j(&s.owner)),
        ]
    }

    pub fn from_rows<'a>(rows: impl IntoIterator<Item = (&'a str, &'a str)>) -> AllSettings {
        fn p<T: ActionSettings>(s: &str) -> T {
            let mut v: T = serde_json::from_str(s).unwrap_or_default();
            v.clear_one_shot();
            v
        }
        let mut a = AllSettings::default();
        for (k, v) in rows {
            match k {
                "copy" => a.copy = p(v),
                "move" => a.mv = p(v),
                "sync" => a.sync = p(v),
                "filter" => a.filter = p(v),
                "shelve" => a.shelve = p(v),
                "new_folder" => a.new_folder = p(v),
                "pack" => a.pack = p(v),
                "unpack" => a.unpack = p(v),
                "perms" => a.perms = p(v),
                "owner" => a.owner = p(v),
                _ => {}
            }
        }
        a
    }

    pub fn clear_one_shot(&mut self) {
        self.copy.clear_one_shot();
        self.mv.clear_one_shot();
        self.sync.clear_one_shot();
        self.shelve.clear_one_shot();
        self.pack.clear_one_shot();
        self.unpack.clear_one_shot();
        self.perms.clear_one_shot();
        self.owner.clear_one_shot();
    }
}

mod erased {
    pub trait Ser {
        fn json(&self) -> String;
    }
    impl<T: serde::Serialize> Ser for T {
        fn json(&self) -> String {
            serde_json::to_string(self).expect("json")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dangerous_values_are_never_stored() {
        let mut a = AllSettings::default();
        a.copy.on_conflict = OnConflict::Replace;
        a.sync.delete_extra = true;
        a.pack.trash_originals = true;
        a.perms.recursive = true;
        a.shelve.into = ShelveInto::New;
        let rows = a.to_rows();
        let back = AllSettings::from_rows(rows.iter().map(|(k, v)| (*k, v.as_str())));
        assert_eq!(back, AllSettings::default());
    }

    #[test]
    fn presets_and_custom() {
        let mut s = SyncSettings::default();
        assert_eq!(s.preset_key(), "sync.add");
        s.include_hidden = true;
        assert_eq!(s.preset_key(), "preset.custom");
        assert!(!s.is_dangerous());
        let m = SyncSettings::presets().into_iter().find(|p| p.key == "sync.mirror").unwrap().value;
        assert!(m.is_dangerous());
    }

    #[test]
    fn owner_needs_a_choice() {
        assert!(OwnerSettings::default().ready().is_err());
        assert!(OwnerSettings { group: Some("staff".into()), ..Default::default() }.ready().is_ok());
    }
}
