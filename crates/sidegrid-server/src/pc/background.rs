//! Work that nobody waits for makes way for everything else.
use std::marker::PhantomData;
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN, THREAD_MODE_BACKGROUND_END,
};

/// As long as this is held, Windows gives this thread the processor and the disk after others. It stays on its thread.
pub struct Background(PhantomData<*const ()>);

impl Background {
    pub fn begin() -> Self {
        // SAFETY: it is this thread's own handle, which is always there. Refused, the work only isn't put behind.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
        Self(PhantomData)
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        // SAFETY: as above.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END) };
    }
}
