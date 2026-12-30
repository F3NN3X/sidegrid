//! Every output, microphone and app with a volume, read and written through Core Audio. Everything here lives on the one
//! thread that owns Core Audio. What is new is registered for, so that its changes are heard.
use super::notify::Waker;
use crate::audio::{Act, By, Channel, Kind, No};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::path::Path;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::S_OK;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback};
use windows::Win32::Media::Audio::{
    AudioSessionStateExpired, DEVICE_STATE_ACTIVE, EDataFlow, ERole, IAudioSessionControl,
    IAudioSessionControl2, IAudioSessionEvents, IAudioSessionManager2, IAudioSessionNotification,
    IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, eCapture, eCommunications, eConsole,
    eRender,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CLSCTX_ALL, CoTaskMemFree, STGM_READ};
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

/// `Discord` for `discord.exe`.
fn stem_of(exe: &str) -> String {
    let stem = exe.strip_suffix(".exe").unwrap_or(exe);
    let mut chars = stem.chars();
    chars
        .next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(chars).collect())
}

/// The sessions on an output, through a manager of its own: for what is done to them and not heard from.
/// None when it can't list them.
fn fresh_sessions(device: &IMMDevice) -> Option<Vec<Session>> {
    // SAFETY: a COM call on this thread's interface.
    unsafe { device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) }
        .ok()
        .and_then(|manager| sessions(&manager))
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
                    let path = super::names::path_of(pid)?;
                    let exe = Path::new(&path)
                        .file_name()?
                        .to_string_lossy()
                        .to_lowercase();
                    let display = control2
                        .GetDisplayName()
                        .ok()
                        .map(take_string)
                        .unwrap_or_default();
                    // The file's description first, as 1.x names an app, then the name the session gave itself, then the file's.
                    let name = super::names::description(&path)
                        .or_else(|| Some(display).filter(|d| !d.is_empty() && !d.starts_with('@')))
                        .unwrap_or_else(|| stem_of(&exe));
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

/// What the mute of each session of an app is to be, by its name. The app can be muted on one output and heard on another one, and after a
/// solo it is so again: `kept` is how each was before that. It stays until all of it is given back.
fn mutes_of(
    sessions: &[(String, bool)],
    (muted, by): (bool, By),
    kept: &mut Option<HashMap<String, bool>>,
) -> Vec<bool> {
    let all = |muted| vec![muted; sessions.len()];
    let as_it_is = || sessions.iter().map(|(_, is)| *is).collect();
    let is_heard = sessions.iter().any(|(_, is)| !is);
    match (by, kept) {
        (By::Person, kept) => {
            *kept = None;
            all(muted)
        }
        // It was never touched, and is heard already.
        (_, None) if !muted && is_heard => as_it_is(),
        (By::Back, None) => all(muted),
        (By::Back, Some(kept)) => {
            let was = |(id, _): &(String, bool)| kept.get(id).copied().unwrap_or(muted);
            sessions.iter().map(was).collect()
        }
        (By::Solo, kept) => {
            // What came since then, as after the app was started again, can have its mute from the solo itself: that is no "before".
            let kept = kept.get_or_insert_with(|| sessions.iter().cloned().collect());
            // The one that is to sound does so where it did before, or everywhere.
            let was = |(id, _): &(String, bool)| kept.get(id).copied();
            if muted || !sessions.iter().any(|own| was(own) == Some(false)) {
                all(muted)
            } else {
                sessions.iter().map(|own| was(own) == Some(true)).collect()
            }
        }
    }
}

/// Why a device or an app isn't found, by how many outputs and microphones there are. With none at all it is Windows' sound that is away, as
/// while it starts again. Else it is gone, also when it was the only one of its kind.
fn missing_of(outputs: Option<usize>, inputs: Option<usize>) -> No {
    match (outputs, inputs) {
        (Some(0), Some(0)) | (None, _) | (_, None) => No::Refused,
        _ => No::Gone,
    }
}

/// Everything the thread keeps while it runs.
pub struct Sound {
    pub enumerator: IMMDeviceEnumerator,
    waker: Waker,
    names: HashMap<String, String>,
    endpoints: HashMap<String, EndpointWatch>,
    session_watches: HashMap<String, SessionWatch>,
    /// Of each app that a solo muted or unmuted: the mute that each of its sessions had before.
    kept: HashMap<String, HashMap<String, bool>>,
}

