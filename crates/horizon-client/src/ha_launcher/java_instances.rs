//! Isolated Minecraft: Java Edition instance storage for Android.
//!
//! Each instance owns its saves, options, mods and configuration. Expensive immutable game files
//! (versions, libraries and assets) live in a shared cache and can be reused by every instance.
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const SCHEMA: u32 = 1;
const MANIFEST: &str = "instance.json";
const DEFAULT_MEMORY_MB: u32 = 1536;
const MIN_MEMORY_MB: u32 = 512;
const MAX_MEMORY_MB: u32 = 6144;

/// A Java mod loader selected for one instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum LoaderKind {
    Fabric,
    Quilt,
    Forge,
    NeoForge,
}

/// The exact loader release installed for an instance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Loader {
    pub kind: LoaderKind,
    pub version: String,
}

/// An isolated Java Edition profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct JavaInstance {
    schema: u32,
    pub id: String,
    pub name: String,
    pub minecraft_version: String,
    #[serde(default)]
    pub loader: Option<Loader>,
    #[serde(default = "default_memory")]
    pub memory_mb: u32,
    #[serde(skip)]
    home: PathBuf,
}

fn default_memory() -> u32 {
    DEFAULT_MEMORY_MB
}

/// Storage paths and operations for the Android Java instances.
pub(crate) struct Store {
    root: PathBuf,
    shared_minecraft: PathBuf,
}

impl Store {
    pub(crate) fn new(private_home: &Path) -> Self {
        Self {
            root: private_home.join("java-instances"),
            shared_minecraft: private_home.join("java-shared/minecraft"),
        }
    }

    /// Shared versions/, libraries/ and assets/ directory.
    pub(crate) fn shared_minecraft_dir(&self) -> &Path {
        &self.shared_minecraft
    }

    /// Creates an instance with its own game data directories.
    pub(crate) fn create(
        &self,
        name: &str,
        minecraft_version: &str,
    ) -> Result<JavaInstance, String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 48 || name.chars().any(char::is_control) {
            return Err("Choose an instance name between 1 and 48 characters.".into());
        }
        validate_minecraft_version(minecraft_version)?;
        fs::create_dir_all(&self.root)
            .map_err(|e| format!("Could not create Java instances folder: {e}"))?;
        fs::create_dir_all(&self.shared_minecraft)
            .map_err(|e| format!("Could not create shared Minecraft cache: {e}"))?;

        let base = slug(name);
        let mut selected = None;
        for suffix in 1..=1000 {
            let id = if suffix == 1 {
                base.clone()
            } else {
                format!("{base}-{suffix}")
            };
            let home = self.root.join(&id);
            match fs::create_dir(&home) {
                Ok(()) => {
                    selected = Some((id, home));
                    break;
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => {
                    return Err(format!("Could not create Java instance folder: {error}"));
                }
            }
        }
        let (id, home) = selected.ok_or("Too many instances have this name.")?;
        let instance = JavaInstance {
            schema: SCHEMA,
            id,
            name: name.to_owned(),
            minecraft_version: minecraft_version.to_owned(),
            loader: None,
            memory_mb: DEFAULT_MEMORY_MB,
            home,
        };
        let setup = (|| {
            for relative in [
                "game",
                "game/saves",
                "game/mods",
                "game/config",
                "game/resourcepacks",
                "game/shaderpacks",
            ] {
                fs::create_dir_all(instance.home.join(relative))
                    .map_err(|e| format!("Could not create {relative}: {e}"))?;
            }
            self.save(&instance)
        })();
        if let Err(error) = setup {
            let _ = fs::remove_dir_all(&instance.home);
            return Err(error);
        }
        Ok(instance)
    }

