#!/usr/bin/env python3
"""Stage Starling into Amethyst's Android app so Java Edition runs inside one APK.

The upstream Java renderer/launcher is pinned by the workflow. This script only
stages the existing Starling sources, resources, assets and already-built Rust
libraries into that app before Gradle performs the final manifest/resource/dex
merge. It never edits the checked-out Amethyst Git history.
"""
from __future__ import annotations

import argparse
import shutil
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

ANDROID = "http://schemas.android.com/apk/res/android"
TOOLS = "http://schemas.android.com/tools"
ET.register_namespace("android", ANDROID)
ET.register_namespace("tools", TOOLS)


def a(name: str) -> str:
    return f"{{{ANDROID}}}{name}"


def copy_file(source: Path, target: Path) -> None:
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(source, target)


def merge_resources(root: Path, app: Path) -> None:
    source = root / "packaging/android/res"
    target = app / "src/main/res"
    rename = {
        Path("values/themes.xml"): Path("values/starling_themes.xml"),
        Path("values-v31/themes.xml"): Path("values-v31/starling_themes.xml"),
        Path("xml/shortcuts.xml"): Path("xml/starling_shortcuts.xml"),
    }
    for item in source.rglob("*"):
        if not item.is_file():
            continue
        relative = item.relative_to(source)
        relative = rename.get(relative, relative)
        copy_file(item, target / relative)

    # build_apk.py derives these colors from the Rust theme palette.
    generated_colors = root / "target/android/res/values/starling-colors.xml"
    if not generated_colors.is_file():
        raise SystemExit("Starling's generated color resources are missing from target/android/res.")
    copy_file(generated_colors, target / "values/starling-colors.xml")


def stage_icons(root: Path, app: Path) -> None:
    icons = root / "packaging/icons/hicolor"
    mapping = {
        "mipmap-mdpi": "48x48",
        "mipmap-hdpi": "64x64",
        "mipmap-xhdpi": "128x128",
        "mipmap-xxhdpi": "128x128",
        "mipmap-xxxhdpi": "256x256",
    }
    for folder, size in mapping.items():
        source = icons / size / "apps/horizon.png"
        if not source.is_file():
            raise SystemExit(f"Missing Starling icon: {source}")
        dest = app / "src/main/res" / folder
        dest.mkdir(parents=True, exist_ok=True)
        for name in ("ic_launcher.png", "ic_launcher_round.png", "ic_launcher_foreground.png"):
            # Android resource names ignore file extensions: keeping Amethyst's
            # same-name WebP alongside Starling's PNG makes resource merging fail.
            legacy_webp = dest / (Path(name).stem + ".webp")
            if legacy_webp.exists():
                legacy_webp.unlink()
            copy_file(source, dest / name)

    # Replace Amethyst's adaptive icon too; otherwise Android 8+ would show
    # its old icon even though the legacy density PNGs were replaced.
    values = app / "src/main/res/values"
    values.mkdir(parents=True, exist_ok=True)
    (values / "starling_icon.xml").write_text(
        '<resources><color name="starling_icon_background">#16161C</color></resources>\n',
        encoding="utf-8",
    )
    adaptive = app / "src/main/res/mipmap-anydpi-v26"
    adaptive.mkdir(parents=True, exist_ok=True)
    adaptive_xml = (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
        '    <background android:drawable="@color/starling_icon_background"/>\n'
        '    <foreground android:drawable="@mipmap/ic_launcher_foreground"/>\n'
        '</adaptive-icon>\n'
    )
    (adaptive / "ic_launcher.xml").write_text(adaptive_xml, encoding="utf-8")
    (adaptive / "ic_launcher_round.xml").write_text(adaptive_xml, encoding="utf-8")


