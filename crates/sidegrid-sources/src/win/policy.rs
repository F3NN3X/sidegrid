//! The default sound device, set the way the Sound settings do it.
use windows::Win32::Media::Audio::{eCommunications, eConsole, eMultimedia};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{GUID, PCWSTR};

/// `IPolicyConfig`: the interface the Sound settings and every switcher of the default device use, though Windows does not
/// document it. Only `SetDefaultEndpoint` is called; the methods before it keep the layout.
#[allow(non_snake_case)]
mod interface {
    use std::ffi::c_void;
    use windows::Win32::Media::Audio::ERole;
    use windows::core::{BOOL, HRESULT, PCWSTR};

    #[windows_core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
    pub unsafe trait IPolicyConfig: windows_core::IUnknown {
        pub unsafe fn GetMixFormat(&self, device: PCWSTR, format: *mut c_void) -> HRESULT;
        pub unsafe fn GetDeviceFormat(
            &self,
            device: PCWSTR,
            default: BOOL,
            format: *mut c_void,
        ) -> HRESULT;
        pub unsafe fn ResetDeviceFormat(&self, device: PCWSTR) -> HRESULT;
        pub unsafe fn SetDeviceFormat(
            &self,
            device: PCWSTR,
            endpoint_format: *mut c_void,
            mix_format: *mut c_void,
        ) -> HRESULT;
        pub unsafe fn GetProcessingPeriod(
            &self,
            device: PCWSTR,
            default: BOOL,
            default_period: *mut i64,
            min_period: *mut i64,
        ) -> HRESULT;
        pub unsafe fn SetProcessingPeriod(&self, device: PCWSTR, period: *mut i64) -> HRESULT;
        pub unsafe fn GetShareMode(&self, device: PCWSTR, mode: *mut c_void) -> HRESULT;
        pub unsafe fn SetShareMode(&self, device: PCWSTR, mode: *mut c_void) -> HRESULT;
        pub unsafe fn GetPropertyValue(
            &self,
            device: PCWSTR,
            fx: BOOL,
            key: *const c_void,
            value: *mut c_void,
        ) -> HRESULT;
        pub unsafe fn SetPropertyValue(
            &self,
            device: PCWSTR,
            fx: BOOL,
            key: *const c_void,
            value: *mut c_void,
        ) -> HRESULT;
        pub unsafe fn SetDefaultEndpoint(&self, device: PCWSTR, role: ERole) -> HRESULT;
        pub unsafe fn SetEndpointVisibility(&self, device: PCWSTR, visible: BOOL) -> HRESULT;
    }
}

use interface::IPolicyConfig;

const POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// Makes an active endpoint the default one for every role.
pub fn set_default(id: &str) {
    let id: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
    // SAFETY: the policy config is made and used on this thread; `id` ends in a NUL and outlives the calls.
    unsafe {
        let Ok(policy) =
            CoCreateInstance::<_, IPolicyConfig>(&POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)
        else {
            return;
        };
        for role in [eConsole, eMultimedia, eCommunications] {
            let _ = policy.SetDefaultEndpoint(PCWSTR(id.as_ptr()), role);
        }
    }
}
