# rsu!

[![Releases](https://img.shields.io/github/v/release/freed0my/rsu?include_prereleases&label=Download&color=blue)](https://github.com/freed0my/rsu/releases)

rsu! is a custom osu!standard client for Linux, written in Rust.
It uses a custom Vulkan renderer and focuses on low input and audio latency: direct evdev input, a PipeWire-based audio clock, and late cursor updates before each frame is presented.

It's still early in development. Expect bugs, missing features, and things that don't quite work as they should.

## Download

Grab the latest pre-built binaries from the **[Releases page](https://github.com/freed0my/rsu/releases)**:

- **Linux x64**: [Download `v0.1.0-pre.1`](https://github.com/freed0my/rsu/releases/download/v0.1.0-pre.1/rsu-v0.1.0-pre.1-linux-x64.zip) (requires a Vulkan 1.3 driver and PipeWire)
- **Windows x64** *(experimental)*: [Download `v0.1.0-pre.1`](https://github.com/freed0my/rsu/releases/download/v0.1.0-pre.1/rsu-v0.1.0-pre.1-windows-x64.zip) — **warning: may not work properly, the author uses Linux**

## Highlights

- Native Linux support (Wayland/X11, PipeWire, evdev, Vulkan)
- osu!stable beatmap, score, and `.osr` replay import with smooth cursor interpolation
- Native `.tkr` replay format and deterministic simulation core
- Mods (HR, EZ, HD, DT/NC/HT/Daycore, NF, RX, Auto, etc.), pitch-preserving speed change (WSOLA), and custom HUD/options
- Isolated Safe Mode, local crash reports, and guarded settings backups

## Build from source

On Arch Linux:

    sudo pacman -S --needed rust clang pkgconf pipewire wayland libxcb vulkan-icd-loader
    cargo build --release
    target/release/rsu

You'll also need a Vulkan 1.3 compatible GPU driver. Run `target/release/rsu --help` for more options.

## Credits

- McOsu — inspiration for the UI/UX and some mods features
- Rewind — inspiration for the replay parser implementation.

## License

GPL-3.0-only. See [LICENSE](LICENSE).
