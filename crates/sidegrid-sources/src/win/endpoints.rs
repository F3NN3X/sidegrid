//! Every output, microphone and app with a volume, read and written through Core Audio. Everything here lives on the one
//! thread that owns Core Audio. What is new is registered for, so that its changes are heard.
use super::notify::Waker;
use crate::audio::{Act, Channel, Kind};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::path::Path;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{CloseHandle, S_OK};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback};
use windows::Win32::Media::Audio::{
    AudioSessionStateExpired, DEVICE_STATE_ACTIVE, EDataFlow, IAudioSessionControl,
    IAudioSessionControl2, IAudioSessionEvents, IAudioSessionManager2, IAudioSessionNotification,
    IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, eCapture, eConsole, eRender,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CLSCTX_ALL, CoTaskMemFree, STGM_READ};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{Interface, PCWSTR, PWSTR};

/// The id Windows gives the session for its own sounds, which belongs to no process.
const SYSTEM_SOUNDS: &str = "system sounds";

fn take_string(p: PWSTR) -> String {
    // SAFETY: `p` came from a Core Audio call that allocates it with CoTaskMemAlloc and hands it over.
    unsafe {
        let s = if p.is_null() {
            String::new()
        } else {
            p.to_string().unwrap_or_default()
        };
        CoTaskMemFree(Some(p.0 as *const c_void));
        s
    }
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn device_id(device: &IMMDevice) -> Option<String> {
    // SAFETY: a plain COM call on an interface of this thread.
    unsafe { device.GetId() }.ok().map(take_string)
}

fn friendly_name(device: &IMMDevice) -> Option<String> {
    // SAFETY: COM calls on this thread's interfaces; the string it returns is freed by `take_string`.
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ).ok()?;
        let value = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
        PropVariantToStringAlloc(&value).ok().map(take_string)
    }
}

fn percent(scalar: f32) -> u8 {
    (scalar * 100.0).round().clamp(0.0, 100.0) as u8
}

/// What is registered with Windows for an endpoint, taken off when it goes.
struct EndpointWatch {
    volume: IAudioEndpointVolume,
    on_volume: IAudioEndpointVolumeCallback,
    sessions: Option<(IAudioSessionManager2, IAudioSessionNotification)>,
}

impl Drop for EndpointWatch {
    fn drop(&mut self) {
        // SAFETY: COM calls on this thread's interfaces, undoing what was registered.
        unsafe {
            let _ = self.volume.UnregisterControlChangeNotify(&self.on_volume);
            if let Some((manager, on_session)) = &self.sessions {
                let _ = manager.UnregisterSessionNotification(on_session);
            }
        }
    }
}

struct SessionWatch(IAudioSessionControl, IAudioSessionEvents);

impl Drop for SessionWatch {
    fn drop(&mut self) {
        // SAFETY: a COM call on this thread's interface, undoing what was registered.
        let _ = unsafe { self.0.UnregisterAudioSessionNotification(&self.1) };
    }
}

/// One session of an app on an output.
struct Session {
    exe: String,
    name: String,
    instance: String,
    control: IAudioSessionControl,
    volume: ISimpleAudioVolume,
}

fn exe_path_of(pid: u32) -> Option<String> {
    // SAFETY: the handle is closed before returning; the buffer is as long as the length that is passed.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut len = buffer.len() as u32;
        let queried = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(process);
        queried.ok()?;
        Some(String::from_utf16_lossy(&buffer[..len as usize]))
    }
}

/// `Discord` for `discord.exe`.
fn stem_of(exe: &str) -> String {
    let stem = exe.strip_suffix(".exe").unwrap_or(exe);
    let mut chars = stem.chars();
    chars
        .next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(chars).collect())
}

/// The sessions on an output, through a manager of its own: for what is done to them and not heard from.
fn fresh_sessions(device: &IMMDevice) -> Vec<Session> {
    // SAFETY: a COM call on this thread's interface.
    unsafe { device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) }
        .ok()
        .and_then(|manager| sessions(&manager))
        .unwrap_or_default()
}

