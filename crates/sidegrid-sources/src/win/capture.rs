//! Windows' meters and loopback, with a safe face. They are made and used on the thread that owns Core Audio.

use std::ffi::c_void;

/// The format tag of a format with more than the basics, which then says what it holds in `SubFormat`.
const EXTENSIBLE: u16 = 0xFFFE;
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
    IAudioCaptureClient, IAudioClient, IMMDevice, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoTaskMemFree};

/// The peak meter of one endpoint.
pub struct Meter(IAudioMeterInformation);

impl Meter {
    pub fn open(device: &IMMDevice) -> Option<Self> {
        // SAFETY: a plain COM call on this thread's interface.
        unsafe { device.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None) }
            .ok()
            .map(Self)
    }

    /// The left and right peak since the last look, each 0 to 1 as an amplitude. None when the meter is dead.
    pub fn peaks(&self) -> Option<(f64, f64)> {
        // SAFETY: COM calls on this thread's interface; the slice is as long as the count that was asked for.
        unsafe {
            let count = self.0.GetMeteringChannelCount().ok()? as usize;
            let mut peaks = vec![0.0f32; count];
            if count == 0 || self.0.GetChannelsPeakValues(&mut peaks).is_err() {
                return None;
            }
            Some((f64::from(peaks[0]), f64::from(peaks[count.min(2) - 1])))
        }
    }
}

/// Why a device can't be heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deaf {
    /// Windows' privacy settings forbid it.
    Refused,
    Other,
}

/// What an output plays, heard again as samples, or what a microphone hears.
pub struct Loopback {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    channels: usize,
    bits: u16,
    pub rate: f32,
}

impl Loopback {
    /// `is_input`: it is a microphone, which is open from here until this is dropped.
    pub fn open(device: &IMMDevice, is_input: bool) -> Result<Self, Deaf> {
        let deaf = |error: windows::core::Error| match error.code() {
            E_ACCESSDENIED => Deaf::Refused,
            _ => Deaf::Other,
        };
        let how = if is_input {
            0
        } else {
            AUDCLNT_STREAMFLAGS_LOOPBACK
        };
        // SAFETY: COM calls on this thread's interfaces; the format Windows gives is read before it is freed, and the stream
        // is started only once it is set up.
        unsafe {
            let client = device
                .Activate::<IAudioClient>(CLSCTX_ALL, None)
                .map_err(deaf)?;
            let format: *mut WAVEFORMATEX = client.GetMixFormat().map_err(deaf)?;
            let (channels, bits, rate) = (
                usize::from((*format).nChannels),
                (*format).wBitsPerSample,
                (*format).nSamplesPerSec as f32,
            );
            // Only 32-bit float and 16-bit whole numbers are read, by what the format says and not by its size.
            let tag = (*format).wFormatTag;
            let sub = if tag == EXTENSIBLE {
                std::ptr::addr_of!((*format.cast::<WAVEFORMATEXTENSIBLE>()).SubFormat)
                    .read_unaligned()
                    .data1
            } else {
                u32::from(tag)
            };
            let readable = matches!((sub, bits), (3, 32) | (1, 16));
            let ready =
                client.Initialize(AUDCLNT_SHAREMODE_SHARED, how, 2_000_000, 0, format, None);
            CoTaskMemFree(Some(format.cast::<c_void>()));
            ready.map_err(deaf)?;
            if channels == 0 || !readable {
                return Err(Deaf::Other);
            }
            let capture = client.GetService::<IAudioCaptureClient>().map_err(deaf)?;
            client.Start().map_err(deaf)?;
            Ok(Self {
                client,
                capture,
                channels,
                bits,
                rate,
            })
        }
    }

    /// Adds every sample that is there now, the channels mixed into one, to `out`. False when the stream is gone.
    pub fn drain(&self, out: &mut Vec<f32>) -> bool {
        // SAFETY: COM calls on this thread's interfaces; the buffer Windows hands over is read for as many frames as it says
        // and given back before the next call.
        unsafe {
            loop {
                match self.capture.GetNextPacketSize() {
                    Ok(0) => return true,
                    Ok(_) => {}
                    Err(_) => return false,
                }
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                if self
                    .capture
                    .GetBuffer(&mut data, &mut frames, &mut flags, None, None)
                    .is_err()
                {
                    return false;
                }
                let count = frames as usize * self.channels;
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null();
                for frame in 0..frames as usize {
                    let mut sum = 0.0f32;
                    if !silent {
                        for channel in 0..self.channels {
                            let at = frame * self.channels + channel;
                            debug_assert!(at < count);
                            sum += if self.bits == 32 {
                                data.cast::<f32>().add(at).read_unaligned()
                            } else {
                                f32::from(data.cast::<i16>().add(at).read_unaligned()) / 32768.0
                            };
                        }
                    }
                    out.push(sum / self.channels as f32);
                }
                if self.capture.ReleaseBuffer(frames).is_err() {
                    return false;
                }
            }
        }
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        // SAFETY: a COM call on this thread's interface, which is still held.
        let _ = unsafe { self.client.Stop() };
    }
}