    /// Lists valid instances. A damaged manifest is reported instead of silently hiding a profile.
    pub(crate) fn list(&self) -> Result<Vec<JavaInstance>, String> {
        if !self.root.exists() {
            return Ok(Vec::new());
        }
        let entries =
            fs::read_dir(&self.root).map_err(|e| format!("Could not read Java instances: {e}"))?;
        let mut instances = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| format!("Could not read an instance entry: {e}"))?;
            if !entry
                .file_type()
                .map_err(|e| format!("Could not inspect an instance entry: {e}"))?
                .is_dir()
            {
                continue;
            }
            let home = entry.path();
            let manifest = home.join(MANIFEST);
            if !manifest.is_file() {
                continue;
            }
            let bytes = fs::read(&manifest)
                .map_err(|e| format!("Could not read {}: {e}", manifest.display()))?;
            let mut instance: JavaInstance = serde_json::from_slice(&bytes)
                .map_err(|e| format!("Invalid Java instance {}: {e}", manifest.display()))?;
            let directory_id = entry.file_name().to_string_lossy().into_owned();
            validate_id(&directory_id)?;
            if instance.id != directory_id || instance.schema != SCHEMA {
                return Err(format!(
                    "Java instance {} has an unsupported or mismatched manifest.",
                    manifest.display()
                ));
            }
            validate_minecraft_version(&instance.minecraft_version)?;
            validate_memory(instance.memory_mb)?;
            if instance.name.trim().is_empty() || instance.name.chars().any(char::is_control) {
                return Err(format!(
                    "Java instance {} has an invalid name.",
                    instance.id
                ));
            }
            if let Some(loader) = &instance.loader {
                validate_loader_version(&loader.version)?;
            }
            instance.home = home;
            instances.push(instance);
        }
        instances.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        Ok(instances)
    }

    /// Atomically saves an instance manifest after validating all player-editable fields.
    pub(crate) fn save(&self, instance: &JavaInstance) -> Result<(), String> {
        validate_id(&instance.id)?;
        validate_minecraft_version(&instance.minecraft_version)?;
        validate_memory(instance.memory_mb)?;
        if instance.name.trim().is_empty()
            || instance.name.chars().count() > 48
            || instance.name.chars().any(char::is_control)
        {
            return Err("The Java instance name is invalid.".into());
        }
        if let Some(loader) = &instance.loader {
            validate_loader_version(&loader.version)?;
        }
        let expected_home = self.root.join(&instance.id);
        if instance.home != expected_home {
            return Err("The Java instance folder does not match its id.".into());
        }
        fs::create_dir_all(&expected_home)
            .map_err(|e| format!("Could not create instance folder: {e}"))?;
        let manifest = expected_home.join(MANIFEST);
        let temporary = expected_home.join("instance.json.tmp");
        let bytes = serde_json::to_vec_pretty(instance)
            .map_err(|e| format!("Could not encode Java instance: {e}"))?;
        let mut file = fs::File::create(&temporary)
            .map_err(|e| format!("Could not write instance manifest: {e}"))?;
        file.write_all(&bytes)
            .and_then(|()| file.sync_all())
            .map_err(|e| format!("Could not save instance manifest: {e}"))?;
        fs::rename(&temporary, &manifest)
            .map_err(|e| format!("Could not finish saving instance manifest: {e}"))
    }

    /// Removes only the selected instance folder; the shared game cache is retained.
    pub(crate) fn remove(&self, id: &str) -> Result<(), String> {
        validate_id(id)?;
        let home = self.root.join(id);
        if !home.join(MANIFEST).is_file() {
            return Err("That Java instance does not exist.".into());
        }
        fs::remove_dir_all(&home).map_err(|e| format!("Could not remove Java instance {id}: {e}"))
    }

    /// The validated root folder for this Java instance.
    pub(crate) fn instance_dir(&self, instance: &JavaInstance) -> Result<PathBuf, String> {
        validate_id(&instance.id)?;
        let expected = self.root.join(&instance.id);
        if instance.home != expected {
            return Err("The Java instance folder does not match its id.".into());
        }
        Ok(expected)
    }

    /// The instance's own game folder (saves, mods, options and configs).
    pub(crate) fn game_dir(&self, instance: &JavaInstance) -> Result<PathBuf, String> {
        Ok(self.instance_dir(instance)?.join("game"))
    }
}

