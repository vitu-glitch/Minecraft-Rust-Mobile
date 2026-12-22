//! Safe Modrinth .mrpack import for Android Java Edition instances.
//!
//! This stages the pack's overrides and downloads each client file with the source's checksum.
//! It does not claim that the loader or the Java game can launch yet; those are separate stages.
use crate::ha_launcher::{
    browser::{self, FileRef},
    java_instances::{JavaInstance, Loader, LoaderKind, Store},
};
use serde_json::Value;
use std::{
    collections::HashSet,
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const INDEX: &str = "modrinth.index.json";
const MAX_ARCHIVE_BYTES: u64 = 256 << 20;
const MAX_INDEX_BYTES: u64 = 16 << 20;
const MAX_ENTRIES: usize = 32_768;
const MAX_EXPANDED_BYTES: u64 = 8 << 30;
const MAX_PACK_DOWNLOAD_BYTES: u64 = 8 << 30;
static PART_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Clone)]
struct DownloadFile {
    relative: PathBuf,
    file: FileRef,
}

/// The minimal metadata retained for a successfully imported pack.
#[derive(serde::Serialize)]
struct PackRecord<'a> {
    source: &'static str,
    format_version: u32,
    name: &'a str,
    version_id: &'a str,
    minecraft: &'a str,
    files: usize,
    imported_files: usize,
}

/// Import a local Modrinth .mrpack into a dedicated Java instance.
/// The caller owns the temporary input file and may delete it after this returns.
pub(crate) fn import(
    archive_path: &Path,
    display_name: &str,
    store: &Store,
    progress: &dyn Fn(&str, f32),
    cancelled: &dyn Fn() -> bool,
) -> Result<JavaInstance, String> {
    import_with_download(
        archive_path,
        display_name,
        store,
        progress,
        cancelled,
        &|file, folder, progress, cancelled| {
            browser::download::fetch_cancellable(file, folder, progress, cancelled)
        },
    )
}

fn import_with_download(
    archive_path: &Path,
    display_name: &str,
    store: &Store,
    progress: &dyn Fn(&str, f32),
    cancelled: &dyn Fn() -> bool,
    download: &dyn Fn(&FileRef, &Path, &dyn Fn(f32), &dyn Fn() -> bool) -> Result<PathBuf, String>,
) -> Result<JavaInstance, String> {
    let metadata =
        fs::metadata(archive_path).map_err(|e| format!("Could not inspect the modpack: {e}"))?;
    if !metadata.is_file() || metadata.len() > MAX_ARCHIVE_BYTES {
        return Err("The .mrpack is not a regular file or exceeds 256 MiB.".into());
    }

    let (index, minecraft, loader, pack_name, version_id, downloads) =
        read_pack(archive_path, display_name)?;
    if cancelled() {
        return Err("Modpack import cancelled.".into());
    }

    let instance = store.create(&pack_name, &minecraft)?;
    let result = (|| {
        let game = store.game_dir(&instance)?;
        let instance_dir = store.instance_dir(&instance)?;
        let mut saved = instance.clone();
        saved.loader = loader;
        store.save(&saved)?;

        let mut seen = HashSet::new();
        let mut imported_overrides = 0usize;
        let mut completed = 0usize;
        let total_steps = archive_override_count(archive_path)?
            .saturating_add(downloads.len())
            .max(1);

        extract_overrides(
            archive_path,
            &game,
            &mut seen,
            &mut imported_overrides,
            &mut completed,
            total_steps,
            progress,
            cancelled,
        )?;

        for item in &downloads {
            if cancelled() {
                return Err("Modpack import cancelled.".into());
            }
            let relative = item.relative.to_string_lossy().replace('\\', "/");
            if !seen.insert(relative.to_ascii_lowercase()) {
                return Err(format!(
                    "The pack contains the same target more than once: {relative}"
                ));
            }
            let target = game.join(&item.relative);
            let parent = target
                .parent()
                .ok_or_else(|| format!("Invalid modpack file path: {relative}"))?;
            ensure_safe_directory(&game, parent)?;
            if target.exists() {
                return Err(format!(
                    "The pack would overwrite an existing file: {relative}"
                ));
            }
            let step = completed;
            let last_bucket = std::cell::Cell::new(u32::MAX);
            let update = |fraction: f32| {
                let within = fraction.clamp(0.0, 1.0);
                let bucket = (within * 20.0).floor() as u32;
                if last_bucket.get() != bucket {
                    last_bucket.set(bucket);
                    progress(
                        &format!(
                            "Downloading {relative}: {}%",
                            bucket.saturating_mul(5).min(100)
                        ),
                        (step as f32 + within) / total_steps as f32,
                    );
                }
            };
            let downloaded = download(&item.file, parent, &update, cancelled)
                .map_err(|e| format!("{relative}: {e}"))?;
            if downloaded != target && downloaded.file_name() != target.file_name() {
                return Err(format!(
                    "The downloader returned the wrong filename for {relative}."
                ));
            }
            if downloaded != target {
                fs::rename(&downloaded, &target)
                    .map_err(|e| format!("Could not place {relative}: {e}"))?;
            }
            completed += 1;
            progress(
                &format!("Installed {relative}"),
                completed as f32 / total_steps as f32,
            );
        }

        let record = PackRecord {
            source: "Modrinth",
            format_version: 1,
            name: &pack_name,
            version_id: &version_id,
            minecraft: &minecraft,
            files: index["files"].as_array().map_or(0, Vec::len),
            imported_files: imported_overrides + downloads.len(),
        };
        write_json_atomically(&instance_dir.join("modpack.json"), &record)?;
        progress("Modpack files imported", 1.0);
        Ok(saved)
    })();

    match result {
        Ok(instance) => Ok(instance),
        Err(error) => {
            let _ = store.remove(&instance.id);
            Err(error)
        }
    }
}

