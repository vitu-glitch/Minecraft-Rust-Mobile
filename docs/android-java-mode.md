# Android Java mode

## Goal

Add an optional Java Edition runtime to the Android launcher so a player can create isolated
Minecraft instances and run the original Java client with Fabric, Quilt, Forge or NeoForge.
Keep Starling's native Rust game available as a separate mode. Do not describe Starling-native
`.hmod` or `.hnmod` packages as Java mod compatibility.

## Current baseline

The Android app currently starts Starling's Rust game. Its launcher already has profiles,
content catalogs and native mod support. The desktop launcher contains reusable Java-side
building blocks:

- `launcher/src/instances.rs`: Java instance metadata and per-instance memory settings.
- `launcher/src/java_launch.rs`: version JSON resolution, classpath and JVM argument building.
- `launcher/src/loaders.rs`: Fabric, Quilt, Forge and NeoForge installation.
- `launcher/src/instances_mrpack.rs` and `launcher/src/modpacks.rs`: Java modpack import and
  profile handling.

Those modules are not currently wired into the Android launch path. The Android C launcher in
`packaging/android/native/java_launcher.c` is used by the preparation flow; its existence alone
does not mean the Android app can launch Minecraft Java as a game.

## Implementation progress on `dev/launcher-foundation`

The Android branch now has the first reusable pieces for Java mode:

- `ha_launcher/java_runtime.rs` reuses Starling's SHA-256-verified OpenJDK 25 download,
  keeps it in app-private storage at `java-runtime/jre25`, validates the JRE files and exposes
  a probe through the APK-bundled `libstarling_java.so` launcher. The Play page has an
  experimental **Install & test Java 25** action; the download and probe run off the UI thread.
- `ha_launcher/java_instances.rs` provides isolated instance manifests and per-instance
  `game/`, `mods/`, `config/`, `saves/`, `resourcepacks/` and `shaderpacks/` folders.
  Immutable `versions/`, `libraries/` and `assets/` are assigned a shared cache so instances
  do not need duplicate copies.
- Android preparation now reuses the same persistent runtime rather than deleting it after
  preparing Starling's own game files.
- The runtime catalog now has pinned Android OpenJDK 8, 17, 21 and 25 archives for
  the available device ABIs. Runtime selection uses Mojang's `javaVersion.majorVersion`
  when available, with a Minecraft-version fallback for older manifests. Java 8 is currently
  **not launched directly**: its legacy `.pack` JARs need an `unpack200` conversion stage that
  is not yet bundled. Releases requiring Java 8 currently select Java 17 as a best-effort
  compatibility runtime; old Forge packs still need dedicated device tests.
- The Android JLI launcher now searches the architecture-specific runtime library folders and
  reads the selected runtime's actual `JAVA_VERSION` from its `release` file rather than
  assuming every runtime is Java 25.

- `ha_launcher/java_modpack.rs` imports Modrinth `.mrpack` files into isolated Java instances.
  It checks the archive paths, duplicate entries, symlinks, download URLs, SHA hashes and size
  limits; copies `overrides/` and `client-overrides/`; skips files marked client-unsupported;
  and leaves server-only overrides out. Mod files are downloaded only after their checksums and
  sizes are present.
- The Play page now exposes **Import Modrinth .mrpack** and uses Android's system document picker.
  Import creates a separate instance and records the selected Fabric/Quilt/Forge/NeoForge version.
  It does **not** install that loader or start the Java game yet.

- The launcher now has a dedicated **Modpacks** navigation page. It searches the public
  Modrinth catalog (popular packs by default, text search when the player types), shows project
  icons, descriptions, download counts, Minecraft versions and loader tags, and starts installation
  from the row's **Install** action. No browser download or manual file picking is required.
- Catalog installation resolves the newest Modrinth project version with a `.mrpack` file,
  verifies the archive against its published checksum, imports its client files and overrides,
  creates a separate Java instance, and saves the Modrinth project id so the catalog remembers it.
  The card shows **Pack files ready** after import. It still does not download the base Minecraft
  client, install the loader, or launch the Java game; those are the next runtime milestones.

