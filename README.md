# rsu!

rsu! is a custom osu!standard client written in Rust.
It uses a custom Vulkan renderer and focuses on low input and audio latency: direct evdev input and PipeWire audio clock on Linux, Win32/WASAPI on Windows, and late cursor updates before each frame is presented.

It's still early in development. Expect bugs, missing features, and things that don't quite work as they should.

## Highlights

- Linux (Wayland/X11, PipeWire, evdev) and experimental Windows x64 (Win32, WASAPI, Vulkan) support
- osu!stable beatmap, score, and `.osr` replay import with smooth cursor interpolation
- Native `.tkr` replay format and deterministic simulation core
- Mods (HR, EZ, HD, DT/NC/HT/Daycore, NF, RX, Auto, etc.), pitch-preserving speed change (WSOLA), and custom HUD/options
- Isolated Safe Mode, local crash reports, and guarded settings backups

## Build and run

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