fn read_pack(
    archive_path: &Path,
    display_name: &str,
) -> Result<
    (
        Value,
        String,
        Option<Loader>,
        String,
        String,
        Vec<DownloadFile>,
    ),
    String,
> {
    let file =
        fs::File::open(archive_path).map_err(|e| format!("Could not open the .mrpack: {e}"))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| format!("The selected file is not a valid ZIP/.mrpack: {e}"))?;
    if zip.len() > MAX_ENTRIES {
        return Err("The .mrpack contains too many entries.".into());
    }

    let mut names = HashSet::new();
    let mut index_text = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| format!("Could not read a .mrpack entry: {e}"))?;
        let raw = entry
            .name()
            .map_err(|e| format!("Invalid .mrpack entry name: {e}"))?
            .into_owned();
        validate_archive_name(&raw, entry.is_dir())?;
        let key = raw.to_ascii_lowercase();
        if !names.insert(key) {
            return Err(format!("The .mrpack contains a duplicate path: {raw}"));
        }
        if entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            return Err(format!("The .mrpack contains a symbolic link: {raw}"));
        }
        if raw == INDEX {
            if entry.size() > MAX_INDEX_BYTES {
                return Err("The modpack index is too large.".into());
            }
            entry
                .take(MAX_INDEX_BYTES + 1)
                .read_to_end(&mut index_text)
                .map_err(|e| format!("Could not read the modpack index: {e}"))?;
            if index_text.len() as u64 > MAX_INDEX_BYTES {
                return Err("The modpack index is too large.".into());
            }
        }
    }
    if index_text.is_empty() {
        return Err(format!(
            "The archive has no {INDEX}; it is not a Modrinth .mrpack."
        ));
    }
    let index: Value = serde_json::from_slice(&index_text)
        .map_err(|e| format!("The Modrinth index is invalid: {e}"))?;
    if index["formatVersion"].as_u64() != Some(1) || index["game"].as_str() != Some("minecraft") {
        return Err("Only Modrinth Minecraft modpack format version 1 is supported.".into());
    }

    let dependencies = index["dependencies"]
        .as_object()
        .ok_or("The modpack does not list its dependencies.")?;
    let minecraft = dependencies["minecraft"]
        .as_str()
        .ok_or("The modpack does not name its Minecraft version.")?
        .to_owned();
    let mut loader = None;
    for (key, value) in dependencies {
        let kind = match key.as_str() {
            "minecraft" => continue,
            "fabric-loader" => LoaderKind::Fabric,
            "quilt-loader" => LoaderKind::Quilt,
            "forge" => LoaderKind::Forge,
            "neoforge" => LoaderKind::NeoForge,
            other => return Err(format!("The modpack needs unsupported dependency {other}.")),
        };
        if loader.is_some() {
            return Err("The modpack names more than one mod loader.".into());
        }
        let version = value
            .as_str()
            .ok_or_else(|| format!("The modpack's {key} dependency has no version."))?;
        if version.is_empty()
            || version.len() > 64
            || !version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
        {
            return Err(format!("The modpack's {key} version is invalid."));
        }
        loader = Some(Loader {
            kind,
            version: version.to_owned(),
        });
    }

    let pack_name = index["name"]
        .as_str()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            Path::new(display_name)
                .file_stem()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "Imported Java Pack".into());
    let version_id = index["versionId"].as_str().unwrap_or("unknown").to_owned();

    let files = index["files"]
        .as_array()
        .ok_or("The modpack does not contain a file list.")?;
    if files.len() > MAX_ENTRIES {
        return Err("The modpack lists too many downloadable files.".into());
    }
    let mut downloads = Vec::new();
    let mut destinations = HashSet::new();
    let mut total_download_size = 0u64;
    for item in files {
        if item["env"]["client"].as_str() == Some("unsupported") {
            continue;
        }
        let relative = item["path"].as_str().ok_or("A modpack file has no path.")?;
        let path = safe_relative(relative)?;
        let key = relative.to_ascii_lowercase();
        if !destinations.insert(key) {
            return Err(format!("The modpack lists a file twice: {relative}"));
        }

        let hashes = &item["hashes"];
        let sha512 = hashes["sha512"].as_str().map(str::to_ascii_lowercase);
        let sha256 = hashes["sha256"].as_str().map(str::to_ascii_lowercase);
        let sha1 = hashes["sha1"].as_str().map(str::to_ascii_lowercase);
        if sha512.is_none() && sha256.is_none() && sha1.is_none() {
            return Err(format!(
                "{relative} has no supported checksum; it cannot be installed safely."
            ));
        }
        let size = item["fileSize"]
            .as_u64()
            .ok_or_else(|| format!("{relative} has no valid file size."))?;
        total_download_size = total_download_size
            .checked_add(size)
            .ok_or("The modpack's total download size overflowed.")?;
        if total_download_size > MAX_PACK_DOWNLOAD_BYTES {
            return Err("The modpack's downloads exceed the 8 GiB safety limit.".into());
        }
        let basename = path
            .file_name()
            .ok_or_else(|| format!("{relative} has no filename."))?
            .to_string_lossy()
            .into_owned();
        let urls = item["downloads"]
            .as_array()
            .ok_or_else(|| format!("{relative} has no download URLs."))?;
        let mut selected = None;
        for url in urls.iter().filter_map(Value::as_str) {
            if !url.starts_with("https://") {
                continue;
            }
            let candidate = FileRef {
                url: url.to_owned(),
                name: basename.clone(),
                size,
                sha512: sha512.clone(),
                sha256: sha256.clone(),
                sha1: sha1.clone(),
                primary: true,
            };
            if browser::download::refuse(&candidate).is_none() {
                selected = Some(candidate);
                break;
            }
        }
        let file = selected.ok_or_else(|| {
            format!("{relative} has no supported HTTPS download URL with a verifiable checksum.")
        })?;
        downloads.push(DownloadFile {
            relative: path,
            file,
        });
    }

    Ok((index, minecraft, loader, pack_name, version_id, downloads))
}

