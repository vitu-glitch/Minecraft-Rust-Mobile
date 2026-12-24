# Bedrock-style Android UI

## Source and licensing

The visual references come from Mojang's public
[Bedrock Samples repository](https://github.com/Mojang/bedrock-samples), pinned in
`packaging/android/bedrock-ui.json` to commit
`8f675ac1018d3c170a8cc1027421275c7867ad2b`.

The Android game does not bundle Mojang's PNG files in this source repository or APK.
It downloads the selected small asset set from that exact revision at runtime, checks each
Git blob SHA-1 and file size, writes assets atomically into the app-private resource directory,
and retains Mojang's license file beside the downloaded textures. The manifest now names 263 PNG/nine-slice assets, including the main-menu logo, Realms button
states, notification bell and Marketplace artwork. When a new Bedrock sample revision is chosen,
update the pinned revision and all SHA-1/size records together.

Official UI definitions such as `resource_pack/ui/start_screen.json` and
`resource_pack/ui/hud_screen.json` are reference material, not executable Rust UI code.
The implementation recreates the useful layout in Starling's existing screen/input system and
uses Mojang's images; it does not execute Bedrock's JSON UI runtime. The in-game touch HUD and
common menu buttons now prefer the downloaded Bedrock images; world rendering, panorama, and
Marketplace services remain Starling's own.

## Main menu

On Android, the main title screen follows Bedrock Pocket's main composition in Starling's
native screen and input system:

- The official Minecraft wordmark sits above the centered Play / Settings / Realms stack.
- A Realms button uses Mojang's purple nine-sliced states.
- The Marketplace card uses Mojang's sample-store artwork and wordmark; selecting it opens the
  Starling Modpacks catalog so that the project's existing Java modpack feature remains reachable.
- Sign In is anchored on the left; the notification bell and Profile share the lower-left row.
- Dressing Room is anchored at the lower-right, with the player's real skin and name rendered
  as a paper doll on the right side.
- Play opens world selection, Settings opens game settings, Realms opens the existing Realms
  screen, and Sign In/Profile open the existing account screen.

The main wordmark now uses Mojang's official Bedrock `textures/ui/title.png` asset from the
pinned sample revision, with the Java logo retained only as an offline fallback. Android also
downloads the six original Minecraft 1.20.1 Cherry Grove panorama faces from Mojang's official
version/asset index and CDN. Each face is SHA-1 and size checked, cached in the app's prepared
resource directory, and not bundled in the APK or source repository. A custom resource pack
still overrides the base panorama; offline or failed downloads keep the installed panorama. Primary controls
use Mojang's light button states, and the purple Realms control uses Mojang's three original
states with nine-slice metadata. The Marketplace card is an interactive composition built from
Mojang's PlaceholderStore and Marketplace title textures, with the official `saleribbon.png`
art and Bedrock title-label color; it does not claim to provide Mojang's live Marketplace or
subscription service.

The same skin applies to wide title and common GUI buttons on server lists, world selection,
settings, dialogs and confirmations. Small icon buttons keep their compact shape. It is enabled
only when the verified textures are available; an offline first launch falls back to Starling's
existing widgets rather than showing blank buttons. Inventory/container panel layouts and their
slot geometry still use Starling's existing screens, so the whole inventory has not yet been
redesigned to match Bedrock pixel-for-pixel.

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
- pause, settings and inventory icons, plus controller/gamepad glyphs

This keeps the existing multitouch, hold/toggle and movement logic intact. The visual editor and
its saved control presets remain available; this pass changes the source textures, not the
player's customized positions.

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

Before the first Android GUI atlas is built, the game now verifies and downloads the first-frame
Bedrock UI set: the title logo, light/pressed/disabled button states, focus border, purple Realms
states, Marketplace art, bell/profile icons, and the heart, armor, hunger, air, experience and
hotbar textures. The set is about 0.57 MB across the pinned Mojang files, so the initial atlas
does not silently use Starling's old fallback button or HUD textures. Remaining controller and
other Bedrock UI assets are downloaded in the background. Assets that arrive after the current
atlas was built become visible after a resource reload or the next game launch. The downloader checks hashes and skips already-valid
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
