//! The output of Windows: WASAPI in shared mode, woken by the device each
//! time it wants more.
//!
//! The older wave output (`waveOut*`) is a layer over this one and holds
//! more sound before it is heard. Here the mix is written straight into
//! the device's own buffer of 20 ms, and the thread sleeps in between.
//! The sound goes with the user: when another output is made the default
//! one, or the one in use is taken out, the default one is opened anew.
//!
//! `windows-sys` has the functions and the numbers but not the four COM
//! interfaces: the few methods used are called through their tables here.

use super::{fill, Listening, Mixer, GONE_MS, IDLE_FRAMES, RATE};
use core::ffi::c_void;
use core::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::Media::Audio::{
    eConsole, eRender, MMDeviceEnumerator, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, WAVEFORMATEX, WAVE_FORMAT_PCM,
};
use windows_sys::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED,
};
use windows_sys::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateEventW,
    WaitForSingleObject,
};

/// `IMMDeviceEnumerator`, `IAudioClient` and `IAudioRenderClient`, as
/// `mmdeviceapi.h` and `audioclient.h` name them.
const ENUMERATOR: GUID = GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6);
const CLIENT: GUID = GUID::from_u128(0x1cb9ad4c_dbfa_4c32_b178_c2f568a703b2);
const RENDER: GUID = GUID::from_u128(0xf294acfc_3146_4483_a7bf_addca7c260e2);

/// What the device holds, in units of 100 ns: 20 ms.
const BUFFER_100NS: i64 = 200_000;
/// A device that asks for nothing in this long is looked at again.
const WAIT_MS: u32 = 200;
/// Frames between two looks at which output is the default one: a second.
const LOOK_FRAMES: u32 = RATE;

/// A COM object, released when it goes.
struct Com(*mut c_void);

impl Com {
    /// Method `N` of the object's table.
    ///
    /// # Safety
    /// `F` is the C signature of that method, its first argument the
    /// object.
    unsafe fn method<F: Copy>(&self, n: usize) -> F {
        const { assert!(size_of::<F>() == size_of::<*const c_void>()) };
        // SAFETY: a COM object begins with a pointer to its table, whose
        // entries are functions; that this one is an `F` is the caller's.
        unsafe {
            let table = *self.0.cast::<*const *const c_void>();
            core::mem::transmute_copy::<*const c_void, F>(&*table.add(n))
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        type Release = unsafe extern "system" fn(*mut c_void) -> u32;
        // SAFETY: `IUnknown::Release` is the third of every table, and
        // the object is alive: this is its one release.
        unsafe { self.method::<Release>(2)(self.0) };
    }
}

/// A handle, closed when it goes.
struct Event(HANDLE);

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: the handle is open and closed only here.
        unsafe { CloseHandle(self.0) };
    }
}

/// COM on this thread for as long as this lives.
struct Apartment;

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: ends the `CoInitializeEx` that succeeded in `run`; the
        // objects of this thread are gone by then.
        unsafe { CoUninitialize() };
    }
}

fn ok(what: &str, answer: HRESULT) -> Result<(), String> {
    if answer < 0 {
        return Err(format!("{what} answered {answer:#010x}"));
    }
    Ok(())
}

/// The object a call wrote to `at`.
fn made(what: &str, answer: HRESULT, at: *mut c_void) -> Result<Com, String> {
    ok(what, answer)?;
    if at.is_null() {
        return Err(format!("{what} gave nothing"));
    }
    Ok(Com(at))
}

/// Why a stream ended without the device having failed for good.
enum End {
    /// The client closes, or nothing has played for a while.
    Done,
    /// Another output is the default one now, or this one is gone.
    Moved,
}

/// Feed the default output from the mix until `stop`, until nothing has
/// played for a while (`Ok`), or until there is none (`Err`, with why).
/// `opened` is told each time one is open.
pub fn run(
    mixer: &Mutex<Mixer>,
    stop: &AtomicBool,
    opened: &mut dyn FnMut(),
) -> Result<(), String> {
    // SAFETY: the thread is the output's own and has no COM yet.
    ok("CoInitializeEx", unsafe {
        CoInitializeEx(null(), COINIT_MULTITHREADED as u32)
    })?;
    let _apartment = Apartment;
    let mut at = null_mut();
    // SAFETY: the ids are constants and `at` is written by the call.
    let answer = unsafe {
        CoCreateInstance(
            &MMDeviceEnumerator,
            null_mut(),
            CLSCTX_ALL,
            &ENUMERATOR,
            &mut at,
        )
    };
    let devices = made("MMDeviceEnumerator", answer, at)?;
    let mut silent = 0;
    loop {
        match stream(&devices, mixer, stop, opened, &mut silent)? {
            End::Done => return Ok(()),
            End::Moved => {}
        }
    }
}