fn validate_archive_name(name: &str, is_dir: bool) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 1024
        || name.starts_with('/')
        || name.contains(['\\', ':', '\0'])
        || name.chars().any(char::is_control)
    {
        return Err("The .mrpack contains an unsafe archive path.".into());
    }
    let path_text = if is_dir {
        name.trim_end_matches('/')
    } else {
        name
    };
    if path_text.is_empty()
        || !Path::new(path_text)
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
        || path_text
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(format!("The .mrpack contains an unsafe path: {name}"));
    }
    Ok(())
}

fn safe_relative(relative: &str) -> Result<PathBuf, String> {
    validate_archive_name(relative, false)?;
    let path = PathBuf::from(relative);
    if path.is_absolute() || path.components().count() > 32 {
        return Err(format!("The modpack path is not allowed: {relative}"));
    }
    Ok(path)
}

fn archive_override_count(archive_path: &Path) -> Result<usize, String> {
    let file = fs::File::open(archive_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut count = 0;
    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().map_err(|e| e.to_string())?;
        if !entry.is_dir()
            && (name.starts_with("overrides/") || name.starts_with("client-overrides/"))
        {
            count += 1;
        }
    }
    Ok(count)
}

fn ensure_safe_directory(root: &Path, directory: &Path) -> Result<(), String> {
    let canonical_root = root
        .canonicalize()
        .map_err(|e| format!("Could not inspect instance folder: {e}"))?;
    let relative = directory
        .strip_prefix(root)
        .map_err(|_| "Refusing a destination outside the Java instance.".to_owned())?;
    let mut current = canonical_root;
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err("The modpack has an unsafe directory path.".into());
        };
        current.push(name);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err(format!(
                    "Refusing a redirected instance folder: {}",
                    current.display()
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&current)
                    .map_err(|e| format!("Could not create {}: {e}", current.display()))?;
            }
            Err(error) => return Err(format!("Could not inspect {}: {error}", current.display())),
        }
    }
    Ok(())
}

