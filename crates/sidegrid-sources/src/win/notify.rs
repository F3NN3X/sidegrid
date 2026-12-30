//! What Windows tells by itself: a device that came or went, a volume or a mute that moved, a session that began or ended.
use crate::audio::{Act, Hears, Measure};
use std::sync::mpsc::Sender;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    AUDIO_VOLUME_NOTIFICATION_DATA, AudioSessionDisconnectReason, AudioSessionState, DEVICE_STATE,
    EDataFlow, ERole, IAudioSessionControl, IAudioSessionEvents, IAudioSessionEvents_Impl,
    IAudioSessionNotification, IAudioSessionNotification_Impl, IMMNotificationClient,
    IMMNotificationClient_Impl,
};
use windows::core::{BOOL, GUID, PCWSTR, Ref, implement};

pub enum Msg {
    Changed,
    /// All of one command.
    Acts(Vec<Act>, std::time::Instant, Option<Hears>),
    Measure(Measure),
}

/// Every notification from Windows only wakes the thread, which then reads what changed.
#[implement(
    IMMNotificationClient,
    IAudioEndpointVolumeCallback,
    IAudioSessionEvents,
    IAudioSessionNotification
)]
#[derive(Clone)]
pub struct Waker(pub Sender<Msg>);

impl Waker {
    fn wake(&self) -> windows::core::Result<()> {
        let _ = self.0.send(Msg::Changed);
        Ok(())
    }
}

impl IMMNotificationClient_Impl for Waker_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
        self.wake()
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        self.wake()
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        self.wake()
    }
    fn OnDefaultDeviceChanged(
        &self,
        _: EDataFlow,
        _: ERole,
        _: &PCWSTR,
    ) -> windows::core::Result<()> {
        self.wake()
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

impl IAudioEndpointVolumeCallback_Impl for Waker_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        self.wake()
    }
}

impl IAudioSessionNotification_Impl for Waker_Impl {
    fn OnSessionCreated(&self, _: Ref<IAudioSessionControl>) -> windows::core::Result<()> {
        self.wake()
    }
}

impl IAudioSessionEvents_Impl for Waker_Impl {
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> windows::core::Result<()> {
        self.wake()
    }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> windows::core::Result<()> {
        self.wake()
    }
    fn OnChannelVolumeChanged(
        &self,
        _: u32,
        _: *const f32,
        _: u32,
        _: *const GUID,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnStateChanged(&self, _: AudioSessionState) -> windows::core::Result<()> {
        self.wake()
    }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> windows::core::Result<()> {
        self.wake()
    }
}
