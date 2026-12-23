//! Downloads the original Minecraft 1.20.1 cherry-grove title panorama from Mojang's
//! official asset index. The six PNG files stay in the user's private resource directory,
//! are verified against the asset index, and are never included in the APK or repository.
use serde_json::{Value, json};
use std::{fs, io::Read, path::Path, time::Duration};

const VERSION: &str = "1.20.1";
const VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const PANORAMA_DIRECTORY: &str = "assets/minecraft/textures/gui/title/background";
const STAMP_FILE: &str = "horizon-title-panorama-1.20.1.json";
const MAX_VERSION_MANIFEST_BYTES: u64 = 4 * 1024 * 1024;
const MAX_VERSION_JSON_BYTES: u64 = 2 * 1024 * 1024;
const MAX_ASSET_INDEX_BYTES: u64 = 48 * 1024 * 1024;
const MAX_FACE_BYTES: u64 = 8 * 1024 * 1024;

fn sha1(bytes: &[u8]) -> String {
    use sha1::Digest;
    sha1::Sha1::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn valid_sha1(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn trusted_metadata_url(value: &str) -> bool {
    value.starts_with("https://piston-meta.mojang.com/")
        || value.starts_with("https://piston-data.mojang.com/")
}

fn read_url(agent: &ureq::Agent, url: &str, maximum: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    agent
        .get(url)
        .call()
        .map_err(|error| format!("{url}: {error}"))?
        .into_reader()
        .take(maximum + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("{url}: {error}"))?;
    if bytes.len() as u64 > maximum {
        return Err(format!("Mojang response exceeds {maximum} bytes: {url}"));
    }
    Ok(bytes)
}

fn json_url(agent: &ureq::Agent, url: &str, maximum: u64) -> Result<Value, String> {
    if !trusted_metadata_url(url) {
        return Err(format!("Untrusted Mojang metadata URL: {url}"));
    }
    let bytes = read_url(agent, url, maximum)?;
    serde_json::from_slice(&bytes).map_err(|error| format!("{url}: invalid JSON: {error}"))
}

fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("No parent folder for {}", path.display()))?;
    fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    let part = path.with_extension("panorama-part");
    fs::write(&part, bytes).map_err(|error| format!("{}: {error}", part.display()))?;
    fs::rename(&part, path).map_err(|error| {
        let _ = fs::remove_file(&part);
        format!("{}: {error}", path.display())
    })
}

fn cached_faces_match(root: &Path) -> bool {
    let stamp_path = root.join(STAMP_FILE);
    let Ok(stamp_bytes) = fs::read(stamp_path) else {
        return false;
    };
    let Ok(stamp) = serde_json::from_slice::<Value>(&stamp_bytes) else {
        return false;
    };
    if stamp["version"].as_str() != Some(VERSION) {
        return false;
    }
    let Some(faces) = stamp["faces"].as_array() else {
        return false;
    };
    if faces.len() != 6 {
        return false;
    }
    let directory = root.join(PANORAMA_DIRECTORY);
    faces.iter().enumerate().all(|(index, entry)| {
        let Some(hash) = entry["hash"].as_str() else {
            return false;
        };
        let Some(size) = entry["size"].as_u64() else {
            return false;
        };
        if !valid_sha1(hash) || size > MAX_FACE_BYTES {
            return false;
        }
        fs::read(directory.join(format!("panorama_{index}.png")))
            .is_ok_and(|bytes| bytes.len() as u64 == size && sha1(&bytes) == hash)
    })
}

