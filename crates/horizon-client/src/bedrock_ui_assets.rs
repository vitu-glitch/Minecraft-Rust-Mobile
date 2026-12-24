//! Verified runtime overlay of Mojang's Bedrock UI sample textures.
//!
//! The assets are not bundled in this repository or APK. Their manifest pins the exact upstream
//! Git commit and Git blob hashes; the official Bedrock Samples EULA notice is retained beside
//! the downloaded files.
use serde_json::{Value, json};
use std::{
    fs,
    io::Read,
    path::{Component, Path},
    time::Duration,
};

const MANIFEST: &str = include_str!("../../../packaging/android/bedrock-ui.json");
const MAX_FILE_BYTES: u64 = 1024 * 1024;
const UI_FOLDER: &str = "assets/minecraft/textures/gui/sprites/bedrock/ui";
const LICENSE_PATH: &str = "assets/starling/bedrock-samples-LICENSE.md";

/// Small menu-critical subset downloaded before the first GUI atlas is constructed.
/// The rest of the 263-asset overlay stays in the background path.
const FIRST_FRAME_UI_ASSETS: &[&str] = &[
    "title.png",
    "button_borderless_light",
    "button_borderless_light.png",
    "button_borderless_lighthover",
    "button_borderless_lighthover.png",
    "button_borderless_lightpressed",
    "button_borderless_lightpressed.png",
    "button_borderless_lightpressednohover",
    "button_borderless_lightpressednohover.png",
    "disabledButtonNoBorder.png",
    "focus_border_white.png",
    "realms_button_borderless_default",
    "realms_button_borderless_default.png",
    "realms_button_borderless_hover",
    "realms_button_borderless_hover.png",
    "realms_button_borderless_hover_pressed",
    "realms_button_borderless_hover_pressed.png",
    "PlaceholderStore.png",
    "minecraft_marketplace_title.png",
    "sale_banner.png",
    "saleribbon.png",
    "icon_bell.png",
    "icon_steve.png",
    "absorption_heart_half.png",
    "absorption_heart.png",
    "armor_empty.png",
    "armor_full.png",
    "armor_half.png",
    "bubble_pop.png",
    "bubble.png",
    "bubbles_empty.png",
    "bubbles_full.png",
    "experiencebarempty.png",
    "experiencebarfull.png",
    "freeze_heart_flash_half.png",
    "freeze_heart_flash.png",
    "freeze_heart_half.png",
    "freeze_heart.png",
    "hardcore_absorption_heart_half.png",
    "hardcore_absorption_heart.png",
    "hardcore_freeze_heart_flash_half.png",
    "hardcore_freeze_heart_flash.png",
    "hardcore_freeze_heart_half.png",
    "hardcore_freeze_heart.png",
    "hardcore_heart_flash_half.png",
    "hardcore_heart_flash.png",
    "hardcore_heart_half.png",
    "hardcore_poison_heart_flash_half.png",
    "hardcore_poison_heart_flash.png",
    "hardcore_poison_heart_half.png",
    "hardcore_poison_heart.png",
    "hardcore_wither_heart_flash_half.png",
    "hardcore_wither_heart_flash.png",
    "hardcore_wither_heart_half.png",
    "hardcore_wither_heart.png",
    "heart_background.png",
    "heart_blink.png",
    "heart_flash.png",
    "heart_half.png",
    "heart.png",
    "horse_heart_flash_half.png",
    "horse_heart_flash.png",
    "horse_heart_half.png",
    "horse_heart.png",
    "hotbar_0.png",
    "hotbar_1.png",
    "hotbar_2.png",
    "hotbar_3.png",
    "hotbar_4.png",
    "hotbar_5.png",
    "hotbar_6.png",
    "hotbar_7.png",
    "hotbar_8.png",
    "hotbar_end_cap",
    "hotbar_end_cap.png",
    "hotbar_start_cap",
    "hotbar_start_cap.png",
    "hunger_background.png",
    "hunger_blink.png",
    "hunger_effect_background.png",
    "hunger_effect_flash_full.png",
    "hunger_effect_flash_half.png",
    "hunger_effect_full.png",
    "hunger_effect_half.png",
    "hunger_flash_full.png",
    "hunger_flash_half.png",
    "hunger_full.png",
    "hunger_half.png",
    "pocket_ui_highlight_selected_slot.png",
    "poison_heart_flash_half.png",
    "poison_heart_flash.png",
    "poison_heart_half.png",
    "poison_heart.png",
    "selected_hotbar_slot.png",
    "toolbar_background",
    "toolbar_background.png",
    "wither_heart_flash_half.png",
    "wither_heart_flash.png",
    "wither_heart_half.png",
    "wither_heart.png",
];

