//! Platform layer: windows, raw input and the audio device. Knows nothing
//! about the game; exposes plain data through narrow interfaces.

pub mod audio;
pub mod input;

#[cfg(target_os = "linux")]
pub mod audio_pw;
#[cfg(target_os = "linux")]
pub mod evdev;
pub mod window;
