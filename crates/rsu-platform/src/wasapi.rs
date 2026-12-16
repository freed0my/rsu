//! Shared-mode Windows playback. COM and all device handles live on one thread.
use super::{CycleTime, OutputOptions};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::Duration,
};
use windows::{
    core::{Interface, Result},
    Win32::{
        Foundation::{CloseHandle, E_FAIL, E_INVALIDARG, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
        Media::Audio::*,
        System::{
            Com::*,
            Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
            Threading::{CreateEventW, WaitForSingleObject},
        },
    },
};

pub struct Output {
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for Output {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            let _ = worker.join();
        }
    }
}
#[cfg(test)]
static INTERRUPT: AtomicBool = AtomicBool::new(false);
#[test]
#[ignore = "requires a Windows playback endpoint"]
fn reopen_after_interruption() {
    let (tx, rx) = mpsc::sync_channel(1);
    let mut sent = false;
    let _output = start(OutputOptions { sample_rate: 48000, channels: 2, quantum: 64 }, move |data, _| {
        data.fill(0.0);
        if !sent {
            sent = true;
            INTERRUPT.store(true, Ordering::Release);
        } else if !INTERRUPT.load(Ordering::Acquire) {
            let _ = tx.try_send(());
        }
    })
    .unwrap();
    rx.recv_timeout(Duration::from_secs(2)).expect("no callback after simulated device loss");
}
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
struct Event(HANDLE);
impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub fn start<F>(opts: OutputOptions, mut fill: F) -> std::result::Result<Output, String>
where
    F: FnMut(&mut [f32], CycleTime) + Send + 'static,
{
    if opts.channels != 2 || opts.sample_rate == 0 || opts.sample_rate > 384000 {
        return Err("WASAPI expects stereo f32 at a valid sample rate".into());
    }
    let low = std::env::var("RSU_WASAPI").as_deref() == Ok("low");
    let stop = Arc::new(AtomicBool::new(false));
    let quit = stop.clone();
    let (tx, rx) = mpsc::sync_channel(1);
    let worker = thread::Builder::new()
        .name("wasapi".into())
        .spawn(move || unsafe {
            if let Err(e) = CoInitializeEx(None, COINIT_MULTITHREADED).ok() {
                let _ = tx.send(Err(e.to_string()));
                return;
            }
            let _com = Apartment;
            let _mmcss = rsu_rt::thread::Mmcss::enter(rsu_rt::thread::Task::Audio);
            let mut ready = Some(tx);
            let mut prefer_low = low;
            while !quit.load(Ordering::Acquire) {
                let result = Stream::open(&opts, prefer_low).or_else(|e| {
                    if !prefer_low {
                        return Err(e);
                    }
                    eprintln!("WASAPI low unavailable: {e}; using shared");
                    prefer_low = false;
                    Stream::open(&opts, false)
                });
                match result {
                    Ok(stream) => {
                        if let Some(tx) = ready.take() {
                            if tx.send(Ok(())).is_err() {
                                return;
                            }
                        }
                        match stream.play(&quit, &mut fill) {
                            Ok(()) => return,
                            Err(e) => {
                                eprintln!("WASAPI interrupted: {e}; reopening shared");
                                prefer_low = false;
                            }
                        }
                    }
                    Err(e) => {
                        if let Some(tx) = ready.take() {
                            let _ = tx.send(Err(e.to_string()));
                            return;
                        }
                    }
                }
                thread::park_timeout(Duration::from_millis(300));
            }
        })
        .map_err(|e| e.to_string())?;
    let output = Output { stop, worker: Some(worker) };
    rx.recv().map_err(|_| "WASAPI worker exited during startup".to_string())??;
    Ok(output)
}