def stage_sources_assets_and_libraries(root: Path, app: Path, abi: str) -> None:
    java_source = root / "packaging/android/java"
    java_target = app / "src/main/java"
    if not java_source.is_dir():
        raise SystemExit(f"Missing Starling Android Java sources: {java_source}")
    for item in java_source.rglob("*.java"):
        copy_file(item, java_target / item.relative_to(java_source))

    # The standalone Starling staging build generates io.github.juanluci.starling.R,
    # while Amethyst's final Gradle namespace generates net.kdt.pojavlaunch.R.
    # Add the engine R import only to the merged Gradle sources, after the
    # intermediate Starling build has already compiled its own resource namespace.
    for name in ("StarlingActivity.java", "DiagnosticsActivity.java"):
        staged = java_target / "io/github/juanluci/starling" / name
        source = staged.read_text(encoding="utf-8")
        package_line = "package io.github.juanluci.starling;\n"
        if package_line not in source:
            raise SystemExit(f"Could not find Starling package declaration in {name}.")
        if "import net.kdt.pojavlaunch.R;" not in source:
            staged.write_text(
                source.replace(
                    package_line,
                    package_line + "\nimport net.kdt.pojavlaunch.R;\n",
                    1,
                ),
                encoding="utf-8",
            )

    merge_resources(root, app)
    stage_icons(root, app)

    built_assets = root / "target/android/assets"
    if not built_assets.is_dir():
        raise SystemExit("Run packaging/android/build_apk.py first; target/android/assets is missing.")
    asset_target = app / "src/main/assets"
    for item in built_assets.rglob("*"):
        if item.is_file():
            copy_file(item, asset_target / item.relative_to(built_assets))

    # Keep license texts and third-party notices inside the installable APK,
    # not just in the source repository.
    license_target = asset_target / "licenses"
    license_target.mkdir(parents=True, exist_ok=True)
    copy_file(root / "LICENSES/Amethyst-LGPL-3.0.txt", license_target / "Amethyst-LGPL-3.0.txt")
    copy_file(root / "THIRD_PARTY_NOTICES.md", license_target / "THIRD_PARTY_NOTICES.md")
    (license_target / "AMETHYST_SOURCE_COMMIT.txt").write_text(
        "AngelAuraMC/Amethyst-Android\n"
        "9423d6054115767b56de7ed0b83ed18fc1eba3c2\n",
        encoding="utf-8",
    )

    output = root / "target/android"
    native_target = app / "src/main/jniLibs" / abi
    native_target.mkdir(parents=True, exist_ok=True)
    libraries = sorted(output.glob("*.so"))
    required = output / "libhorizon_android.so"
    if not required.is_file():
        raise SystemExit("The Starling native library was not built (libhorizon_android.so).")
    for library in libraries:
        if library.name.endswith("-symbols.so"):
            continue
        # The Amethyst NDK build supplies its own C++ runtime. The Starling
        # libraries use the same Android NDK ABI and can resolve it there.
        if library.name == "libc++_shared.so":
            continue
        copy_file(library, native_target / library.name)


def patch_gradle(root: Path, app: Path, abi: str) -> None:
    path = app / "build.gradle"
    content = path.read_text(encoding="utf-8")
    replacements = [
        ('applicationId "org.angelauramc.amethyst"', 'applicationId "io.github.juanluci.starling"'),
        ("applicationIdSuffix '.debug'", "applicationIdSuffix '.preview'"),
        ("minSdkVersion 21", "minSdkVersion 26"),
        ("targetSdkVersion 34", "targetSdkVersion 35"),
        ("versionCode 10000000", "versionCode 15"),
        ("versionName getVersionName()", 'versionName "0.9.0-preview"'),
        ('keyAlias "androiddebugkey"', 'keyAlias "horizon-debug"'),
        ('resValue "string", "app_name", "Amethyst (Debug)"', 'resValue "string", "app_name", "Minecraft Rust"'),
        ('resValue "string", "app_short_name", "Amethyst (Debug)"', 'resValue "string", "app_short_name", "Minecraft Rust"'),
        ("'org.angelauramc.amethyst.debug'", "'io.github.juanluci.starling.preview'"),
        ("'org.angelauramc.amethyst.scoped.gamefolder.debug'", "'io.github.juanluci.starling.preview.scoped.gamefolder'"),
        ("'org.angelauramc.amethyst.scoped.controlfolder.debug'", "'io.github.juanluci.starling.preview.scoped.controlfolder'"),
        ('ndkVersion = "27.3.13750724"', 'ndkVersion = "28.2.13676358"'),
    ]
    for old, new in replacements:
        if old not in content:
            raise SystemExit(f"Could not find expected Amethyst Gradle setting: {old}")
        content = content.replace(old, new)

    # Build only the ABI selected by the existing Starling Android matrix.
    marker = "        multiDexEnabled true //important\n"
    if marker not in content:
        raise SystemExit("Could not find Amethyst defaultConfig multidex marker.")
    content = content.replace(
        marker,
        marker + f'        ndk {{ abiFilters.add("{abi}") }}\n',
        1,
    )
    path.write_text(content, encoding="utf-8")

    # Sign the merged APK with the same debug/preview key used by Starling.
    root_keystore = root / "target/android/debug.keystore"
    if root_keystore.is_file():
        copy_file(root_keystore, app / "debug.keystore")
    elif not (app / "debug.keystore").is_file():
        raise SystemExit("Starling preview debug.keystore is missing.")