fn validate_id(id: &str) -> Result<(), String> {
    if id.is_empty()
        || id.len() > 64
        || !id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err("The Java instance id is invalid.".into());
    }
    Ok(())
}

fn validate_minecraft_version(version: &str) -> Result<(), String> {
    if version.is_empty()
        || version.len() > 64
        || !version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
    {
        return Err("The Minecraft version contains invalid characters.".into());
    }
    Ok(())
}

fn validate_loader_version(version: &str) -> Result<(), String> {
    if version.is_empty()
        || version.len() > 64
        || !version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
    {
        return Err("The mod loader version contains invalid characters.".into());
    }
    Ok(())
}

fn validate_memory(memory_mb: u32) -> Result<(), String> {
    if !(MIN_MEMORY_MB..=MAX_MEMORY_MB).contains(&memory_mb) {
        return Err(format!(
            "Java memory must be between {MIN_MEMORY_MB} and {MAX_MEMORY_MB} MiB."
        ));
    }
    Ok(())
}

fn slug(name: &str) -> String {
    let mut output = String::new();
    let mut separator = false;
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() {
            if separator && !output.is_empty() {
                output.push('-');
            }
            output.push((byte as char).to_ascii_lowercase());
            separator = false;
        } else {
            separator = true;
        }
        if output.len() >= 48 {
            break;
        }
    }
    let output = output.trim_matches('-');
    if output.is_empty() {
        "java-instance".into()
    } else {
        output.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_root(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "starling-java-instances-{}-{label}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn creates_instances_with_separate_game_data_and_shared_cache() {
        let root = temporary_root("isolated");
        let store = Store::new(&root);
        let first = store.create("Survival Pack", "1.21.1").unwrap();
        let second = store.create("Survival Pack", "1.21.1").unwrap();

        assert_ne!(first.id, second.id);
        assert_ne!(
            store.game_dir(&first).unwrap(),
            store.game_dir(&second).unwrap()
        );
        let second_store = Store::new(&root);
        assert_eq!(
            store.shared_minecraft_dir(),
            second_store.shared_minecraft_dir()
        );
        for instance in [&first, &second] {
            assert!(store.game_dir(instance).unwrap().join("mods").is_dir());
            assert!(store.game_dir(instance).unwrap().join("saves").is_dir());
        }
        let listed = store.list().unwrap();
        assert_eq!(listed.len(), 2);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_path_traversal_and_invalid_versions() {
        assert!(validate_id("../outside").is_err());
        assert!(validate_id("sub/folder").is_err());
        assert!(validate_minecraft_version("../../latest").is_err());
        assert!(validate_minecraft_version("1.21.1").is_ok());
        assert!(validate_minecraft_version("26.1-snapshot-1").is_ok());
    }

    #[test]
    fn removing_an_instance_keeps_the_shared_cache() {
        let root = temporary_root("remove");
        let store = Store::new(&root);
        let instance = store.create("Test", "1.21.1").unwrap();
        let shared = store.shared_minecraft_dir().to_path_buf();
        fs::create_dir_all(&shared).unwrap();
        fs::write(shared.join("cache.marker"), b"keep").unwrap();

        store.remove(&instance.id).unwrap();
        assert!(!instance.home.exists());
        assert_eq!(fs::read(shared.join("cache.marker")).unwrap(), b"keep");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_manifest_cannot_change_its_storage_path() {
        let root = temporary_root("path-check");
        let store = Store::new(&root);
        let mut instance = store.create("Test", "1.21.1").unwrap();
        instance.home = root.join("outside");
        assert!(store.save(&instance).is_err());
        let _ = fs::remove_dir_all(root);
    }
}