/// None when the manager cannot list: it is no good any more.
fn sessions(manager: &IAudioSessionManager2) -> Option<Vec<Session>> {
    // SAFETY: COM calls on this thread's interfaces.
    unsafe {
        let list = manager.GetSessionEnumerator().ok()?;
        Some(
            (0..list.GetCount().unwrap_or(0))
                .filter_map(|i| {
                    let control = list.GetSession(i).ok()?;
                    if control.GetState().ok()? == AudioSessionStateExpired {
                        return None;
                    }
                    let control2 = control.cast::<IAudioSessionControl2>().ok()?;
                    let volume = control.cast::<ISimpleAudioVolume>().ok()?;
                    let instance = take_string(control2.GetSessionInstanceIdentifier().ok()?);
                    // S_OK is "yes" (S_FALSE, which is_ok() would also take, is "no"): the session for Windows' own sounds.
                    if control2.IsSystemSoundsSession() == S_OK {
                        return Some(Session {
                            exe: SYSTEM_SOUNDS.into(),
                            name: "System sounds".into(),
                            instance,
                            control,
                            volume,
                        });
                    }
                    let pid = control2.GetProcessId().ok()?;
                    // This program's own sound is not a channel: a solo would mute it.
                    if pid == std::process::id() {
                        return None;
                    }
                    let path = exe_path_of(pid)?;
                    let exe = Path::new(&path)
                        .file_name()?
                        .to_string_lossy()
                        .to_lowercase();
                    let display = control2
                        .GetDisplayName()
                        .ok()
                        .map(take_string)
                        .unwrap_or_default();
                    let name = if display.is_empty() || display.starts_with('@') {
                        stem_of(&exe)
                    } else {
                        display
                    };
                    Some(Session {
                        exe,
                        name,
                        instance,
                        control,
                        volume,
                    })
                })
                .collect(),
        )
    }
}

/// Everything the thread keeps while it runs.
pub struct Sound {
    pub enumerator: IMMDeviceEnumerator,
    waker: Waker,
    names: HashMap<String, String>,
    endpoints: HashMap<String, EndpointWatch>,
    session_watches: HashMap<String, SessionWatch>,
}

impl Sound {
    pub fn new(enumerator: IMMDeviceEnumerator, waker: Waker) -> Self {
        Self {
            enumerator,
            waker,
            names: HashMap::new(),
            endpoints: HashMap::new(),
            session_watches: HashMap::new(),
        }
    }