def patch_pojav_identity(app: Path) -> None:
    tools_file = app / "src/main/java/net/kdt/pojavlaunch/Tools.java"
    if tools_file.is_file():
        content = tools_file.read_text(encoding="utf-8")
        content = content.replace('APP_NAME = "Amethyst"', 'APP_NAME = "Minecraft Rust"')
        legacy_storage = 'public static String DIR_GAME_HOME = Environment.getExternalStorageDirectory().getAbsolutePath() + "/games/Amethyst";'
        if legacy_storage not in content:
            raise SystemExit("Could not find Amethyst's default storage path to migrate.")
        content = content.replace(legacy_storage, 'public static String DIR_GAME_HOME = null;')
        old_storage_root = """    private static File getPojavStorageRoot(Context ctx) {
        if(SDK_INT >= 29) {
            return ctx.getExternalFilesDir(null);
        }else{
            return new File(Environment.getExternalStorageDirectory(),"games/Amethyst");
        }
    }"""
        new_storage_root = """    private static File getPojavStorageRoot(Context ctx) {
        return ctx.getExternalFilesDir(null);
    }"""
        if old_storage_root not in content:
            raise SystemExit("Could not find Amethyst's storage root implementation.")
        content = content.replace(old_storage_root, new_storage_root)
        tools_file.write_text(content, encoding="utf-8")

    storage_activity = app / "src/main/java/net/kdt/pojavlaunch/TestStorageActivity.java"
    content = storage_activity.read_text(encoding="utf-8")
    permission_gate = """        if(Build.VERSION.SDK_INT >= 23 && Build.VERSION.SDK_INT < 29 && !isStorageAllowed(this)) requestStoragePermission();
        else exit();"""
    if permission_gate not in content:
        raise SystemExit("Could not find the legacy shared-storage permission gate.")
    content = content.replace(permission_gate, "        exit();")
    storage_activity.write_text(content, encoding="utf-8")

    strings = app / "src/main/res/values/strings.xml"
    if strings.is_file():
        content = strings.read_text(encoding="utf-8")
        content = content.replace(
            '<string name="app_name" translatable="false">Amethyst</string>',
            '<string name="app_name" translatable="false">Minecraft Rust</string>',
        )
        strings.write_text(content, encoding="utf-8")


def append_permission(manifest: ET.Element, name: str, max_sdk: int | None = None) -> None:
    existing = next(
        (item for item in manifest.findall("uses-permission") if item.get(a("name")) == name),
        None,
    )
    if existing is not None:
        if max_sdk is not None:
            current = existing.get(a("maxSdkVersion"))
            if current is None or int(current) < max_sdk:
                existing.set(a("maxSdkVersion"), str(max_sdk))
        return
    attrs = {a("name"): name}
    if max_sdk is not None:
        attrs[a("maxSdkVersion")] = str(max_sdk)
    ET.SubElement(manifest, "uses-permission", attrs)