- The browser downloader now supports cancellation between read chunks. Cancelling a
  Modrinth artifact download removes its partial `.part` file; a failed pack import removes
  the incomplete Java instance. The tests cover both rollback and traversal rejection.

These changes provide the in-app Modrinth catalog and automatic .mrpack download/import,
alongside the Java runtime and instance-storage foundation. They are not yet a Minecraft Java game
launch. The Java 25 probe and a real catalog installation must be tested on an ARM64 Android device.
The base Minecraft client download, Fabric/Quilt/Forge/NeoForge installation, LWJGL rendering bridge
and Java game process are not yet connected.

The Android rendering/runtime integration research is tracked in [android-java-bridge.md](android-java-bridge.md), including the Amethyst/Pojav bridge findings and the required licensing gate.

The current Rust game already has multiplayer server-list, direct-connect, LAN discovery and
friend-invite screens. See [android-low-end-and-multiplayer.md](android-low-end-and-multiplayer.md)
for the supported server path, protocol boundary and the reversible low-end graphics profile.
This is native Rust-engine multiplayer, not yet Java modpack multiplayer.

## Validation status

The fork's default branch is still `starling`. The Android and CI workflow files in this
development branch include `dev/launcher-foundation`, but the workflow definitions on the
default branch do not. GitHub has therefore not created any push runs for this branch yet.
The base branch has been left untouched; enabling its push filters would require a separate
base-branch change or a pull request. No APK build or Rust test run has been reported as passing.

## Architecture

1. **Shared instance manager.** Each instance owns its game directory, saves, options, mods,
   config and loader profile. Keep downloads and shared libraries in a versioned cache so two
   instances can reuse identical files without duplicating them.
2. **Optional Java runtime.** Download a compatible Android runtime only when Java mode is
   selected. Verify the archive and files, extract into app-private storage, and retain it for
   later launches. Never bundle a large JDK in every APK.
3. **Android launch adapter.** Reuse the desktop version/loader resolution where possible, but
   provide Android-specific JVM arguments, native libraries, input/window integration, graphics
   backend and process lifecycle. A desktop `java_launch` command cannot simply be run unchanged
   on Android.
4. **Loader and pack installer.** Install the Minecraft version first, then the selected loader.
   Import Modrinth `.mrpack` files by resolving dependencies and downloading each file with
   size/hash verification. Keep CurseForge imports separate until their download/API requirements
   are implemented.
5. **Memory-aware operation.** Set a conservative default heap based on Android memory class,
   leave headroom for the OS and graphics driver, and let the player change the limit. Avoid
   unpacking duplicate libraries, keep download/extraction work off the UI thread, and expose
   progress plus clear failure messages.

## Milestones

- [ ] **JVM proof on Android:** launch a small Java test program from the app-private runtime on
  a real ARM64 device; verify stdout, exit status and native library loading.
- [ ] **Vanilla proof:** install one supported Minecraft Java version and launch its title screen
  on Android with touch controls and a working graphics path.
- [ ] **Fabric proof:** install Fabric for that version and load one known, lightweight Java mod.
- [ ] **Forge / NeoForge:** add and test their installer processors and runtime requirements
  separately; do not claim compatibility until tested.
- [ ] **Modrinth packs:** import a small `.mrpack`, resolve dependencies, isolate its mods/configs
  and launch it.
- [ ] **Performance:** measure cold start, RAM, storage and FPS on low-memory and mid-range phones;
  add optional runtime downloads and cache cleanup based on those measurements.

## Compatibility boundary

A Java mod is executable code. Copying a `.jar` into a folder or listing it in the UI does not
make it work. A pack can contain mods requiring different loaders, native libraries, mixins,
graphics hooks or versions. Report unsupported files and loader conflicts before launch instead
of silently skipping them.

The first acceptance target is deliberately small: one vanilla Java version on ARM64, then one
Fabric mod, then a small Modrinth pack. Broad Forge/NeoForge compatibility comes after those
proofs, not before.
