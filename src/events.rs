use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};
use windows::Win32::{
    Foundation::PROPERTYKEY,
    Media::Audio::{Endpoints::*, *},
};
use windows_core::{BOOL, GUID, PCWSTR, Ref, Result, implement};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const LEVELS: u32 = WM_APP + 10;
pub const RELOAD: u32 = WM_APP + 11;

// Each panel snapshot owns its queue flags. Duplicate events before a read
// can share one message because the UI reads the latest Windows state.
#[derive(Default)]
struct Pending(AtomicU8);
impl Pending {
    fn bit(msg: u32) -> u8 {
        if msg == LEVELS { 1 } else { 2 }
    }
    fn claim(&self, msg: u32) -> bool {
        let bit = Self::bit(msg);
        self.0.fetch_or(bit, Ordering::Relaxed) & bit == 0
    }
    fn clear(&self, msg: u32) {
        self.0.fetch_and(!Self::bit(msg), Ordering::Relaxed);
    }
}

// COM invokes these on worker threads. Never borrow UI state or call back into
// the audio service here. A posted message carries no pointers or owned data.
#[implement(
    IAudioEndpointVolumeCallback,
    IAudioSessionEvents,
    IAudioSessionNotification,
    IMMNotificationClient
)]
struct Listener(isize, Arc<Pending>);
impl Listener_Impl {
    fn post(&self, msg: u32) -> Result<()> {
        if !self.1.claim(msg) {
            return Ok(());
        }
        // SAFETY: Posting to a closed window fails harmlessly.
        unsafe {
            if PostMessageW(self.0 as _, msg, 0, 0) == 0 {
                self.1.clear(msg);
            }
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
        self.post(RELOAD)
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
    pending: Arc<Pending>,
    cleanup: Vec<Box<dyn FnOnce()>>,
}
impl Watch {
    pub fn received(&self, msg: u32) {
        self.pending.clear(msg);
    }
    pub fn new(window: isize) -> Self {
        Self {
            window,
            cleanup: vec![],
            pending: Arc::default(),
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
                let sink: $callback = Listener(self.window, self.pending.clone()).into();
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

#[test]
fn bursts_queue_one_message_of_each_kind_until_dispatched() {
    let pending = Pending::default();
    assert!(pending.claim(LEVELS));
    assert!(pending.claim(RELOAD));
    for _ in 0..1000 {
        assert!(!pending.claim(LEVELS));
    }
    pending.clear(LEVELS);
    assert!(pending.claim(LEVELS));
    assert!(!pending.claim(RELOAD));
}