def add_child(parent: ET.Element, tag: str, attrs: dict[str, str]) -> ET.Element:
    node = ET.SubElement(parent, tag)
    for key, value in attrs.items():
        node.set(a(key), value)
    return node


def patch_manifest(root: Path, app: Path) -> None:
    manifest_path = app / "src/main/AndroidManifest.xml"
    tree = ET.parse(manifest_path)
    manifest = tree.getroot()
    application = manifest.find("application")
    if application is None:
        raise SystemExit("Amethyst manifest has no <application>.")

    # Pojav's Application must not initialize its account store, runtime manager,
    # and background workers in Starling's own Rust processes. Keep every Java UI/game
    # entry point in a dedicated process; only opening Java starts Pojav's Application.
    application.attrib.pop(a("process"), None)
    application.set(a("name"), "io.github.juanluci.starling.StarlingApplication")
    java_launcher_activities = {
        ".MissingStorageActivity",
        ".TestStorageActivity",
        ".LauncherActivity",
        ".ImportControlActivity",
    }
    java_game_activities = {
        ".MainActivity",
        ".CustomControlsActivity",
        ".FatalErrorActivity",
        ".ShowErrorActivity",
        ".ExitActivity",
    }
    for activity in list(application.findall("activity")):
        name = activity.get(a("name"))
        if name in java_launcher_activities:
            activity.set(a("process"), ":java_launcher")
        elif name in java_game_activities:
            activity.set(a("process"), ":java_game")
        if name == ".TestStorageActivity":
            for intent_filter in list(activity.findall("intent-filter")):
                actions = [x.get(a("name")) for x in intent_filter.findall("action")]
                if "android.intent.action.MAIN" in actions:
                    activity.remove(intent_filter)
            activity.set(a("exported"), "false")

    for service in list(application.findall("service")):
        name = service.get(a("name"))
        if name == ".services.ProgressService":
            service.set(a("process"), ":java_launcher")
        elif name == ".services.GameService":
            service.set(a("process"), ":java_game")

    for provider in list(application.findall("provider")):
        if provider.get(a("name")) == ".scoped.FolderProvider":
            provider.set(a("process"), ":java_launcher")

    # Permissions Starling needs in addition to the Java launcher's set.
    for permission, max_sdk in (
        ("android.permission.INTERNET", None),
        ("android.permission.ACCESS_NETWORK_STATE", None),
        ("android.permission.MANAGE_EXTERNAL_STORAGE", None),
        ("android.permission.WRITE_EXTERNAL_STORAGE", 29),
        ("android.permission.READ_EXTERNAL_STORAGE", 32),
        ("android.permission.REQUEST_INSTALL_PACKAGES", None),
        ("android.permission.FOREGROUND_SERVICE", None),
        ("android.permission.FOREGROUND_SERVICE_DATA_SYNC", None),
        ("android.permission.POST_NOTIFICATIONS", None),
        ("android.permission.VIBRATE", None),
        ("android.permission.RECORD_AUDIO", None),
    ):
        append_permission(manifest, permission, max_sdk)

    # Starling's screens and document/update helpers.
    launcher = add_child(application, "activity", {
        "name": "io.github.juanluci.starling.LauncherActivity",
        "exported": "true",
        "process": ":starling_launcher",
        "taskAffinity": "io.github.juanluci.starling.preview.launcher",
        "excludeFromRecents": "true",
        "noHistory": "true",
        "theme": "@android:style/Theme.Translucent.NoTitleBar",
    })
    alias = add_child(application, "activity-alias", {
        "name": "io.github.juanluci.starling.StarlingActivity",
        "targetActivity": "io.github.juanluci.starling.LauncherActivity",
        "exported": "true",
    })
    shortcut = ET.SubElement(alias, "meta-data")
    shortcut.set(a("name"), "android.app.shortcuts")
    shortcut.set(a("resource"), "@xml/starling_shortcuts")
    launch_filter = ET.SubElement(alias, "intent-filter")
    ET.SubElement(launch_filter, "action", {a("name"): "android.intent.action.MAIN"})
    ET.SubElement(launch_filter, "category", {a("name"): "android.intent.category.LAUNCHER"})

    game = add_child(application, "activity", {
        "name": "io.github.juanluci.starling.GameActivity",
        "exported": "true",
        "process": ":starling",
        "launchMode": "singleTask",
        "screenOrientation": "sensorLandscape",
        "resizeableActivity": "false",
        "theme": "@style/Starling.Game",
        "configChanges": "mcc|mnc|locale|touchscreen|keyboard|keyboardHidden|navigation|screenLayout|fontScale|uiMode|orientation|density|screenSize|smallestScreenSize|layoutDirection|colorMode|fontWeightAdjustment|grammaticalGender",
    })
    lib_name = ET.SubElement(game, "meta-data")
    lib_name.set(a("name"), "android.app.lib_name")
    lib_name.set(a("value"), "horizon_android")
    func_name = ET.SubElement(game, "meta-data")
    func_name.set(a("name"), "android.app.func_name")
    func_name.set(a("value"), "starling_on_create")

    add_child(application, "activity", {
        "name": "io.github.juanluci.starling.DiagnosticsActivity",
        "exported": "true",
        "process": ":starling_diagnostics",
        "theme": "@style/Starling.Game",
        "hardwareAccelerated": "false",
    })
    add_child(application, "service", {
        "name": "io.github.juanluci.starling.WorkService",
        "exported": "false",
        "process": ":starling",
        "foregroundServiceType": "dataSync",
    })
    add_child(application, "provider", {
        "name": "io.github.juanluci.starling.UpdateProvider",
        "authorities": "io.github.juanluci.starling.preview.updates",
        "process": ":starling_documents",
        "exported": "false",
        "grantUriPermissions": "true",
    })
    provider = add_child(application, "provider", {
        "name": "io.github.juanluci.starling.GameFolderProvider",
        "authorities": "io.github.juanluci.starling.preview.documents",
        "process": ":starling_documents",
        "exported": "true",
        "grantUriPermissions": "true",
        "permission": "android.permission.MANAGE_DOCUMENTS",
    })
    provider_filter = ET.SubElement(provider, "intent-filter")
    ET.SubElement(provider_filter, "action", {a("name"): "android.content.action.DOCUMENTS_PROVIDER"})

    # Vulkan is optional: older and low-end phones may use the OpenGL ES path.
    for feature in manifest.findall("uses-feature"):
        if feature.get(a("name")) == "android.hardware.vulkan.version":
            feature.set(a("required"), "false")
    if not any(x.get(a("name")) == "android.hardware.touchscreen" for x in manifest.findall("uses-feature")):
        ET.SubElement(manifest, "uses-feature", {
            a("name"): "android.hardware.touchscreen",
            a("required"): "false",
        })

    queries = manifest.find("queries")
    if queries is None:
        queries = ET.SubElement(manifest, "queries")
    if not any(x.get(a("name")) == "dev.horizon.android" for x in queries.findall("package")):
        ET.SubElement(queries, "package", {a("name"): "dev.horizon.android"})

    # The application and Starling share the same branding and process model.
    application.set(a("label"), "@string/app_name")
    application.set(a("icon"), "@mipmap/ic_launcher")
    application.set(a("isGame"), "true")
    application.set(a("appCategory"), "game")
    application.set(a("extractNativeLibs"), "true")
    tree.write(manifest_path, encoding="utf-8", xml_declaration=True)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    parser.add_argument("--amethyst", type=Path, required=True)
    parser.add_argument("--abi", required=True, choices=("arm64-v8a", "armeabi-v7a", "x86", "x86_64"))
    args = parser.parse_args()

    root = args.root.resolve()
    app = args.amethyst.resolve() / "app_pojavlauncher"
    if not app.is_dir():
        sys.exit(f"Amethyst Android app source was not found: {app}")

    stage_sources_assets_and_libraries(root, app, args.abi)
    patch_gradle(root, app, args.abi)
    patch_pojav_identity(app)
    patch_manifest(root, app)
    print(f"Staged Minecraft Rust + Amethyst Java engine for {args.abi} in {app}")


if __name__ == "__main__":
    main()