/// Downloads and verifies the six 1.20.1 cherry-grove panorama faces into the user's
/// prepared resource root. Resource packs still take precedence over these base-game files.
pub fn fetch(root: &Path) -> Result<usize, String> {
    if !root.join("assets/minecraft").is_dir() {
        return Err(format!(
            "{} holds no prepared Minecraft resources",
            root.display()
        ));
    }
    if cached_faces_match(root) {
        return Ok(0);
    }

    let agent = ureq::AgentBuilder::new()
        .redirects(3)
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(40))
        .build();

    let manifest = json_url(&agent, VERSION_MANIFEST_URL, MAX_VERSION_MANIFEST_BYTES)?;
    let version_url = manifest["versions"]
        .as_array()
        .and_then(|versions| {
            versions
                .iter()
                .find(|entry| entry["id"].as_str() == Some(VERSION))
        })
        .and_then(|entry| entry["url"].as_str())
        .ok_or_else(|| format!("Minecraft {VERSION} is missing from Mojang's version manifest"))?;
    let version_info = json_url(&agent, version_url, MAX_VERSION_JSON_BYTES)?;
    let index_url = version_info["assetIndex"]["url"]
        .as_str()
        .ok_or("Minecraft version metadata has no assetIndex URL")?;
    let asset_index = json_url(&agent, index_url, MAX_ASSET_INDEX_BYTES)?;
    let objects = asset_index["objects"]
        .as_object()
        .ok_or("Minecraft asset index has no objects map")?;

    let directory = root.join(PANORAMA_DIRECTORY);
    fs::create_dir_all(&directory).map_err(|error| format!("{}: {error}", directory.display()))?;

    // Stage and verify all six faces before touching the active panorama. A failed network
    // request therefore cannot leave a mixture of an old panorama and newly downloaded faces.
    // A stale staging folder is never trusted and is discarded at the beginning of each try.
    let staging = root.join("horizon-title-panorama-1.20.1.pending");
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|error| format!("{}: {error}", staging.display()))?;
    let mut stamp_faces = Vec::with_capacity(6);
    let mut downloaded = 0usize;

    for face in 0..6 {
        let name = format!("minecraft/textures/gui/title/background/panorama_{face}.png");
        let object = objects
            .get(&name)
            .ok_or_else(|| format!("Minecraft {VERSION} asset index has no {name}"))?;
        let hash = object["hash"]
            .as_str()
            .ok_or_else(|| format!("Minecraft {VERSION} asset has no hash: {name}"))?;
        if !valid_sha1(hash) {
            return Err(format!(
                "Invalid SHA-1 in Minecraft {VERSION} asset index: {name}"
            ));
        }
        let size = object["size"]
            .as_u64()
            .ok_or_else(|| format!("Minecraft {VERSION} asset has no size: {name}"))?;
        if size == 0 || size > MAX_FACE_BYTES {
            return Err(format!(
                "Minecraft title panorama face has an invalid size: {name}"
            ));
        }

        let target = directory.join(format!("panorama_{face}.png"));
        let staged = staging.join(format!("panorama_{face}.png"));
        let existing = fs::read(&target).ok();
        let existing_matches = existing
            .as_ref()
            .is_some_and(|bytes| bytes.len() as u64 == size && sha1(bytes) == hash);
        if existing_matches {
            write_atomically(&staged, existing.as_deref().unwrap())?;
        } else {
            let url = format!(
                "https://resources.download.minecraft.net/{}/{}",
                &hash[..2],
                hash
            );
            let bytes = read_url(&agent, &url, MAX_FACE_BYTES)?;
            if bytes.len() as u64 != size || sha1(&bytes) != hash {
                return Err(format!(
                    "Minecraft title panorama checksum/size mismatch: {name}"
                ));
            }
            write_atomically(&staged, &bytes)?;
            downloaded += 1;
        }
        stamp_faces.push(json!({ "hash": hash, "size": size }));
    }

    // Every file in the staging folder is now verified. Replace the active faces only after
    // all network requests have succeeded, then remove the temporary folder.
    for face in 0..6 {
        let source = staging.join(format!("panorama_{face}.png"));
        let target = directory.join(format!("panorama_{face}.png"));
        fs::rename(&source, &target)
            .map_err(|error| format!("{} -> {}: {error}", source.display(), target.display()))?;
    }
    fs::remove_dir_all(&staging).map_err(|error| format!("{}: {error}", staging.display()))?;

    let stamp = json!({
        "version": VERSION,
        "faces": stamp_faces,
    });
    let bytes = serde_json::to_vec(&stamp)
        .map_err(|error| format!("Could not encode panorama cache stamp: {error}"))?;
    write_atomically(&root.join(STAMP_FILE), &bytes)?;

    log::info!(
        "Cherry-grove title panorama: checked six original Minecraft {VERSION} faces; downloaded/repaired {downloaded}"
    );
    Ok(downloaded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_is_the_standard_asset_checksum() {
        assert_eq!(sha1(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn only_sha1_hex_digests_are_accepted() {
        assert!(valid_sha1("0123456789abcdef0123456789abcdef01234567"));
        assert!(!valid_sha1("0123456789abcdef"));
        assert!(!valid_sha1("0123456789abcdef0123456789abcdef0123456z"));
    }

    #[test]
    fn metadata_urls_are_limited_to_mojang_hosts() {
        assert!(trusted_metadata_url(
            "https://piston-meta.mojang.com/v1/packages/example/version.json"
        ));
        assert!(trusted_metadata_url(
            "https://piston-data.mojang.com/v1/packages/example/assets.json"
        ));
        assert!(!trusted_metadata_url("https://example.com/version.json"));
        assert!(!trusted_metadata_url(
            "http://piston-meta.mojang.com/version.json"
        ));
    }
}
