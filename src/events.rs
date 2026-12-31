use windows::Win32::{
    Foundation::PROPERTYKEY,
    Media::Audio::{Endpoints::*, *},
};
use windows_core::{BOOL, GUID, PCWSTR, Ref, Result, implement};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const LEVELS: u32 = WM_APP + 10;
pub const RELOAD: u32 = WM_APP + 11;

// COM invokes these on worker threads. Never borrow UI state or call back into
// the audio service here. A posted message carries no pointers or owned data.
#[implement(
    IAudioEndpointVolumeCallback,
    IAudioSessionEvents,
    IAudioSessionNotification,
    IMMNotificationClient
)]
struct Listener(isize);
impl Listener_Impl {
    fn post(&self, msg: u32) -> Result<()> {
        // SAFETY: Posting to a closed window fails harmlessly.
        unsafe {
            PostMessageW(self.0 as _, msg, 0, 0);
        }
        Ok(())
    }
}
impl IAudioEndpointVolumeCallback_Impl for Listener_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        self.post(LEVELS)
    }
}
impl IAudioSessionEvents_Impl for Listener_Impl {
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> Result<()> {
        self.post(LEVELS)
    }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        self.post(RELOAD)
    }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnStateChanged(&self, state: AudioSessionState) -> Result<()> {
        if state == AudioSessionStateExpired {
            self.post(RELOAD)
        } else {
            Ok(())
        }
    }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Result<()> {
        self.post(RELOAD)
    }
}
impl IAudioSessionNotification_Impl for Listener_Impl {
    fn OnSessionCreated(&self, _: Ref<IAudioSessionControl>) -> Result<()> {
        self.post(RELOAD)
    }
}
impl IMMNotificationClient_Impl for Listener_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        self.post(RELOAD)
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        self.post(RELOAD)
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        self.post(RELOAD)
    }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if flow == eRender && role == eMultimedia {
            self.post(RELOAD)
        } else {
            Ok(())
        }
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

pub struct Watch {
    window: isize,
    cleanup: Vec<Box<dyn FnOnce()>>,
}
impl Watch {
    pub fn new(window: isize) -> Self {
        Self {
            window,
            cleanup: vec![],
        }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        while let Some(remove) = self.cleanup.pop() {
            remove();
        }
    }
}
macro_rules! watch {
    ($name:ident,$source:ty,$callback:ty,$add:ident,$remove:ident) => {
        impl Watch {
            pub fn $name(&mut self, source: &$source) -> Result<()> {
                let sink: $callback = Listener(self.window).into();
                let source = source.clone();
                // SAFETY: Keep both COM references until we unregister on the UI thread.
                unsafe {
                    source.$add(&sink)?;
                }
                self.cleanup.push(Box::new(move || {
                    // SAFETY: The captured pair is the one registered above.
                    unsafe {
                        let _ = source.$remove(&sink);
                    }
                }));
                Ok(())
            }
        }
    };
}
watch!(
    devices,
    IMMDeviceEnumerator,
    IMMNotificationClient,
    RegisterEndpointNotificationCallback,
    UnregisterEndpointNotificationCallback
);
watch!(
    master,
    IAudioEndpointVolume,
    IAudioEndpointVolumeCallback,
    RegisterControlChangeNotify,
    UnregisterControlChangeNotify
);
watch!(
    sessions,
    IAudioSessionManager2,
    IAudioSessionNotification,
    RegisterSessionNotification,
    UnregisterSessionNotification
);
watch!(
    session,
    IAudioSessionControl2,
    IAudioSessionEvents,
    RegisterAudioSessionNotification,
    UnregisterAudioSessionNotification
);
