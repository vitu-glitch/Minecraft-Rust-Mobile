# Bedrock-style Android UI

## Source and licensing

The visual references come from Mojang's public
[Bedrock Samples repository](https://github.com/Mojang/bedrock-samples), pinned in
`packaging/android/bedrock-ui.json` to commit
`8f675ac1018d3c170a8cc1027421275c7867ad2b`.

The Android game does not bundle Mojang's PNG files in this source repository or APK.
It downloads the selected small asset set from that exact revision at runtime, checks each
Git blob SHA-1 and file size, writes assets atomically into the app-private resource directory,
and retains Mojang's license file beside the downloaded textures. The manifest currently names
181 PNG/nine-slice assets. When a new Bedrock sample revision is chosen, update the pinned
revision and all SHA-1/size records together.

Official UI definitions such as `resource_pack/ui/start_screen.json` and
`resource_pack/ui/hud_screen.json` are reference material, not executable Rust UI code.
The implementation recreates the useful layout in Starling's existing screen/input system and
uses Mojang's images; it does not execute Bedrock's JSON UI runtime. The in-game touch HUD and
common menu buttons now prefer the downloaded Bedrock images; world rendering, panorama, and
Marketplace services remain Starling's own.

## Main menu

On Android, the main title screen now uses a centered Bedrock-inspired stack:

- Play opens the existing world-selection screen.
- Servers opens the existing multiplayer server screen (including its first-use online-play
  warning where applicable).
- Modpacks opens the Starling launcher, whose Modpacks tab is the Modrinth catalog.
- Settings opens the existing game settings.
- Profile/account and Dressing Room/appearance shortcuts sit along the lower edge.

The main buttons use Mojang's light/classic button sprites and converted nine-slice metadata,
so the borders keep their proportions as the button width changes. The same Android skin is also
applied to shared widget buttons in settings and dialogs once all three button states are present.
Profile uses the original Bedrock Steve icon; Dressing Room opens the existing Skins wardrobe.

On Android, the same Bedrock button skin is also used by wide common GUI buttons and title-screen
buttons on server lists, world selection, dialogs, settings and confirmations. Small icon buttons
keep their compact shape. The change is gated on the downloaded Bedrock texture being present, so
an offline first launch falls back to Starling's existing widgets rather than rendering blank
buttons.

The game keeps its existing title-screen panorama behind these controls. The sample repository's
`start_screen.json` describes Bedrock's actual screen layout and bindings, but it does not supply
a standalone desert panorama or the Marketplace's live sale artwork. Those data-driven services
and animations are not reproduced by this UI pass.

## Touch controls

The existing MCPE touch-control system already routes real input actions for attack/use, jump,
sneak, sprint and movement. The verified Mojang textures are installed under the original
`textures/ui` names the renderer expects:

- attack and use (including pressed states)
- jump, sneak and sprint (including pressed states)
- joystick frame and knob
- pause, settings and inventory icons, plus generic/Xbox/Nintendo/PlayStation controller glyphs
- pause, settings and inventory icons, plus controller/gamepad glyphs

This keeps the existing multitouch, hold/toggle and movement logic intact. The visual editor and
its saved control presets remain available; this pass changes the source textures, not the
player's customized positions.

## Gamepad glyphs

The Bedrock asset set also includes generic face-button and D-pad glyphs, controller/bumper/
trigger/thumbstick icons, plus separate PS4 and PS5 face-button/D-pad artwork. The controller
hint renderer now prefers these textures: generic glyphs for Xbox and Nintendo layouts, and PS5
glyphs with PS4 fallback for PlayStation. Nintendo's configured A/B letter mapping is applied
before choosing the glyph. If the Bedrock set has not been downloaded yet, the existing
controller-family artwork and text fallback remain available.

## Gamepad glyphs

The Bedrock asset set also includes generic face-button and D-pad glyphs, controller/bumper/
trigger/thumbstick icons, and separate PS4 and PS5 face-button/D-pad artwork. The controller
hint renderer now prefers these Bedrock textures: generic glyphs for Xbox and Nintendo layouts,
and PS5 glyphs with PS4 fallback for PlayStation. Nintendo's configured A/B letter mapping is
applied before choosing its glyph. If those textures are not yet installed, the existing
controller-family art and text fallback remain available.

## HUD

The HUD layout already calculates the game's actual health, absorption, armor, hunger, air,
experience, horse health and nine hotbar slots. Its draw pass now prefers matching Bedrock assets
when they exist, while keeping the existing vanilla sprite as a fallback for states or assets not
present in the downloaded set.

The downloaded set includes the nine Bedrock hotbar tiles and selected slot, armor icons,
normal/poison/wither/freeze/absorption hearts (including hardcore variants), food icons, bubbles
and experience bar textures. Item stacks, selection state, damage blinking and heart calculations
still come from the game's current HUD logic.

## Loading and verification

The first Android start downloads the small pinned asset set in the background after prepared
Minecraft resources are available. The HUD atlas and nine-slice metadata are loaded from the
resource directory; assets that arrive after the current atlas was built become visible after a
resource reload or the next game launch. The downloader checks hashes and skips already-valid
image files, and caches the source hash for converted nine-slice metadata.

Tests cover Git blob hashing, safe asset paths, nine-slice conversion, the touch texture aliases,
Bedrock HUD sprite mappings and the hotbar draw layout. They have been added but are not yet
verified by an Android build or a physical-device run.

## Multiplayer boundary

The native Rust game already has saved servers, Direct Connection, LAN discovery and friend
invites for its supported protocol. The Modrinth catalog currently imports Java `.mrpack` files
into separate Java instances, but those files are not yet playable Java clients.

Joining Java servers that require Fabric/Forge/NeoForge client mods still requires the Java game
client, the Android LWJGL/GLFW/EGL bridge, loader installation and the Java launch path. This UI
work does not claim that Java modpack multiplayer is working. See
[android-java-mode.md](android-java-mode.md) and
[android-java-bridge.md](android-java-bridge.md) for the remaining runtime work.
