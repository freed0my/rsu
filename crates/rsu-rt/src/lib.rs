//! Lock-free primitives and real-time helpers shared by every layer.
//! Nothing here allocates after construction.

pub mod alloc_guard;
#[cfg_attr(not(target_os = "linux"), path = "portable_clock.rs")]
pub mod clock;
pub mod seqlock;
pub mod spsc;
#[cfg_attr(not(target_os = "linux"), path = "portable_thread.rs")]
pub mod thread;