/// The default output, and its name.
fn default_output(devices: &Com) -> Result<(Com, Vec<u16>), String> {
    type Default = unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> HRESULT;
    type GetId = unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> HRESULT;
    let mut at = null_mut();
    // SAFETY: `IMMDeviceEnumerator::GetDefaultAudioEndpoint` is the fifth
    // of its table; `at` is written by it.
    let answer = unsafe { devices.method::<Default>(4)(devices.0, eRender, eConsole, &mut at) };
    let device = made("GetDefaultAudioEndpoint", answer, at)?;
    let mut name: *mut u16 = null_mut();
    // SAFETY: `IMMDevice::GetId` is the sixth of its table; it writes a
    // string that ends in 0, which is read to there and given back.
    let id = unsafe {
        ok("GetId", device.method::<GetId>(5)(device.0, &mut name))?;
        let mut id = Vec::new();
        if !name.is_null() {
            while *name.add(id.len()) != 0 {
                id.push(*name.add(id.len()));
            }
            CoTaskMemFree(name.cast());
        }
        id
    };
    Ok((device, id))
}

/// What the system says the output is: worn, or anything else. An output
/// that says nothing is taken for speakers.
fn listening(device: &Com) -> Listening {
    /// `PROPERTYKEY`.
    #[repr(C)]
    struct Key {
        set: GUID,
        id: u32,
    }
    /// `PROPVARIANT`, of which a number is read: its kind, six bytes that
    /// are nothing, and sixteen at the most of value (eight on 32 bits).
    #[repr(C)]
    struct Value {
        kind: u16,
        nothing: [u16; 3],
        value: [u64; 2],
    }
    type Open = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> HRESULT;
    type Get = unsafe extern "system" fn(*mut c_void, *const Key, *mut Value) -> HRESULT;
    /// `PKEY_AudioEndpoint_FormFactor`, a `VT_UI4`.
    const FORM: Key = Key {
        set: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0ffc0ee7f0e),
        id: 0,
    };
    const VT_UI4: u16 = 19;
    /// `Headphones` and `Headset` of `EndpointFormFactor`.
    const WORN: [u32; 2] = [3, 5];
    let mut at = null_mut();
    // SAFETY: `IMMDevice::OpenPropertyStore` is the fifth of its table;
    // 0 is `STGM_READ`, and `at` is written by it.
    let answer = unsafe { device.method::<Open>(4)(device.0, 0, &mut at) };
    let Ok(store) = made("OpenPropertyStore", answer, at) else {
        return Listening::Speakers;
    };
    let mut value = Value {
        kind: 0,
        nothing: [0; 3],
        value: [0; 2],
    };
    // SAFETY: `IPropertyStore::GetValue` is the sixth of its table. The
    // value has room for a whole `PROPVARIANT`; this key's is a number or
    // empty, which own nothing that must be let go.
    let answer = unsafe { store.method::<Get>(5)(store.0, &FORM, &mut value) };
    if answer >= 0 && value.kind == VT_UI4 && WORN.contains(&(value.value[0] as u32)) {
        Listening::Headphones
    } else {
        Listening::Speakers
    }
}