fn write_json_atomically<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let parent = path.parent().ok_or("Invalid metadata path")?;
    let temporary = parent.join(format!(
        ".modpack-{}.part",
        PART_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|e| format!("Could not write modpack metadata: {e}"))?;
    let result = file
        .write_all(&bytes)
        .and_then(|()| file.sync_all())
        .map_err(|e| format!("Could not save modpack metadata: {e}"));
    drop(file);
    if let Err(error) = result {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    fs::rename(&temporary, path)
        .map_err(|e| format!("Could not finish saving modpack metadata: {e}"))
}

#[allow(clippy::too_many_arguments)]
fn extract_overrides(
    archive_path: &Path,
    game: &Path,
    seen: &mut HashSet<String>,
    imported: &mut usize,
    completed: &mut usize,
    total_steps: usize,
    progress: &dyn Fn(&str, f32),
    cancelled: &dyn Fn() -> bool,
) -> Result<(), String> {
    let file = fs::File::open(archive_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut expanded = 0u64;
    let mut buffer = vec![0u8; 1 << 16];

    for i in 0..zip.len() {
        if cancelled() {
            return Err("Modpack import cancelled.".into());
        }
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let raw = entry.name().map_err(|e| e.to_string())?.into_owned();
        let relative = raw
            .strip_prefix("overrides/")
            .or_else(|| raw.strip_prefix("client-overrides/"));
        let Some(relative) = relative else {
            continue;
        };
        let path = safe_relative(relative)?;
        let key = relative.to_ascii_lowercase();
        if !seen.insert(key) {
            return Err(format!(
                "The pack contains duplicate target files: {relative}"
            ));
        }
        let expected = entry.size();
        if expanded.saturating_add(expected) > MAX_EXPANDED_BYTES {
            return Err("The modpack overrides exceed the 8 GiB extraction limit.".into());
        }
        let target = game.join(&path);
        let parent = target.parent().ok_or("Invalid override destination")?;
        ensure_safe_directory(game, parent)?;
        if target.exists() {
            return Err(format!(
                "The modpack has a duplicate override file: {relative}"
            ));
        }
        let part = parent.join(format!(
            ".{}.{}.part",
            target.file_name().unwrap_or_default().to_string_lossy(),
            PART_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let result = (|| {
            let mut output = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&part)
                .map_err(|e| e.to_string())?;
            let mut actual = 0u64;
            loop {
                if cancelled() {
                    return Err("Modpack import cancelled.".to_owned());
                }
                let n = entry.read(&mut buffer).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                actual = actual.saturating_add(n as u64);
                expanded = expanded.saturating_add(n as u64);
                if actual > expected || expanded > MAX_EXPANDED_BYTES {
                    return Err("The modpack expanded beyond its declared size.".into());
                }
                output.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
            }
            if actual != expected {
                return Err(format!("Incomplete archive entry: {relative}"));
            }
            output.sync_all().map_err(|e| e.to_string())?;
            drop(output);
            fs::rename(&part, &target).map_err(|e| e.to_string())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&part);
        }
        result?;
        *imported += 1;
        *completed += 1;
        progress(
            &format!("Importing {relative}"),
            *completed as f32 / total_steps as f32,
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sha2::Digest;
    use std::io::Write;

    fn scratch(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "starling-java-mrpack-{label}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn write_pack(path: &Path, extra: &[(&str, &[u8])]) {
        let jar = b"fake-but-hash-verified-mod";
        let hash = format!("{:x}", sha2::Sha512::digest(jar));
        let index = json!({
            "formatVersion": 1,
            "game": "minecraft",
            "versionId": "pack-test-1",
            "name": "Example Java Pack",
            "files": [{
                "path": "mods/example.jar",
                "hashes": {"sha512": hash},
                "env": {"client": "required", "server": "required"},
                "downloads": ["https://cdn.modrinth.com/data/example/example.jar"],
                "fileSize": jar.len()
            }],
            "dependencies": {
                "minecraft": "1.21.1",
                "fabric-loader": "0.16.9"
            }
        });
        let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
        zip.start_file(INDEX, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(index.to_string().as_bytes()).unwrap();
        for (name, bytes) in extra {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn parses_java_pack_loader_and_versions() {
        let root = scratch("parse");
        let file = root.join("pack.mrpack");
        write_pack(&file, &[]);
        let (_, minecraft, loader, name, version, files) =
            read_pack(&file, "fallback.mrpack").unwrap();
        assert_eq!(minecraft, "1.21.1");
        assert_eq!(
            loader,
            Some(Loader {
                kind: LoaderKind::Fabric,
                version: "0.16.9".into()
            })
        );
        assert_eq!(name, "Example Java Pack");
        assert_eq!(version, "pack-test-1");
        assert_eq!(files.len(), 1);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn imports_overrides_and_checksum_verified_client_files_into_one_instance() {
        let root = scratch("install");
        let archive = root.join("pack.mrpack");
        write_pack(
            &archive,
            &[
                ("overrides/config/example.cfg", b"setting=true"),
                ("client-overrides/options.txt", b"fov:0.5"),
                ("server-overrides/server.properties", b"server-only"),
            ],
        );
        let store = Store::new(&root.join("private"));
        let downloaded = b"fake-but-hash-verified-mod";
        let instance = import_with_download(
            &archive,
            "pack.mrpack",
            &store,
            &|_, _| {},
            &|| false,
            &|file, folder, _, _| {
                fs::create_dir_all(folder).unwrap();
                let path = folder.join(&file.name);
                fs::write(&path, downloaded).unwrap();
                Ok(path)
            },
        )
        .unwrap();
        assert_eq!(instance.name, "Example Java Pack");
        assert_eq!(
            instance.loader,
            Some(Loader {
                kind: LoaderKind::Fabric,
                version: "0.16.9".into()
            })
        );
        let game = store.game_dir(&instance).unwrap();
        assert_eq!(fs::read(game.join("mods/example.jar")).unwrap(), downloaded);
        assert_eq!(
            fs::read(game.join("config/example.cfg")).unwrap(),
            b"setting=true"
        );
        assert_eq!(fs::read(game.join("options.txt")).unwrap(), b"fov:0.5");
        assert!(!game.join("server.properties").exists());
        assert!(
            store
                .instance_dir(&instance)
                .unwrap()
                .join("modpack.json")
                .is_file()
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_path_traversal_before_creating_an_instance() {
        let root = scratch("unsafe-path");
        let archive = root.join("bad.mrpack");
        write_pack(&archive, &[("overrides/../../escape.txt", b"no")]);
        let store = Store::new(&root.join("private"));
        assert!(read_pack(&archive, "bad.mrpack").is_err());
        assert!(store.list().unwrap().is_empty());
        assert!(!root.join("escape.txt").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn removes_partial_instance_after_a_download_failure() {
        let root = scratch("rollback");
        let archive = root.join("broken-download.mrpack");
        write_pack(&archive, &[("overrides/config/partial.cfg", b"partial")]);
        let store = Store::new(&root.join("private"));
        let result = import_with_download(
            &archive,
            "broken-download.mrpack",
            &store,
            &|_, _| {},
            &|| false,
            &|_, _, _, _| Err("simulated network failure".into()),
        );
        assert!(result.is_err());
        assert!(store.list().unwrap().is_empty());
        assert!(
            fs::read_dir(root.join("private/java-instances"))
                .unwrap()
                .next()
                .is_none()
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_packs_with_more_than_eight_gib_of_client_downloads() {
        let root = scratch("download-limit");
        let file = root.join("large-pack.mrpack");
        let files: Vec<Value> = (0..9)
            .map(|index| {
                json!({
                    "path": format!("mods/mod-{index}.jar"),
                    "hashes": {"sha512": "0".repeat(128)},
                    "downloads": [format!("https://cdn.modrinth.com/data/mod-{index}/mod-{index}.jar")],
                    "fileSize": 1u64 << 30,
                    "env": {"client": "required"}
                })
            })
            .collect();
        let index = json!({
            "formatVersion": 1,
            "game": "minecraft",
            "name": "Too Large",
            "dependencies": {"minecraft": "1.21.1"},
            "files": files
        });
        let mut zip = zip::ZipWriter::new(fs::File::create(&file).unwrap());
        zip.start_file(INDEX, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(index.to_string().as_bytes()).unwrap();
        zip.finish().unwrap();
        let error = match read_pack(&file, "large-pack.mrpack") {
            Err(error) => error,
            Ok(_) => panic!("the importer accepted a pack larger than its total download limit"),
        };
        assert!(error.contains("8 GiB safety limit"), "{error}");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn refuses_files_without_checksums_or_supported_urls() {
        let root = scratch("bad-download");
        let file = root.join("bad.mrpack");
        let index = json!({
            "formatVersion": 1,
            "game": "minecraft",
            "name": "No hashes",
            "dependencies": {"minecraft": "1.21.1"},
            "files": [{
                "path": "mods/nope.jar",
                "hashes": {},
                "downloads": ["https://cdn.modrinth.com/data/nope/nope.jar"],
                "fileSize": 10
            }]
        });
        let mut zip = zip::ZipWriter::new(fs::File::create(&file).unwrap());
        zip.start_file(INDEX, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(index.to_string().as_bytes()).unwrap();
        zip.finish().unwrap();
        assert!(read_pack(&file, "fallback.mrpack").is_err());
        let _ = fs::remove_dir_all(root);
    }
}