fn git_blob_sha1(bytes: &[u8]) -> String {
    use sha1::Digest;
    let mut hash = sha1::Sha1::new();
    hash.update(format!("blob {}\0", bytes.len()).as_bytes());
    hash.update(bytes);
    hash.finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Maps an official Mojang resource-pack texture path to the classic asset path used by
/// Starling's HUD and touch renderer (for example ui/sprint.png -> textures/ui/sprint.png).
fn runtime_texture_alias(source: &str, name: &str) -> Result<std::path::PathBuf, String> {
    let relative = source
        .strip_prefix("resource_pack/textures/")
        .ok_or_else(|| format!("Unexpected Bedrock texture source path: {source}"))?;
    let source_path = Path::new(relative);
    if source_path.as_os_str().is_empty()
        || source_path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(format!("Invalid Bedrock texture source path: {source}"));
    }
    safe_asset_name(name)?;
    if !name.ends_with(".png") {
        return Err(format!("Invalid Bedrock PNG alias: {name}"));
    }
    // The sample's hardcore HUD assets live in ui/hardcore/, while Starling's HUD resolver
    // intentionally uses flat ui/hardcore_* keys. Keep a flattened, collision-free alias
    // from the manifest's unique asset name, while preserving the Mojang directory in the
    // verified source URL.
    Ok(Path::new("ui").join(name))
}

fn safe_asset_name(name: &str) -> Result<(), String> {
    let path = Path::new(name);
    if name.is_empty()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
        || path.components().count() != 1
        || !name.is_ascii()
    {
        return Err(format!("Invalid Bedrock UI asset name: {name}"));
    }
    Ok(())
}

fn fetch_verified(
    agent: &ureq::Agent,
    repository: &str,
    revision: &str,
    source: &str,
    expected_size: u64,
    expected_sha1: &str,
) -> Result<Vec<u8>, String> {
    if source.is_empty() || source.starts_with('/') || source.contains("..") {
        return Err(format!("Invalid Bedrock UI source path: {source}"));
    }
    if expected_size > MAX_FILE_BYTES {
        return Err(format!("Bedrock UI file exceeds 1 MiB: {source}"));
    }
    let url = format!("https://raw.githubusercontent.com/{repository}/{revision}/{source}");
    let mut bytes = Vec::with_capacity(expected_size as usize);
    agent
        .get(&url)
        .call()
        .map_err(|error| format!("{source}: {error}"))?
        .into_reader()
        .take(expected_size + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("{source}: {error}"))?;
    if bytes.len() as u64 != expected_size || git_blob_sha1(&bytes) != expected_sha1 {
        return Err(format!("Bedrock UI checksum/size mismatch: {source}"));
    }
    Ok(bytes)
}

fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("No parent folder for {}", path.display()))?;
    fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("tmp");
    let part = path.with_extension(format!("{extension}.bedrock-part"));
    fs::write(&part, bytes).map_err(|error| format!("{}: {error}", part.display()))?;
    fs::rename(&part, path).map_err(|error| {
        let _ = fs::remove_file(&part);
        format!("{}: {error}", path.display())
    })
}

