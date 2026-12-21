# Android: low-end performance and multiplayer

This document describes what the current Starling/Rust Android game can do on weaker phones,
and separates that engine from the Java Edition modpack work tracked in
[android-java-mode.md](android-java-mode.md).

## Very weak phones: Potato Mode

The launcher now has a reversible **Potato Mode (Very weak phones)** option under
**Settings → Experimental**. It saves copies of the selected profile's `options.txt`, `horizon-graphics.txt` and
`horizon-touch.json` before changing them. Turning the mode off restores those saved files.
The mode is disabled before switching or deleting the profile that owns the backup.

The profile deliberately reduces work instead of relying on an unverified graphics trick:

- Render distance: 4 chunks; simulation distance: 5 chunks.
- Frame cap: 30 FPS with VSync, to reduce sustained CPU/GPU load and heat.
- Clouds and animated textures off; particles minimal; entity distance and weather radius reduced.
- Smooth lighting, biome blending, mipmaps, shadows, cutout leaves, menu blur, shaders, HDR,
  TAA and FXAA off.
- Horizon's safe Performance preset supplies asynchronous entity/particle culling and the
  block-entity caches; far-detail LOD is disabled and the mobile far-detail path is retained.
- Chunk mesh upload is limited to 1 MiB per frame to avoid large upload bursts; worker count stays
  automatic so the render/server threads retain CPU time.
- Resolution remains at 100%. The existing mobile performance notes record a case where reducing
  resolution to 70% made a low-tier Adreno 619 phone slower, because geometry and frame overhead,
  not just pixel count, were the bottleneck. Do not lower resolution blindly.

These are conservative defaults, not a promise of a fixed FPS on every phone. Heat, RAM, GPU
drivers, world complexity, server load and mod content all affect performance. The profile is a
starting point for testing on the actual target phone; compare the same scene with the same render
distance and record frame time, not only the FPS counter.

The launcher reapplies the selected profile before starting the current Rust game. This profile
does not yet configure the future Java Edition process: Java Minecraft and its modpacks still need
the Android LWJGL/GLFW bridge, Minecraft client installer, loader installer and launch process.

## Multiplayer and servers already present

The current Rust game already contains Minecraft-style multiplayer screens and a network client.
This is not a feature that needs to be invented from scratch.

Open the game's title screen and choose **Play Multiplayer**. It provides:

- A saved server list stored in `servers.dat`, with Add, Edit and Delete.
- A **Direct Connection** form for an address such as `play.example.net:25565`.
- Background server status pings with MOTD, online/max player count, latency, version and favicon.
- Local-network (LAN) world discovery and joining.
- Friend invite codes through the project's optional direct/relay friend connection.
- Disconnect handling and retry/reconnect UI.

The connection path performs the Minecraft handshake, login, compression and encryption, and
uses the authenticated account when a server requests online authentication.

### Version and mod compatibility

The default client protocol is the exact protocol version this Starling build implements. Older
server protocol adapters are experimental and **off by default**; the source explicitly describes
the adapter as incomplete. Do not enable `HORIZON_OLDER_SERVERS=1` as a general compatibility
switch or promise that arbitrary old server versions work.

The current Rust game can join compatible servers for the Rust engine's supported game version.
That does not mean it can execute arbitrary Java client mods. Java servers whose modpacks require
Fabric, Forge or NeoForge client-side Java mods must wait for the Java Edition runtime and loader
launch milestones. Copying a `.jar` or importing an `.mrpack` is not proof that the client can
join that modded server.

## How to verify

1. On the weaker phone, enable Potato Mode in **Settings → Experimental**, restart into Play, and
   test the same area for a few minutes. Watch for sustained heat, memory pressure and frame-time
   spikes as well as average FPS.
2. Turn Potato Mode off and confirm the selected profile's original graphics settings return.
3. From the title screen, open **Play Multiplayer → Direct Connection**, enter a compatible server
   address and join. Alternatively use Add Server to save it for later.
4. Test LAN discovery with both devices on the same local network. Internet servers need a reachable
   public address and a server that speaks the current supported protocol.
5. Treat Java modpack multiplayer as pending until the Java game process and the selected loader
   have been launched and tested on Android.

## Related engineering notes

- [Starling performance measurements and known GPU bottlenecks](starling-performance.md)
- [Android Java Edition and modpack implementation status](android-java-mode.md)
- [Android Java engine bridge research](android-java-bridge.md)
