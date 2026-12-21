# Android Java Edition bridge: Amethyst / Pojav research

Research date: 2026-12-21. Target branch: `dev/launcher-foundation`.

## Decision

Keep the Rust launcher and Starling's native Rust game. Add Java Edition as a separate, optional game engine behind a clear Android boundary. Do not try to make Starling's Rust game load arbitrary Java `.jar` files: that is a different runtime and rendering stack.

The best upstream reference found so far is [AngelAuraMC/Amethyst-Android](https://github.com/AngelAuraMC/Amethyst-Android), the active successor named by the archived [PojavLauncher repository](https://github.com/PojavLauncherTeam/PojavLauncher). Amethyst's `v3_openjdk` branch documents support for Java Edition through 26.3 snapshots and Fabric/Forge, and is licensed LGPL-3.0. Its source has dedicated Android LWJGL/GLFW and native rendering/input bridges, plus Fabric, Forge, NeoForge and Modrinth modpack installer code.

## What must be reused or reimplemented

Amethyst is more than a Java command line:

- `jre_lwjgl3glfw/` contains the Android GLFW implementation for LWJGL 3.3.3 and 3.4.1. Minecraft's Java client uses LWJGL for windowing, graphics, input and audio.
- `app_pojavlauncher/src/main/jni/Android.mk` builds `pojavexec` (EGL/context bridges, JVM and input bridges), `exithook`, `linkerhook`, `glxshim` and AWT support.
- `egl_bridge.c` connects the Java game's GLFW calls to Android's native window and graphics context. The code includes OpenGL ES/GL4ES and Vulkan/Zink paths.
- `modloaders/` and `modpacks/` contain real Fabric, Forge, NeoForge and Modrinth pack installation workflows.

Starling already has an Android Java launcher executable and a verified Java 25 runtime download for its preparation step. That proves only that a JVM can be started; it does not provide the LWJGL/GLFW window, graphics surface, input, audio or game's launch metadata.

## Why Amethyst cannot simply be dropped into this APK

Amethyst's `app_pojavlauncher` is a complete Android application, not a small library. It has its own application id, `PojavApplication`, activities, services, document provider, resources, Java dependencies and native build. Starling's APK is assembled by `packaging/android/build_apk.py` from a custom manifest, a single NativeActivity app, compiled Java classes and Rust/C libraries; it does not use Amethyst's Gradle application build.

Copying only `egl_bridge.c` or only the GLFW jar would leave missing JNI entry points, native libraries, Java classes, resources or activity lifecycle pieces. Copying the entire Amethyst app would introduce a second launcher/application shell and would not create the single integrated launcher we want.

## Proposed integration boundary

1. Keep the existing Rust launcher as the home screen, account/profile manager and installer UI.
2. Add a dedicated Java game activity/process to the Starling APK. Keep the existing Starling NativeActivity and its Rust renderer unchanged.
3. Build a separately named Android Java-engine bundle from the required Amethyst/LWJGL bridge sources and native libraries. Its JNI calls and surface lifecycle stay inside the Java-engine process.
4. Use a small launch contract between Rust and Java: instance id, Minecraft version, Java runtime path, classpath/version metadata, loader profile, memory limit, selected account and game directory. Do not pass secrets through logs or command-line diagnostics.
5. Reuse the instance storage layer for per-instance saves, mods, configs and resource packs. Keep immutable Minecraft libraries/assets in a shared cache and use atomic downloads with official hashes.
6. Select Java runtimes by Minecraft version and loader requirements. The current Java 25 runtime is a useful first probe and is used by Starling's preparation, but it must not be treated as the only runtime for every older modded version. Validate a runtime matrix against Mojang version metadata and the target loaders before selecting it automatically.
   The runtime catalog now pins Java 8, 17, 21 and 25 archives. Mojang's
   `javaVersion.majorVersion` wins when present. Java 8 is not launched directly yet:
   Amethyst runs an `unpack200` conversion over the legacy `.pack` JARs after extraction.
   Until Starling bundles a compatible, license-audited unpacker, older Java 8-required releases
   use Java 17 as a best-effort fallback, not a certified Forge compatibility claim.

## First proof sequence

- [x] Cache the existing, checksum-verified Java 25 runtime in app-private storage.
- [x] Add an Android Java 25 install/version-probe action to the Rust launcher (not yet run on a physical device).
- [ ] Build the Amethyst/LWJGL bridge in the existing APK pipeline for ARM64.
- [ ] Open an Android surface from the Java-engine activity and create/swap a GLFW context.
- [ ] Run a minimal Java program that loads the same LWJGL native libraries.
- [ ] Launch one vanilla Java Edition version on Android.
- [ ] Install Fabric and load one lightweight, known `.jar` mod.
- [ ] Import and launch a small Modrinth `.mrpack`.
- [ ] Add Forge and NeoForge after separate smoke tests.
- [ ] Benchmark cold start, memory, FPS, battery and storage on a lower-memory phone.

A button that copies a mod jar into `mods/` is not proof of mod support. The mod must actually load in the Java game and its test must be repeatable.

## Licensing and redistribution gate

Amethyst's repository is LGPL-3.0, but its README also lists components with separate licences (including GPL-licensed OpenJDK/OpenAL components and an ANGLE asset marked All Rights Reserved). Before vendoring or shipping any upstream binary/assets, inventory each component, preserve its notices and source obligations, and confirm the exact redistribution terms. Do not copy the whole APK or its assets blindly. This section is an engineering checklist, not legal advice.

## References

- [Amethyst-Android source and build instructions](https://github.com/AngelAuraMC/Amethyst-Android/tree/v3_openjdk)
- [Amethyst native Android build](https://github.com/AngelAuraMC/Amethyst-Android/blob/v3_openjdk/app_pojavlauncher/src/main/jni/Android.mk)
- [Amethyst EGL / GLFW bridge](https://github.com/AngelAuraMC/Amethyst-Android/blob/v3_openjdk/app_pojavlauncher/src/main/jni/egl_bridge.c)
- [Amethyst Android GLFW sources](https://github.com/AngelAuraMC/Amethyst-Android/tree/v3_openjdk/jre_lwjgl3glfw)
- [Amethyst licence](https://github.com/AngelAuraMC/Amethyst-Android/blob/v3_openjdk/LICENSE)
- [Archived PojavLauncher and successor notice](https://github.com/PojavLauncherTeam/PojavLauncher)