/// Mojang's sample nine-slice JSON metadata becomes the PNG sidecar format already read by Starling.
fn nineslice_mcmeta(source: &[u8], name: &str) -> Result<Vec<u8>, String> {
    let value: Value = serde_json::from_slice(source)
        .map_err(|error| format!("{name}: invalid nine-slice JSON: {error}"))?;
    let size = value["base_size"]
        .as_array()
        .filter(|values| values.len() == 2)
        .ok_or_else(|| format!("{name}: missing base_size"))?;
    let width = size[0]
        .as_u64()
        .filter(|value| *value > 0)
        .ok_or_else(|| format!("{name}: invalid base width"))?;
    let height = size[1]
        .as_u64()
        .filter(|value| *value > 0)
        .ok_or_else(|| format!("{name}: invalid base height"))?;
    let border_value = &value["nineslice_size"];
    let edges = if let Some(value) = border_value.as_u64() {
        [value; 4]
    } else {
        let values = border_value
            .as_array()
            .filter(|values| values.len() == 4)
            .ok_or_else(|| format!("{name}: invalid nineslice_size"))?;
        [
            values[0]
                .as_u64()
                .ok_or_else(|| format!("{name}: invalid left border"))?,
            values[1]
                .as_u64()
                .ok_or_else(|| format!("{name}: invalid top border"))?,
            values[2]
                .as_u64()
                .ok_or_else(|| format!("{name}: invalid right border"))?,
            values[3]
                .as_u64()
                .ok_or_else(|| format!("{name}: invalid bottom border"))?,
        ]
    };
    let meta = json!({
        "gui": {
            "scaling": {
                "type": "nine_slice",
                "width": width,
                "height": height,
                "border": {
                    "left": edges[0],
                    "top": edges[1],
                    "right": edges[2],
                    "bottom": edges[3]
                },
                "stretch_inner": true
            }
        }
    });
    serde_json::to_vec(&meta).map_err(|error| error.to_string())
}

/// Loads title assets before the first GUI atlas is built, avoiding a first-run fallback to the
/// old Starling button textures.
pub fn fetch_first_frame_ui(root: &Path) -> Result<usize, String> {
    fetch_selected(root, true)
}

/// Downloads the full Bedrock UI sample overlay into the app-private resource root. Remaining
/// HUD/controller assets are safe to fetch in the background after the first frame.
pub fn fetch(root: &Path) -> Result<usize, String> {
    fetch_selected(root, false)
}