    fn endpoints(&self, flow: EDataFlow) -> Vec<(String, IMMDevice)> {
        // SAFETY: COM calls on this thread's interfaces.
        unsafe {
            let Ok(list) = self
                .enumerator
                .EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)
            else {
                return Vec::new();
            };
            (0..list.GetCount().unwrap_or(0))
                .filter_map(|i| list.Item(i).ok())
                .filter_map(|d| device_id(&d).map(|id| (id, d)))
                .collect()
        }
    }

    fn default_id(&self, flow: EDataFlow) -> Option<String> {
        // SAFETY: a COM call on this thread's interface.
        unsafe { self.enumerator.GetDefaultAudioEndpoint(flow, eConsole) }
            .ok()
            .and_then(|d| device_id(&d))
    }

    pub fn device(&self, id: &str) -> Option<IMMDevice> {
        let id = wide(id);
        // SAFETY: a COM call on this thread's interface; `id` ends in a NUL and outlives the call.
        unsafe { self.enumerator.GetDevice(PCWSTR(id.as_ptr())) }.ok()
    }

    /// Everything as it is now. What is new is registered for, so that its changes are heard.
    pub fn read(&mut self) -> Vec<Channel> {
        let mut channels = Vec::new();
        let (mut seen, mut seen_sessions) = (HashSet::new(), HashSet::new());
        for (flow, kind) in [(eRender, Kind::Output), (eCapture, Kind::Input)] {
            let default = self.default_id(flow);
            let mut list = Vec::new();
            for (id, device) in self.endpoints(flow) {
                let watch = self.watch_endpoint(&id, &device);
                let Some(volume) = watch else { continue };
                // SAFETY: COM calls on this thread's interface.
                let Some((level, muted)) = (unsafe {
                    volume
                        .GetMasterVolumeLevelScalar()
                        .ok()
                        .zip(volume.GetMute().ok())
                }) else {
                    continue;
                };
                let name = self
                    .names
                    .entry(id.clone())
                    .or_insert_with(|| friendly_name(&device).unwrap_or_else(|| id.clone()))
                    .clone();
                seen.insert(id.clone());
                list.push(Channel {
                    in_use: flow == eRender && default.as_deref() == Some(&id),
                    id: format!("{}:{id}", kind.word()),
                    name,
                    kind,
                    level: percent(level),
                    muted: muted.as_bool(),
                });
            }
            list.sort_by(|a, b| {
                a.name
                    .to_lowercase()
                    .cmp(&b.name.to_lowercase())
                    .then_with(|| a.id.cmp(&b.id))
            });
            channels.extend(list);
        }
        let mut apps: Vec<Channel> = Vec::new();
        for (id, device) in self.endpoints(eRender) {
            let Some(manager) = self.session_manager(&id, &device) else {
                continue;
            };
            let Some(listed) = sessions(&manager) else {
                // A manager that cannot list is forgotten, and made anew at the next look.
                if let Some((old, events)) =
                    self.endpoints.get_mut(&id).and_then(|w| w.sessions.take())
                {
                    // SAFETY: a COM call on this thread's interface, with the events that were registered on it.
                    let _ = unsafe { old.UnregisterSessionNotification(&events) };
                }
                continue;
            };
            for s in listed {
                if !self
                    .session_watches
                    .contains_key(&format!("{id}{}", s.instance))
                {
                    let events: IAudioSessionEvents = self.waker.clone().into();
                    // SAFETY: a COM call on this thread's interface; the events object is kept as long as it is registered.
                    if unsafe { s.control.RegisterAudioSessionNotification(&events) }.is_ok() {
                        self.session_watches.insert(
                            format!("{id}{}", s.instance),
                            SessionWatch(s.control.clone(), events),
                        );
                    }
                }
                seen_sessions.insert(format!("{id}{}", s.instance));
                let app = format!("app:{}", s.exe);
                if apps.iter().any(|a| a.id == app) {
                    continue;
                }
                // SAFETY: COM calls on this thread's interface.
                let Some((level, muted)) =
                    (unsafe { s.volume.GetMasterVolume().ok().zip(s.volume.GetMute().ok()) })
                else {
                    continue;
                };
                apps.push(Channel {
                    id: app,
                    name: s.name,
                    kind: Kind::App,
                    level: percent(level),
                    muted: muted.as_bool(),
                    in_use: false,
                });
            }
        }
        apps.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });
        channels.extend(apps);
        self.endpoints.retain(|id, _| seen.contains(id));
        self.session_watches
            .retain(|id, _| seen_sessions.contains(id));
        channels
    }

    /// The volume control of an endpoint, registered for its changes when it is new.
    fn watch_endpoint(&mut self, id: &str, device: &IMMDevice) -> Option<IAudioEndpointVolume> {
        if let Some(known) = self.endpoints.get(id) {
            return Some(known.volume.clone());
        }
        // SAFETY: COM calls on this thread's interfaces; what is registered is kept, and taken off, by `EndpointWatch`.
        unsafe {
            let volume = device
                .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                .ok()?;
            let on_volume: IAudioEndpointVolumeCallback = self.waker.clone().into();
            volume.RegisterControlChangeNotify(&on_volume).ok()?;
            self.endpoints.insert(
                id.to_string(),
                EndpointWatch {
                    volume: volume.clone(),
                    on_volume,
                    sessions: None,
                },
            );
            Some(volume)
        }
    }

    /// The session manager of an output: the one that is told of new sessions is the one that lists them. A registration that
    /// failed is tried again at every look.
    fn session_manager(&mut self, id: &str, device: &IMMDevice) -> Option<IAudioSessionManager2> {
        self.watch_endpoint(id, device)?;
        let watch = self.endpoints.get_mut(id)?;
        if let Some((manager, _)) = &watch.sessions {
            return Some(manager.clone());
        }
        // SAFETY: COM calls on this thread's interfaces; the registration is kept, and taken off, by `EndpointWatch`.
        unsafe {
            let manager = device
                .Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
                .ok()?;
            let on_session: IAudioSessionNotification = self.waker.clone().into();
            // Without the registration the apps are still listed, and the registration is tried again at the next look.
            if manager.RegisterSessionNotification(&on_session).is_err() {
                return Some(manager);
            }
            watch.sessions = Some((manager.clone(), on_session));
            // Windows announces new sessions only once the existing ones have been listed; whether that works is not needed here.
            let _ = manager
                .GetSessionEnumerator()
                .and_then(|list| list.GetCount());
            Some(manager)
        }
    }

    pub fn apply(&mut self, act: &Act) {
        let id = match act {
            Act::Level { id, .. } | Act::Mute { id, .. } | Act::Use { id } => id,
        };
        let Some((kind, key)) = id.split_once(':') else {
            return;
        };
        if kind == "app" {
            for s in self
                .endpoints(eRender)
                .iter()
                .flat_map(|(_, d)| fresh_sessions(d))
                .filter(|s| s.exe == key)
            {
                // SAFETY: COM calls on this thread's interface; a null event context is allowed.
                let _ = unsafe {
                    match act {
                        Act::Level { level, .. } => s
                            .volume
                            .SetMasterVolume(f32::from(*level) / 100.0, std::ptr::null()),
                        Act::Mute { muted, .. } => s.volume.SetMute(*muted, std::ptr::null()),
                        Act::Use { .. } => Ok(()),
                    }
                };
            }
            return;
        }
        let flow = if kind == "input" { eCapture } else { eRender };
        let Some((_, device)) = self.endpoints(flow).into_iter().find(|(i, _)| i == key) else {
            return;
        };
        match act {
            Act::Use { .. } => super::policy::set_default(key),
            _ => {
                let Some(volume) = self.watch_endpoint(key, &device) else {
                    return;
                };
                // SAFETY: COM calls on this thread's interface; a null event context is allowed.
                let _ = unsafe {
                    match act {
                        Act::Level { level, .. } => volume.SetMasterVolumeLevelScalar(
                            f32::from(*level) / 100.0,
                            std::ptr::null(),
                        ),
                        Act::Mute { muted, .. } => volume.SetMute(*muted, std::ptr::null()),
                        Act::Use { .. } => Ok(()),
                    }
                };
            }
        }
    }
}