impl Sound {
    pub fn new(enumerator: IMMDeviceEnumerator, waker: Waker) -> Self {
        Self {
            enumerator,
            waker,
            names: HashMap::new(),
            endpoints: HashMap::new(),
            session_watches: HashMap::new(),
            kept: HashMap::new(),
        }
    }

    fn endpoints(&self, flow: EDataFlow) -> Vec<(String, IMMDevice)> {
        self.listed(flow).unwrap_or_default()
    }

    /// None when Windows can't list them.
    fn listed(&self, flow: EDataFlow) -> Option<Vec<(String, IMMDevice)>> {
        // SAFETY: COM calls on this thread's interfaces.
        unsafe {
            let all = self
                .enumerator
                .EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE);
            let list = all.ok()?;
            let all = (0..list.GetCount().ok()?)
                .filter_map(|i| list.Item(i).ok())
                .filter_map(|d| device_id(&d).map(|id| (id, d)));
            Some(all.collect())
        }
    }

    /// Why something isn't there.
    fn missing(&self) -> No {
        let count = |flow| self.listed(flow).map(|all| all.len());
        missing_of(count(eRender), count(eCapture))
    }

    /// The device that Windows uses for this: `eConsole` for everything, `eCommunications` for calls.
    fn default_id(&self, flow: EDataFlow, role: ERole) -> Option<String> {
        // SAFETY: a COM call on this thread's interface.
        unsafe { self.enumerator.GetDefaultAudioEndpoint(flow, role) }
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
            let default = self.default_id(flow, eConsole);
            let calls = self.default_id(flow, eCommunications);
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
                    in_use: default.as_deref() == Some(&id),
                    for_calls: calls.as_deref() == Some(&id),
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
                // SAFETY: COM calls on this thread's interface.
                let Some((level, muted)) =
                    (unsafe { s.volume.GetMasterVolume().ok().zip(s.volume.GetMute().ok()) })
                else {
                    continue;
                };
                // One that is heard on any output isn't muted.
                if let Some(own) = apps.iter_mut().find(|a| a.id == app) {
                    own.muted &= muted.as_bool();
                    continue;
                }
                apps.push(Channel {
                    id: app,
                    name: s.name,
                    kind: Kind::App,
                    level: percent(level),
                    muted: muted.as_bool(),
                    in_use: false,
                    for_calls: false,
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

    pub fn apply(&mut self, act: &Act) -> Result<(), No> {
        let (Act::Level { id, .. } | Act::Mute { id, .. } | Act::Use { id }) = act;
        let (kind, key) = id.split_once(':').ok_or(No::Gone)?;
        if kind == "app" {
            return self.apply_to_app(key, act);
        }
        let flow = if kind == "input" { eCapture } else { eRender };
        let own = self.endpoints(flow).into_iter().find(|(id, _)| id == key);
        let (_, device) = own.ok_or_else(|| self.missing())?;
        let mut volume = || self.watch_endpoint(key, &device).ok_or(No::Refused);
        // SAFETY: COM calls on this thread's interface; a null event context is allowed.
        let went = unsafe {
            match act {
                Act::Use { .. } => super::policy::set_default(key),
                Act::Level { level, .. } => volume()?
                    .SetMasterVolumeLevelScalar(f32::from(*level) / 100.0, std::ptr::null()),
                Act::Mute { muted, .. } => volume()?.SetMute(*muted, std::ptr::null()),
            }
        };
        went.map_err(|_| No::Refused)
    }

    /// The same for each session of an app, on every output.
    fn apply_to_app(&mut self, exe: &str, act: &Act) -> Result<(), No> {
        let outputs = self.endpoints(eRender);
        let (mut own, mut is_read) = (Vec::new(), outputs.is_empty());
        for (id, device) in outputs {
            let Some(all) = fresh_sessions(&device) else {
                continue;
            };
            is_read = true;
            let all = all.into_iter().filter(|s| s.exe == exe);
            own.extend(all.map(|s| (format!("{id}{}", s.instance), s.volume)));
        }
        if !is_read {
            return Err(No::Refused);
        }
        if own.is_empty() {
            let no = self.missing();
            // Nothing is left that it could be given back to. While the solo is on it can come back.
            if no == No::Gone && matches!(act, Act::Mute { by, .. } if *by != By::Solo) {
                self.kept.remove(exe);
            }
            return Err(no);
        }
        let mut is_done = true;
        match act {
            Act::Level { level, .. } => {
                for (_, volume) in &own {
                    let level = f32::from(*level) / 100.0;
                    // SAFETY: a COM call on this thread's interface; a null event context is allowed.
                    is_done &= unsafe { volume.SetMasterVolume(level, std::ptr::null()) }.is_ok();
                }
            }
            Act::Mute { muted, by, .. } => {
                let is = |(id, volume): &(String, ISimpleAudioVolume)| {
                    // SAFETY: a COM call on this thread's interface. One that can't say is told in any case.
                    let is = unsafe { volume.GetMute() }.map(|is| is.as_bool());
                    (id.clone(), is.unwrap_or(!*muted))
                };
                let sessions: Vec<_> = own.iter().map(is).collect();
                let mut kept = self.kept.remove(exe);
                let mutes = mutes_of(&sessions, (*muted, *by), &mut kept);
                for ((_, volume), muted) in own.iter().zip(mutes) {
                    // SAFETY: a COM call on this thread's interface; a null event context is allowed.
                    is_done &= unsafe { volume.SetMute(muted, std::ptr::null()) }.is_ok();
                }
                let kept = kept.filter(|_| *by != By::Back || !is_done);
                self.kept.extend(kept.map(|kept| (exe.into(), kept)));
            }
            Act::Use { .. } => is_done = false,
        }
        is_done.then_some(()).ok_or(No::Refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_solo_gives_an_app_the_mute_of_each_output_back_and_a_person_has_all_of_them() {
        let of = |one, two| [("one".to_string(), one), ("two".to_string(), two)];
        let (solo, back, person) = (By::Solo, By::Back, By::Person);
        let mut kept = None;
        assert_eq!(
            mutes_of(&of(true, false), (true, solo), &mut kept),
            [true, true]
        );
        // Only a part of it was done, and it is told so again.
        assert_eq!(
            mutes_of(&of(true, true), (true, solo), &mut kept),
            [true, true]
        );
        for now in [of(true, true), of(false, true)] {
            assert_eq!(mutes_of(&now, (false, back), &mut kept), [true, false]);
        }
        // Somebody wants to hear it, whatever a solo knows of it.
        assert_eq!(
            mutes_of(&of(true, false), (false, person), &mut kept),
            [false, false]
        );
        assert_eq!(kept, None);
        // It is started again during the solo, and Windows remembers the mute of that for one of its outputs.
        let anew = |one, two| [("three".to_string(), one), ("four".to_string(), two)];
        mutes_of(&of(false, false), (true, solo), &mut kept);
        assert_eq!(
            mutes_of(&anew(true, false), (true, solo), &mut kept),
            [true, true]
        );
        assert_eq!(
            mutes_of(&anew(true, true), (false, back), &mut kept),
            [false, false]
        );
        kept = None;
        assert_eq!(
            mutes_of(&of(true, false), (true, person), &mut kept),
            [true, true]
        );
        assert_eq!(
            mutes_of(&of(true, true), (false, person), &mut kept),
            [false, false]
        );

        // The one that sounds alone, as it was and when it was muted everywhere. Half of that is asked for again.
        assert_eq!(
            mutes_of(&of(true, false), (false, back), &mut kept),
            [true, false]
        );
        assert_eq!(
            mutes_of(&of(true, true), (false, solo), &mut kept),
            [false, false]
        );
        assert_eq!(
            mutes_of(&of(false, true), (false, solo), &mut kept),
            [false, false]
        );
        assert_eq!(
            mutes_of(&of(false, false), (true, back), &mut kept),
            [true, true]
        );
    }

    #[test]
    fn the_only_microphone_that_is_unplugged_is_gone_and_doesnt_hold_a_solo_up() {
        assert_eq!(missing_of(Some(2), Some(0)), No::Gone);
        assert_eq!(missing_of(Some(0), Some(1)), No::Gone);
        for away in [(Some(0), Some(0)), (None, Some(1)), (Some(1), None)] {
            assert_eq!(missing_of(away.0, away.1), No::Refused);
        }
    }
}