fn fetch_selected(root: &Path, first_frame_only: bool) -> Result<usize, String> {
    if !root.join("assets/minecraft").is_dir() {
        return Err(format!(
            "{} holds no prepared Minecraft resources",
            root.display()
        ));
    }
    let manifest: Value = serde_json::from_str(MANIFEST)
        .map_err(|error| format!("Invalid Bedrock UI manifest: {error}"))?;
    let repository = manifest["repository"]
        .as_str()
        .ok_or("Missing Bedrock UI repository")?;
    let revision = manifest["revision"]
        .as_str()
        .ok_or("Missing Bedrock UI revision")?;
    let files = manifest["files"]
        .as_array()
        .ok_or("Missing Bedrock UI files")?;
    if files.len() > 272 {
        return Err("Too many Bedrock UI assets in manifest".into());
    }
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .build();
    let directory = root.join(UI_FOLDER);
    fs::create_dir_all(&directory).map_err(|error| format!("{}: {error}", directory.display()))?;

    let mut written = 0usize;
    let mut checked = 0usize;
    for entry in files {
        let name = entry["name"]
            .as_str()
            .ok_or("Missing Bedrock UI asset name")?;
        if first_frame_only && !FIRST_FRAME_UI_ASSETS.contains(&name) {
            continue;
        }
        checked += 1;
        let source = entry["source"]
            .as_str()
            .ok_or("Missing Bedrock UI source")?;
        let sha1 = entry["sha1"]
            .as_str()
            .ok_or("Missing Bedrock UI Git hash")?;
        let size = entry["size"].as_u64().ok_or("Missing Bedrock UI size")?;
        safe_asset_name(name)?;
        let kind = entry["kind"]
            .as_str()
            .ok_or("Missing Bedrock UI asset kind")?;

        match kind {
            "png" => {
                if !name.ends_with(".png") {
                    return Err(format!("Expected a PNG asset: {name}"));
                }
                let target = directory.join(name);
                let relative_path = runtime_texture_alias(source, name)?;
                // The GUI sprite atlas uses gui/sprites paths; the mobile controls and HUD use
                // the same original images through the classic textures/ui names (ui/sprint,
                // ui/attack, ui/heart, etc.). Keep both names in the private resource overlay.
                let direct = root.join("assets/minecraft/textures").join(relative_path);
                let sprite_ok =
                    fs::read(&target).is_ok_and(|existing| git_blob_sha1(&existing) == sha1);
                let direct_ok =
                    fs::read(&direct).is_ok_and(|existing| git_blob_sha1(&existing) == sha1);
                if !sprite_ok || !direct_ok {
                    let bytes = fetch_verified(&agent, repository, revision, source, size, sha1)?;
                    if !sprite_ok {
                        write_atomically(&target, &bytes)?;
                        written += 1;
                    }
                    if !direct_ok {
                        write_atomically(&direct, &bytes)?;
                        written += 1;
                    }
                }
            }
            "nine_slice" => {
                if name.ends_with(".png") {
                    return Err(format!(
                        "Unexpected .png extension on metadata name: {name}"
                    ));
                }
                let image_name = format!("{name}.png");
                safe_asset_name(&image_name)?;
                // Cache the upstream source hash beside the converted sidecar. This lets
                // subsequent launches skip even the tiny metadata network requests.
                let target = directory.join(format!("{image_name}.mcmeta"));
                let stamp = directory.join(format!("{image_name}.source-sha1"));
                let current_stamp = fs::read_to_string(&stamp).ok();
                if current_stamp.as_deref() != Some(sha1) || !target.is_file() {
                    let source_bytes =
                        fetch_verified(&agent, repository, revision, source, size, sha1)?;
                    let meta = nineslice_mcmeta(&source_bytes, name)?;
                    write_atomically(&target, &meta)?;
                    write_atomically(&stamp, sha1.as_bytes())?;
                    written += 1;
                }
            }
            other => return Err(format!("Unsupported Bedrock UI manifest kind: {other}")),
        }
    }

    // Keep Mojang's exact terms beside the runtime-fetched images.
    if let Some(license) = manifest.get("license") {
        let source = license["source"]
            .as_str()
            .ok_or("Missing Bedrock UI license source")?;
        let sha1 = license["sha1"]
            .as_str()
            .ok_or("Missing Bedrock UI license hash")?;
        let size = license["size"]
            .as_u64()
            .ok_or("Missing Bedrock UI license size")?;
        let target = root.join(LICENSE_PATH);
        let existing = fs::read(&target).ok();
        if existing
            .as_deref()
            .is_none_or(|bytes| git_blob_sha1(bytes) != sha1)
        {
            let bytes = fetch_verified(&agent, repository, revision, source, size, sha1)?;
            write_atomically(&target, &bytes)?;
            written += 1;
        }
    }
    // Nine-slice metadata is kept in a renderer-side table separate from the texture atlas.
    // Refresh it after the files are in place so newly downloaded Bedrock buttons can stretch
    // their centres while preserving their original corners.
    let resources = horizon_assets::resource_source::ResourceSource::directory(root.to_path_buf());
    horizon_client_render::ui::merge_metadata(&resources);

    log::info!(
        "Bedrock UI overlay: checked {checked} Mojang assets from {revision}; downloaded/repaired {written}"
    );
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_blob_hash_includes_the_blob_header() {
        assert_eq!(
            git_blob_sha1(b""),
            "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391"
        );
    }

    #[test]
    fn converts_scalar_and_per_edge_nineslice_metadata() {
        let scalar = br#"{"nineslice_size":2,"base_size":[5,5]}"#;
        let converted = nineslice_mcmeta(scalar, "classic-button").unwrap();
        let value: Value = serde_json::from_slice(&converted).unwrap();
        assert_eq!(value["gui"]["scaling"]["width"], 5);
        assert_eq!(value["gui"]["scaling"]["height"], 5);
        assert_eq!(value["gui"]["scaling"]["border"]["left"], 2);
        assert_eq!(value["gui"]["scaling"]["border"]["bottom"], 2);

        let edges = br#"{"nineslice_size":[1,2,3,4],"base_size":[10,22]}"#;
        let converted = nineslice_mcmeta(edges, "hotbar_end_cap").unwrap();
        let value: Value = serde_json::from_slice(&converted).unwrap();
        assert_eq!(value["gui"]["scaling"]["border"]["left"], 1);
        assert_eq!(value["gui"]["scaling"]["border"]["top"], 2);
        assert_eq!(value["gui"]["scaling"]["border"]["right"], 3);
        assert_eq!(value["gui"]["scaling"]["border"]["bottom"], 4);
    }

    #[test]
    fn official_mobile_control_textures_are_declared_and_get_classic_aliases() {
        let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
        let files = manifest["files"].as_array().unwrap();
        for name in [
            "attack.png",
            "attack_pressed.png",
            "interact.png",
            "interact_pressed.png",
            "jump.png",
            "jump_pressed.png",
            "sneak.png",
            "sneak_pressed.png",
            "sprint.png",
            "sprint_pressed.png",
            "joystick_frame.png",
            "joystick_knob.png",
            "controller_glyph.png",
            "controller_glyph_color.png",
            "gamepad_icon_button.png",
            "gamepad_icon_dpad.png",
            "gamepad_icon_left_bumper.png",
            "gamepad_icon_left_trigger.png",
            "gamepad_icon_right_bumper.png",
            "gamepad_icon_right_trigger.png",
            "gamepad_icon_thumbstick.png",
            "generic_face_button_down.png",
            "generic_face_button_left.png",
            "generic_face_button_right.png",
            "generic_face_button_up.png",
            "generic_dpad_up.png",
            "generic_dpad_down.png",
            "generic_dpad_left.png",
            "generic_dpad_right.png",
            "generic_select_button.png",
            "generic_start_button.png",
            "ps4_face_button_down.png",
            "ps4_face_button_left.png",
            "ps4_face_button_right.png",
            "ps4_face_button_up.png",
            "ps5_face_button_down.png",
            "ps5_face_button_left.png",
            "ps5_face_button_right.png",
            "ps5_face_button_up.png",
        ] {
            let entry = files.iter().find(|entry| entry["name"] == name).unwrap();
            let source = entry["source"].as_str().unwrap();
            let alias = runtime_texture_alias(source, name).unwrap();
            assert_eq!(alias, Path::new("ui").join(name));
        }
    }

    #[test]
    fn flattens_hardcore_heart_texture_paths_to_the_hud_aliases() {
        let path = runtime_texture_alias(
            "resource_pack/textures/ui/hardcore/heart.png",
            "hardcore_heart.png",
        )
        .unwrap();
        assert_eq!(path, Path::new("ui/hardcore_heart.png"));
    }

    #[test]
    fn first_frame_ui_subset_is_complete_and_only_references_pinned_assets() {
        let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
        let files = manifest["files"].as_array().unwrap();
        for name in FIRST_FRAME_UI_ASSETS {
            assert!(
                files.iter().any(|entry| entry["name"] == *name),
                "Missing title-critical Bedrock asset: {name}"
            );
        }
        assert!(FIRST_FRAME_UI_ASSETS.contains(&"button_borderless_lightpressed.png"));
        assert!(FIRST_FRAME_UI_ASSETS.contains(&"focus_border_white.png"));
        assert!(FIRST_FRAME_UI_ASSETS.contains(&"realms_button_borderless_hover_pressed.png"));
        assert!(FIRST_FRAME_UI_ASSETS.contains(&"title.png"));
    }

    #[test]
    fn pinned_manifest_has_unique_safe_mojang_sources() {
        let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
        let files = manifest["files"].as_array().unwrap();
        assert!(!files.is_empty());
        let mut names = std::collections::HashSet::new();
        for entry in files {
            let name = entry["name"].as_str().unwrap();
            let source = entry["source"].as_str().unwrap();
            let kind = entry["kind"].as_str().unwrap();
            safe_asset_name(name).unwrap();
            assert!(
                names.insert(name),
                "duplicate Bedrock UI asset name: {name}"
            );
            assert!(source.starts_with("resource_pack/textures/"), "{source}");
            assert!(!source.contains(".."), "{source}");
            match kind {
                "png" => {
                    assert!(name.ends_with(".png"));
                    runtime_texture_alias(source, name).unwrap();
                }
                "nine_slice" => {
                    assert!(!name.ends_with(".png"));
                    assert!(source.ends_with(".json"));
                }
                _ => panic!("unsupported Bedrock UI asset kind: {kind}"),
            }
        }
        let license = &manifest["license"];
        assert_eq!(license["source"], "LICENSE.md");
        assert!(license["size"].as_u64().unwrap() <= MAX_FILE_BYTES);
    }

    #[test]
    fn manifest_covers_touch_menu_hud_and_gamepad_glyphs() {
        let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
        let files = manifest["files"].as_array().unwrap();
        let required = [
            // Bedrock touch controls and pressed variants.
            "attack.png",
            "attack_pressed.png",
            "interact.png",
            "interact_pressed.png",
            "jump.png",
            "jump_pressed.png",
            "sneak.png",
            "sneak_pressed.png",
            "sprint.png",
            "sprint_pressed.png",
            "joystick_frame.png",
            "joystick_knob.png",
            "pause_icon.png",
            "gear.png",
            "inventory_icon.png",
            "icon_bell.png",
            "button_borderless_light.png",
            "button_borderless_lighthover.png",
            "button_borderless_lightpressed.png",
            "disabledButtonNoBorder.png",
            "focus_border_white.png",
            "PlaceholderStore.png",
            "minecraft_marketplace_title.png",
            "sale_banner.png",
            "realms_button_borderless_default.png",
            "realms_button_borderless_hover.png",
            "realms_button_borderless_hover_pressed.png",
            "realms_button_borderless_default",
            "realms_button_borderless_hover",
            "realms_button_borderless_hover_pressed",
            // Generic gamepad family.
            "generic_face_button_down.png",
            "generic_face_button_right.png",
            "generic_face_button_left.png",
            "generic_face_button_up.png",
            "generic_dpad_up.png",
            "generic_dpad_down.png",
            "generic_dpad_left.png",
            "generic_dpad_right.png",
            "generic_select_button.png",
            "generic_start_button.png",
            // PlayStation 4 and 5 face buttons, D-pad, select and start.
            "ps4_face_button_down.png",
            "ps4_face_button_right.png",
            "ps4_face_button_left.png",
            "ps4_face_button_up.png",
            "ps4_dpad_up.png",
            "ps4_dpad_down.png",
            "ps4_dpad_left.png",
            "ps4_dpad_right.png",
            "ps4_select_button.png",
            "ps4_start_button.png",
            "ps5_face_button_down.png",
            "ps5_face_button_right.png",
            "ps5_face_button_left.png",
            "ps5_face_button_up.png",
            "ps5_dpad_up.png",
            "ps5_dpad_down.png",
            "ps5_dpad_left.png",
            "ps5_dpad_right.png",
            "ps5_select_button.png",
            "ps5_start_button.png",
            // Shared bumpers, triggers and sticks.
            "gamepad_icon_left_bumper.png",
            "gamepad_icon_right_bumper.png",
            "gamepad_icon_left_trigger.png",
            "gamepad_icon_right_trigger.png",
            "gamepad_icon_thumbstick.png",
        ];
        for name in required {
            assert!(
                files.iter().any(|entry| entry["name"] == name),
                "Missing Bedrock UI manifest asset: {name}"
            );
        }
    }

    #[test]
    fn rejects_paths_and_unexpected_asset_kinds() {
        assert!(safe_asset_name("../escape.png").is_err());
        assert!(safe_asset_name("nested/icon.png").is_err());
        assert!(safe_asset_name("icon.png").is_ok());
    }
}