/// One output, for as long as it is the one to play on.
fn stream(
    devices: &Com,
    mixer: &Mutex<Mixer>,
    stop: &AtomicBool,
    opened: &mut dyn FnMut(),
    silent: &mut u32,
) -> Result<End, String> {
    type Activate = unsafe extern "system" fn(
        *mut c_void,
        *const GUID,
        u32,
        *const c_void,
        *mut *mut c_void,
    ) -> HRESULT;
    type Initialize = unsafe extern "system" fn(
        *mut c_void,
        i32,
        u32,
        i64,
        i64,
        *const WAVEFORMATEX,
        *const GUID,
    ) -> HRESULT;
    type Count = unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT;
    type Plain = unsafe extern "system" fn(*mut c_void) -> HRESULT;
    type SetEvent = unsafe extern "system" fn(*mut c_void, HANDLE) -> HRESULT;
    type Service = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
    type GetBuffer = unsafe extern "system" fn(*mut c_void, u32, *mut *mut u8) -> HRESULT;
    type ReleaseBuffer = unsafe extern "system" fn(*mut c_void, u32, u32) -> HRESULT;

    let (device, id) = default_output(devices)?;
    let worn = listening(&device);
    mixer
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .set_device(worn);
    // SAFETY: no name and no security: an event of this process alone.
    let event = Event(unsafe { CreateEventW(null(), 0, 0, null()) });
    if event.0.is_null() {
        return Err("CreateEventW gave nothing".into());
    }
    let mut at = null_mut();
    // SAFETY: `IMMDevice::Activate` is the fourth of its table.
    let answer =
        unsafe { device.method::<Activate>(3)(device.0, &CLIENT, CLSCTX_ALL, null(), &mut at) };
    let client = made("IMMDevice::Activate", answer, at)?;
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 2,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 4,
        nBlockAlign: 4,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    // The system takes the mix to the device's own rate and format.
    let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK
        | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
        | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    let mut size = 0u32;
    let mut at = null_mut();
    // SAFETY: `IAudioClient`'s `Initialize`, `GetBufferSize`,
    // `SetEventHandle` and `GetService` are the 4th, 5th, 14th and 15th of
    // its table; the format and the numbers live across the calls, and
    // the event for as long as the client.
    let render = unsafe {
        ok(
            "IAudioClient::Initialize",
            client.method::<Initialize>(3)(
                client.0,
                AUDCLNT_SHAREMODE_SHARED,
                flags,
                BUFFER_100NS,
                0,
                &format,
                null(),
            ),
        )?;
        ok(
            "GetBufferSize",
            client.method::<Count>(4)(client.0, &mut size),
        )?;
        ok(
            "SetEventHandle",
            client.method::<SetEvent>(13)(client.0, event.0),
        )?;
        let answer = client.method::<Service>(14)(client.0, &RENDER, &mut at);
        made("IAudioClient::GetService", answer, at)?
    };
    let mut task = 0u32;
    let name: Vec<u16> = "Audio\0".encode_utf16().collect();
    // SAFETY: the name ends in 0. A thread the system does not put before
    // others plays all the same.
    let before_others = unsafe { AvSetMmThreadCharacteristicsW(name.as_ptr(), &mut task) };

    let mut started = false;
    let mut since_look = 0;
    // Waits in a row that ended without the device asking for more.
    let mut unasked = 0;
    // Their time, in frames, since the last look: nothing was played in it.
    let mut idle_look = 0;
    let end = loop {
        if stop.load(Ordering::Relaxed) || *silent >= IDLE_FRAMES {
            break End::Done;
        }
        if unasked * WAIT_MS >= GONE_MS {
            return Err("the output asks for nothing more".into());
        }
        let mut held = 0u32;
        // SAFETY: `GetCurrentPadding` is the seventh of the client's
        // table.
        let mut answer = unsafe { client.method::<Count>(6)(client.0, &mut held) };
        let free = size.saturating_sub(held);
        if answer >= 0 && free > 0 {
            let mut to: *mut u8 = null_mut();
            // SAFETY: `GetBuffer` and `ReleaseBuffer` are the 4th and 5th
            // of the render client's table. Between them `to` points at
            // `free` frames of two 16-bit samples, aligned to a frame,
            // that are this thread's to write.
            unsafe {
                answer = render.method::<GetBuffer>(3)(render.0, free, &mut to);
                if answer >= 0 && !to.is_null() {
                    let out = core::slice::from_raw_parts_mut(to.cast::<i16>(), free as usize * 2);
                    // (It is not said what is in it before: written whole.)
                    out.fill(0);
                    *silent = if fill(mixer, out) { 0 } else { *silent + free };
                    answer = render.method::<ReleaseBuffer>(4)(render.0, free, 0);
                }
            }
            since_look += free;
        }
        if answer >= 0 && !started {
            // SAFETY: `Start` is the eleventh of the client's table. The
            // buffer is full by now, so nothing is missed.
            answer = unsafe { client.method::<Plain>(10)(client.0) };
            if answer >= 0 {
                started = true;
                opened();
            }
        }
        if answer < 0 {
            // One that has played and then fails was taken out, or its
            // settings were changed: what is the default one now is asked
            // for at once. One that never played failed.
            if started && since_look > size {
                break End::Moved;
            }
            return Err(format!("the output answered {answer:#010x}"));
        }
        if since_look + idle_look >= LOOK_FRAMES {
            idle_look = 0;
            since_look = size + 1;
            // None at all is found out by the stream itself.
            if default_output(devices).is_ok_and(|(_, now)| now != id) {
                break End::Moved;
            }
        }
        // SAFETY: the event is open.
        if unsafe { WaitForSingleObject(event.0, WAIT_MS) } == WAIT_OBJECT_0 {
            unasked = 0;
        } else {
            unasked += 1;
            // Time goes by for the look above too.
            idle_look += WAIT_MS * RATE / 1000;
        }
    };
    // SAFETY: `Stop` is the twelfth of the client's table; the handle is
    // the one the call above gave, if it gave one.
    unsafe {
        client.method::<Plain>(11)(client.0);
        if !before_others.is_null() {
            AvRevertMmThreadCharacteristics(before_others);
        }
    }
    Ok(end)
}
