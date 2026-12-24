//! The output of macOS: an audio queue of AudioToolbox, which the system
//! has. It goes with the default output by itself, and takes the mix to
//! the device's own rate.

use super::{fill, Mixer, BLOCK, GONE_MS, IDLE_FRAMES, RATE};
use core::ffi::c_void;
use core::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::Duration;

/// Blocks of 10 ms on their way to the device.
const BUFFERS: usize = 3;

/// `AudioStreamBasicDescription` of `CoreAudioBaseTypes.h`.
#[repr(C)]
struct Format {
    rate: f64,
    id: u32,
    flags: u32,
    bytes_per_packet: u32,
    frames_per_packet: u32,
    bytes_per_frame: u32,
    channels: u32,
    bits: u32,
    reserved: u32,
}

/// The first of `AudioQueueBuffer` of `AudioQueue.h`: what is read and
/// written of it.
#[repr(C)]
struct Buffer {
    capacity: u32,
    data: *mut c_void,
    size: u32,
}

type Callback = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut Buffer);

#[link(name = "AudioToolbox", kind = "framework")]
extern "C" {
    fn AudioQueueNewOutput(
        format: *const Format,
        callback: Callback,
        user: *mut c_void,
        run_loop: *const c_void,
        mode: *const c_void,
        flags: u32,
        queue: *mut *mut c_void,
    ) -> i32;
    fn AudioQueueAllocateBuffer(queue: *mut c_void, size: u32, buffer: *mut *mut Buffer) -> i32;
    fn AudioQueueEnqueueBuffer(
        queue: *mut c_void,
        buffer: *mut Buffer,
        packets: u32,
        described: *const c_void,
    ) -> i32;
    fn AudioQueueStart(queue: *mut c_void, at: *const c_void) -> i32;
    fn AudioQueueStop(queue: *mut c_void, now: u8) -> i32;
    fn AudioQueueDispose(queue: *mut c_void, now: u8) -> i32;
}

/// `'lpcm'`, and signed, packed samples in the machine's own order.
const PCM: u32 = u32::from_be_bytes(*b"lpcm");
const SIGNED_PACKED: u32 = 4 | 8;

/// What the queue's own thread needs.
struct Feed<'a> {
    mixer: &'a Mutex<Mixer>,
    /// Blocks the queue has been given.
    given: AtomicU32,
    /// Frames since anything played.
    silent: AtomicU32,
    /// What the queue answered when it did not take a block.
    failed: AtomicI32,
    /// The queue is being taken down: nothing more is given to it.
    over: AtomicBool,
}

/// The queue is done with `buffer`: it gets the next block.
///
/// # Safety
/// `user` is the [`Feed`] the queue was made with, alive until the queue
/// is disposed of, and `buffer` one of the queue's of `BLOCK` frames.
unsafe extern "C" fn next(user: *mut c_void, queue: *mut c_void, buffer: *mut Buffer) {
    // SAFETY: as said above; the buffer is this call's until it is given
    // back, and its memory is aligned for any sample.
    unsafe {
        let feed = &*user.cast::<Feed>();
        if feed.over.load(Ordering::Relaxed) {
            return;
        }
        let data = (*buffer).data.cast::<i16>();
        data.write_bytes(0, BLOCK * 2);
        if fill(feed.mixer, core::slice::from_raw_parts_mut(data, BLOCK * 2)) {
            feed.silent.store(0, Ordering::Relaxed);
        } else {
            feed.silent.fetch_add(BLOCK as u32, Ordering::Relaxed);
        }
        feed.given.fetch_add(1, Ordering::Relaxed);
        (*buffer).size = (BLOCK * 4) as u32;
        let answer = AudioQueueEnqueueBuffer(queue, buffer, 0, null());
        if answer != 0 {
            feed.failed.store(answer, Ordering::Relaxed);
        }
    }
}

/// The queue, taken down when it goes, its thread with it.
struct Queue<'a>(*mut c_void, &'a Feed<'a>);

impl Drop for Queue<'_> {
    fn drop(&mut self) {
        self.1.over.store(true, Ordering::Relaxed);
        // SAFETY: the queue is alive and not used after this. With `now`
        // set both return when its thread has let go of the feed.
        unsafe {
            AudioQueueStop(self.0, 1);
            AudioQueueDispose(self.0, 1);
        }
    }
}

fn ok(what: &str, answer: i32) -> Result<(), String> {
    if answer != 0 {
        return Err(format!("{what} answered {answer}"));
    }
    Ok(())
}

/// Feed the default output from the mix until `stop`, until nothing has
/// played for a while (`Ok`), or until it fails (`Err`, with why).
/// `opened` is told once it is open.
pub fn run(
    mixer: &Mutex<Mixer>,
    stop: &AtomicBool,
    opened: &mut dyn FnMut(),
) -> Result<(), String> {
    let format = Format {
        rate: f64::from(RATE),
        id: PCM,
        flags: SIGNED_PACKED,
        bytes_per_packet: 4,
        frames_per_packet: 1,
        bytes_per_frame: 4,
        channels: 2,
        bits: 16,
        reserved: 0,
    };
    let feed = Feed {
        mixer,
        given: AtomicU32::new(0),
        silent: AtomicU32::new(0),
        failed: AtomicI32::new(0),
        over: AtomicBool::new(false),
    };
    let user = (&raw const feed).cast_mut().cast::<c_void>();
    let mut at = null_mut();
    // SAFETY: the format lives across the call and `feed` until after the
    // queue, which is declared after it, is gone. Without a run loop the
    // queue calls `next` on a thread of its own.
    ok("AudioQueueNewOutput", unsafe {
        AudioQueueNewOutput(&format, next, user, null(), null(), 0, &mut at)
    })?;
    let queue = Queue(at, &feed);
    for _ in 0..BUFFERS {
        let mut buffer = null_mut();
        // SAFETY: the queue is alive and not started; the buffer it gives
        // is of the size `next` writes.
        unsafe {
            ok(
                "AudioQueueAllocateBuffer",
                AudioQueueAllocateBuffer(queue.0, (BLOCK * 4) as u32, &mut buffer),
            )?;
            next(user, queue.0, buffer);
        }
    }
    // SAFETY: as above; no time given: now.
    ok("AudioQueueStart", unsafe {
        AudioQueueStart(queue.0, null())
    })?;
    opened();
    let (mut given, mut still) = (0, 0);
    while !stop.load(Ordering::Relaxed) && feed.silent.load(Ordering::Relaxed) < IDLE_FRAMES {
        ok(
            "AudioQueueEnqueueBuffer",
            feed.failed.load(Ordering::Relaxed),
        )?;
        let now = feed.given.load(Ordering::Relaxed);
        still = if now == given { still + 10 } else { 0 };
        given = now;
        if still >= GONE_MS {
            return Err("the output asks for nothing more".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}
