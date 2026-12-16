# rsu!

[![Releases](https://img.shields.io/github/v/release/freed0my/rsu?include_prereleases&label=Download&color=blue)](https://github.com/freed0my/rsu/releases)

rsu! is a custom osu!standard client written in Rust.
It uses a custom Vulkan renderer and focuses on low input and audio latency: direct evdev input and PipeWire audio clock on Linux, Win32/WASAPI on Windows, and late cursor updates before each frame is presented.

It's still early in development. Expect bugs, missing features, and things that don't quite work as they should.

## Download

Grab the latest pre-built binaries from the **[Releases page](https://github.com/freed0my/rsu/releases)**:

- **Linux x64**: `rsu-<version>-linux-x64.zip` (requires Vulkan 1.3 driver and PipeWire)
- **Windows x64** *(experimental)*: `rsu-<version>-windows-x64.zip` (requires Vulkan 1.3 driver)

Direct links for `v0.1.0-pre.1`:
- [Download for Linux x64](https://github.com/freed0my/rsu/releases/download/v0.1.0-pre.1/rsu-v0.1.0-pre.1-linux-x64.zip)
- [Download for Windows x64](https://github.com/freed0my/rsu/releases/download/v0.1.0-pre.1/rsu-v0.1.0-pre.1-windows-x64.zip)

## Highlights

- Linux (Wayland/X11, PipeWire, evdev) and experimental Windows x64 (Win32, WASAPI, Vulkan) support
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
