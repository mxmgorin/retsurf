//! Raw-SDL playback device.
//!
//! Runs through `sdl2::sys` because rust-sdl2's safe `AudioDevice` owns an `!Send`
//! `AudioSubsystem`, while both users live on threads other than main. Keeping
//! `SDL_INIT_AUDIO` up for the process is [`crate::media::init`]'s job.
//!
//! Tests get a stand-in with the same contract: a thread that asks the callback for
//! a buffer every buffer's worth of time and discards what it mixes.

use std::ffi::{c_int, c_void};
#[cfg(not(test))]
use std::mem::MaybeUninit;
#[cfg(not(test))]
use std::ptr;

#[cfg(not(test))]
use sdl2::sys;

/// Device buffer in frames, a power of two for SDL: short enough to start snappily,
/// long enough to spare a handheld's audio thread.
pub const BUFFER_FRAMES: u16 = 1024;

/// Everything is mixed to stereo before it reaches a device.
pub const CHANNELS: u8 = 2;

/// The SDL audio-thread callback: fill `stream` (`len` bytes) from `userdata`.
pub type Callback = unsafe extern "C" fn(userdata: *mut c_void, stream: *mut u8, len: c_int);

/// An open SDL playback device, identified by nothing but its id so it stays `Send`.
#[cfg(not(test))]
pub struct Device {
    id: sys::SDL_AudioDeviceID,
}

#[cfg(not(test))]
impl Device {
    /// Opens the default playback device for f32 stereo at `sample_rate`. SDL keeps
    /// `userdata` for the callback, so whatever it points at must outlive the device.
    pub fn open(
        sample_rate: f32,
        callback: Callback,
        userdata: *mut c_void,
    ) -> Result<Self, String> {
        let desired = sys::SDL_AudioSpec {
            freq: sample_rate as c_int,
            format: sys::AUDIO_F32SYS as sys::SDL_AudioFormat,
            channels: CHANNELS,
            silence: 0,
            samples: BUFFER_FRAMES,
            padding: 0,
            size: 0,
            callback: Some(callback),
            userdata,
        };
        let mut obtained = MaybeUninit::uninit();
        // allowed_changes = 0: SDL converts internally, so the callback always gets
        // f32 stereo at `sample_rate` whatever the hardware offers.
        let id =
            unsafe { sys::SDL_OpenAudioDevice(ptr::null(), 0, &desired, obtained.as_mut_ptr(), 0) };
        if id == 0 {
            return Err(sdl2::get_error());
        }
        Ok(Self { id })
    }

    pub fn set_paused(&self, paused: bool) {
        unsafe { sys::SDL_PauseAudioDevice(self.id, c_int::from(paused)) };
    }
}

#[cfg(not(test))]
impl Drop for Device {
    fn drop(&mut self) {
        // Joins SDL's audio thread, so no callback can be in flight afterwards.
        unsafe { sys::SDL_CloseAudioDevice(self.id) };
    }
}

/// The stand-in device: paces the callback in real time, paused and closed like SDL's.
#[cfg(test)]
pub struct Device {
    paused: std::sync::Arc<std::sync::atomic::AtomicBool>,
    quit: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// The callback's userdata, handed to the stand-in's thread. Safety: the caller keeps
/// what it points at alive until the device closed, as with SDL.
#[cfg(test)]
struct Userdata(*mut c_void);

#[cfg(test)]
unsafe impl Send for Userdata {}

#[cfg(test)]
impl Device {
    /// Opens a stand-in device for f32 stereo at `sample_rate`, paused as SDL opens them.
    pub fn open(
        sample_rate: f32,
        callback: Callback,
        userdata: *mut c_void,
    ) -> Result<Self, String> {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::time::Duration;

        let period = Duration::from_secs_f64(f64::from(BUFFER_FRAMES) / f64::from(sample_rate));
        let paused = Arc::new(AtomicBool::new(true));
        let quit = Arc::new(AtomicBool::new(false));
        let userdata = Userdata(userdata);
        let (paused_, quit_) = (paused.clone(), quit.clone());
        let thread = std::thread::Builder::new()
            .name("stand-in-audio".into())
            .spawn(move || {
                let userdata = userdata;
                let mut buffer = vec![0f32; BUFFER_FRAMES as usize * CHANNELS as usize];
                let len = (buffer.len() * size_of::<f32>()) as c_int;
                while !quit_.load(Ordering::SeqCst) {
                    if !paused_.load(Ordering::SeqCst) {
                        unsafe { callback(userdata.0, buffer.as_mut_ptr().cast(), len) };
                    }
                    std::thread::sleep(period);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            paused,
            quit,
            thread: Some(thread),
        })
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused
            .store(paused, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(std::sync::atomic::Ordering::SeqCst)
    }
}

#[cfg(test)]
impl Drop for Device {
    fn drop(&mut self) {
        // Joins the thread, so no callback can be in flight afterwards.
        self.quit.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The callback's `stream` as the f32 slice SDL sized it as. Safety:
/// `stream`/`len` must be an SDL audio callback's arguments for an f32 device.
pub(crate) unsafe fn out_slice<'a>(stream: *mut u8, len: c_int) -> &'a mut [f32] {
    unsafe { std::slice::from_raw_parts_mut(stream as *mut f32, len as usize / size_of::<f32>()) }
}