struct DeviceClock {
    clock: IAudioClock,
    frames_per_tick: f64,
    qpc_hz: i64,
    rate: f64,
}
impl DeviceClock {
    unsafe fn new(client: &IAudioClient, rate: u32) -> Option<Self> {
        let clock: IAudioClock = client.GetService().ok()?;
        let hz = clock.GetFrequency().ok()?;
        let mut qpc_hz = 0;
        QueryPerformanceFrequency(&mut qpc_hz).ok()?;
        if hz == 0 || qpc_hz <= 0 {
            return None;
        }
        Some(Self { clock, frames_per_tick: rate as f64 / hz as f64, qpc_hz, rate: rate as f64 })
    }
    unsafe fn delay(&self, submitted: u64, capacity: u32) -> Option<f64> {
        let (mut position, mut stamp, mut now) = (0, 0, 0);
        // The generated Result wrapper also accepts S_FALSE (imprecise reading).
        let status = (self.clock.vtable().GetPosition)(self.clock.as_raw(), &mut position, &mut stamp);
        if status.0 != 0 || position == 0 || stamp == 0 {
            return None;
        }
        QueryPerformanceCounter(&mut now).ok()?;
        let age = now as i128 * 10_000_000 / self.qpc_hz as i128 - stamp as i128;
        let elapsed = age as f64 * self.rate / 10_000_000.;
        if age < 0 || elapsed > capacity as f64 {
            return None;
        }
        let delay = submitted as f64 - position as f64 * self.frames_per_tick - elapsed;
        (0.0..=capacity as f64 * 2.).contains(&delay).then_some(delay)
    }
}
struct Queue {
    capacity: u32,
    period: u32,
    target: u32,
}
impl Queue {
    fn new(capacity: u32, period: u32) -> Self {
        Self { capacity, period, target: if period == 0 { capacity } else { capacity.min(period.saturating_mul(2)) } }
    }
    fn request(&mut self, pending: u32) -> u32 {
        // Only grow within a stream: shrinking mid-play would shift the audible timeline.
        if pending == 0 {
            self.target = self.target.saturating_add(self.period).min(self.capacity);
        }
        self.target.saturating_sub(pending)
    }
}
#[test]
fn queue_grows_after_empty_and_never_exceeds_capacity() {
    let mut q = Queue::new(192, 64);
    assert_eq!(q.request(128), 0);
    assert_eq!(q.request(64), 64);
    assert_eq!(q.request(0), 192);
    assert_eq!(q.request(64), 128);
    assert_eq!(q.request(0), 192);
    assert_eq!(Queue::new(1440, 0).request(480), 960);
}
struct Stream {
    period: u32,
    clock: Option<DeviceClock>,
    render: IAudioRenderClient,
    client: IAudioClient,
    event: Event,
    capacity: u32,
}
impl Drop for Stream {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}
impl Stream {
    unsafe fn open(opts: &OutputOptions, low: bool) -> Result<Self> {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let endpoint = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let event = Event(CreateEventW(None, false, false, None)?);
        let client: IAudioClient = endpoint.Activate(CLSCTX_ALL, None)?;
        let fmt = WAVEFORMATEX {
            wFormatTag: 3,
            nChannels: 2,
            nSamplesPerSec: opts.sample_rate,
            nAvgBytesPerSec: opts.sample_rate * 8,
            nBlockAlign: 8,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK;
        let mut period = 0;
        if low {
            let v3: IAudioClient3 = client.cast()?;
            let (mut default, mut step, mut min, mut max) = (0, 0, 0, 0);
            v3.GetSharedModeEnginePeriod(&fmt, &mut default, &mut step, &mut min, &mut max)?;
            if step == 0 || max < min {
                return Err(E_INVALIDARG.into());
            }
            period = opts.quantum.clamp(min, max).div_ceil(step).min(max / step) * step;
            if period < min || period == 0 {
                return Err(E_INVALIDARG.into());
            }
            v3.InitializeSharedAudioStream(flags, period, &fmt, None)?;
        } else {
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                flags | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                0,
                0,
                &fmt,
                None,
            )?;
        }
        client.SetEventHandle(event.0)?;
        let capacity = client.GetBufferSize()?;
        let render: IAudioRenderClient = client.GetService()?;
        let clock = DeviceClock::new(&client, opts.sample_rate);
        // Prime silently so a failed Start never advances the mixer.
        render.GetBuffer(capacity)?;
        render.ReleaseBuffer(capacity, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)?;
        client.Start()?;
        eprintln!(
            "WASAPI shared: {} Hz, buffer {capacity} frames, period {}",
            opts.sample_rate,
            if low { period.to_string() } else { "default".into() }
        );
        Ok(Self { period, clock, render, client, event, capacity })
    }
    unsafe fn play(&self, quit: &AtomicBool, fill: &mut impl FnMut(&mut [f32], CycleTime)) -> Result<()> {
        let mut queue = Queue::new(self.capacity, self.period);
        let mut misses = 0;
        let mut submitted = self.capacity as u64;
        while !quit.load(Ordering::Acquire) {
            match WaitForSingleObject(self.event.0, 100) {
                WAIT_OBJECT_0 => misses = 0,
                WAIT_TIMEOUT if misses < 9 => {
                    misses += 1;
                    continue;
                }
                _ => return Err(E_FAIL.into()),
            }
            let pending = self.client.GetCurrentPadding()?;

            let frames = queue.request(pending);
            if frames == 0 {
                continue;
            }
            // The negotiated format is interleaved stereo float. Initialize before
            // forming a Rust slice; WASAPI does not promise zeroed storage.
            let delay_frames =
                self.clock.as_ref().and_then(|c| c.delay(submitted, self.capacity)).unwrap_or(pending as f64);
            let now_ns = rsu_rt::clock::now_ns();
            let data = self.render.GetBuffer(frames)?.cast::<f32>();
            let len = frames as usize * 2;
            data.write_bytes(0, len);
            fill(std::slice::from_raw_parts_mut(data, len), CycleTime { now_ns, delay_frames });
            self.render.ReleaseBuffer(frames, 0)?;
            submitted += frames as u64;
            #[cfg(test)]
            if INTERRUPT.swap(false, Ordering::AcqRel) {
                return Err(AUDCLNT_E_DEVICE_INVALIDATED.into());
            }
        }
        Ok(())
    }
}
