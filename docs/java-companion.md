# Minecraft Rust — Java Edition companion

## Why this exists

The current Minecraft Rust APK is the Rust-rewritten Starling/Horizon client. It does not contain a Java game runtime or the Android LWJGL/GLFW graphics bridge required by ordinary Java Edition mods. Its existing `.mrpack` importer can prepare an instance, but that alone cannot execute Fabric, Forge, NeoForge or Quilt code.

This workflow therefore builds a **separate companion APK** from [Hyper Launcher 3](https://github.com/ashmeet-op/Hyper_Launcher_v3), pinned to commit `8992c2f2c1649c0e70ee7d8ee6783d7c09629234`. Hyper Launcher is an Android launcher based on Mojo/Pojav and already contains the Java execution path, Android renderers, instance system and mod-loader installers. Its source also includes a Rust/Horizon mode, although its embedded Rust engine is older than this repository's current Starling branch.

The companion CI job installs the Android 17 preview SDK channel required by the pinned source revision (API 37, minor API level 1).

## How to get the companion APK

1. Open the repository's **Actions** tab.
2. Select **Java Edition companion** and open the latest successful run.
3. Download the artifact named `minecraft-rust-java-companion`.
4. Install the APK on the Android device.
5. In the companion launcher, sign in with a Microsoft account that owns Minecraft: Java Edition, create a Java instance, then import/install a modpack there.
6. In the current Minecraft Rust launcher, open **Modpacks** and tap **Abrir Java** to switch to the companion app.

The companion launcher has its own app storage. A modpack imported into the current Minecraft Rust APK is **not automatically shared** with it; import the pack in the companion launcher as well.

## Low-end phone performance profile

Hyper Launcher already chooses its initial Java memory allocation and render-resolution scale from the device's available memory and capability. Keep those automatic defaults on the first launch; do not move the RAM slider to its maximum, because Android, the launcher and the graphics renderer also need memory.

For older or very low-memory phones:

- Start with a small instance and a light modpack. On a 2 GB phone, treat Minecraft versions through 1.16.5 as the realistic target; modern versions and large packs may not have enough headroom. The launcher listing itself states 2 GB only for versions through 1.16.5 and recommends 4 GB for almost all versions.
- In Minecraft, start at 4 chunks render distance and 4 simulation distance, Fast graphics, Minimal particles, clouds off, no shaders and no high-resolution resource packs. Raise one setting at a time only if frame pacing stays stable.
- Reduce the launcher's render-resolution scale before increasing RAM. If a renderer is unstable, change renderer for that instance rather than changing every pack.
- Prefer lightweight performance mods that match the exact Minecraft version and loader. For Fabric, commonly used choices include Sodium, Lithium, FerriteCore, ModernFix, ImmediatelyFast and Entity Culling. For Forge/NeoForge, check the pack's compatibility first and consider Embeddium, FerriteCore, ModernFix and Entity Culling.
- Do not inject performance mods automatically into every imported pack. Modpacks pin exact versions and dependencies; mixing optimization mods can cause crashes or broken rendering.

No launcher can make a large modern modpack run smoothly on hardware that lacks the required RAM, CPU or GPU. The companion's automatic device tuning and these conservative settings reduce avoidable overhead, but the final result depends on the phone and the specific pack.

## What this does not claim

- It does not turn the Rust game engine into a JVM.
- It does not yet embed Java execution inside the existing Minecraft Rust APK or reuse its launcher UI.
- It is a real Java-capable Android launcher build, not proof that every modpack runs on every phone. Native mods, shaders and large packs still depend on Android ABI, renderer, Minecraft version and device memory.
- The Java companion retains its upstream Hyper Launcher identity and third-party notices. Its source is LGPL-3.0; see the upstream repository for its license and attribution.

The long-term single-APK integration requires merging the Java engine's Android activities, JVM launcher, GLFW/LWJGL bridge, renderer libraries and loader installers into the current NativeActivity packaging, then connecting the existing Java instance store to that engine. This companion is the first executable route to test real Java packs while that integration is done.
