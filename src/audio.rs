use crate::{command::Change, events::Watch};
use std::ptr::null;
use windows::{
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Media::Audio::{Endpoints::IAudioEndpointVolume, *},
        System::Com::{StructuredStorage::*, *},
    },
    core::{Interface, PWSTR, Result},
};

// Keep all COM handles inside the callback, on the initializing thread.
pub fn with_audio(run: impl FnOnce() -> Result<()>) -> Result<()> {
    // SAFETY: The audio thread initializes COM before any window. Balance even S_FALSE.
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let result = run();
    // SAFETY: All interfaces have been dropped before leaving the callback.
    unsafe { CoUninitialize() };
    result
}

// SAFETY requirement: the caller transfers a task-allocated, terminated string.
unsafe fn take_string(s: PWSTR) -> String {
    if s.is_null() {
        return String::new();
    }
    // SAFETY: Copy the supplied COM string before releasing it exactly once.
    unsafe {
        let value = s.to_string().unwrap_or_default();
        CoTaskMemFree(Some(s.0.cast()));
        value
    }
}

fn name(device: &IMMDevice) -> Result<String> {
    // SAFETY: The property store returns an initialized variant. The converted
    // string is independently allocated and remains valid after clearing it.
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ)?;
        let mut value = store.GetValue(&PKEY_Device_FriendlyName)?;
        let text = PropVariantToStringAlloc(&value);
        PropVariantClear(&mut value)?;
        Ok(take_string(text?))
    }
}

pub fn enumerate(mut watch: Option<&mut Watch>) -> Result<Vec<Channel>> {
    // SAFETY: COM is initialized and all typed interfaces stay on this thread.
    let devices: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
    if let Some(w) = watch.as_deref_mut() {
        let _ = w.devices(&devices);
    } else {
        // SAFETY: Query only active endpoints while the enumerator is alive.
        unsafe {
            let outputs = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            for i in 0..outputs.GetCount()? {
                if let Ok(label) = outputs.Item(i).and_then(|d| name(&d)) {
                    println!("  {label}");
                }
            }
        }
    }
    // SAFETY: Use the active COM apartment for the multimedia endpoint.
    let default = unsafe { devices.GetDefaultAudioEndpoint(eRender, eMultimedia)? };
    // SAFETY: No activation parameters are needed for endpoint volume.
    let master = unsafe { default.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)? };
    if let Some(w) = watch.as_deref_mut() {
        let _ = w.master(&master);
    }
    let mut channels = vec![Channel {
        label: name(&default).unwrap_or_else(|_| "Default output".into()),
        // SAFETY: GetId transfers a task-allocated endpoint identifier.
        output_id: unsafe { default.GetId().map(|id| take_string(id)).ok() },
        session: None,
        control: Control::Master(master),
        path: String::new(),
    }];
    if let Err(error) = sessions(&default, &mut channels, watch) {
        eprintln!("Session enumeration failed: {error}");
    }
    Ok(channels)
}

fn sessions(
    device: &IMMDevice,
    channels: &mut Vec<Channel>,
    mut watch: Option<&mut Watch>,
) -> Result<()> {
    // SAFETY: Activate the manager on the current apartment and retain the
    // enumerator while querying its snapshot.
    let (list, count) = unsafe {
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        if let Some(w) = watch.as_deref_mut() {
            let _ = w.sessions(&manager);
        }
        let list = manager.GetSessionEnumerator()?;
        let count = list.GetCount()?;
        (list, count)
    };
    for i in 0..count {
        // SAFETY: GetSession checks the index. A session can expire mid-read.
        let session = unsafe { list.GetSession(i) }.and_then(|s| s.cast::<IAudioSessionControl2>());
        if let (Some(w), Ok(s)) = (watch.as_deref_mut(), &session) {
            let _ = w.session(s);
        }
        match session.and_then(channel) {
            Ok(Some(item)) => channels.push(item),
            Ok(None) => (),
            Err(error) => eprintln!("Session {i} unavailable: {error}"),
        }
    }
    Ok(())
}

fn channel(session: IAudioSessionControl2) -> Result<Option<Channel>> {
    // SAFETY: The session is held alive throughout these queries. GetDisplayName
    // transfers a COM string even when the friendly name is empty.
    let mut path = String::new();
    let label = unsafe {
        if session.GetState()? == AudioSessionStateExpired {
            return Ok(None);
        }
        if session.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK {
            "System sounds".into()
        } else {
            let pid = session.GetProcessId()?;
            path = process_name(pid).unwrap_or_default();
            let display = session
                .GetDisplayName()
                .map(|s| take_string(s))
                .unwrap_or_default();
            let name = if display.is_empty() {
                std::path::Path::new(&path)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            } else {
                display
            };
            format!("{name} (PID {pid})").trim().to_owned()
        }
    };
    // SAFETY: Both getters transfer task-allocated strings. An expired
    // session may lose its identifiers before its volume control disappears.
    let ids = unsafe {
        SessionIds {
            group: session
                .GetGroupingParam()
                .ok()
                .filter(|v| *v != windows_core::GUID::zeroed())
                .map(|v| format!("{v:?}"))
                .unwrap_or_default(),
            logical: session
                .GetSessionIdentifier()
                .map(|s| take_string(s))
                .unwrap_or_default(),
            instance: session
                .GetSessionInstanceIdentifier()
                .map(|s| take_string(s))
                .unwrap_or_default(),
        }
    };
    Ok(Some(Channel {
        session: Some(ids),
        label,
        path,
        output_id: None,
        control: Control::Session(session.cast()?),
    }))
}

fn process_name(pid: u32) -> Result<String> {
    use windows::Win32::{Foundation::CloseHandle, System::Threading::*};
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: Query only the image path. The buffer length is in UTF-16 units.
    // Close the owned handle on both success and failure.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)?;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        );
        CloseHandle(process)?;
        result?;
    }
    let path = String::from_utf16_lossy(&buffer[..length as usize]);
    Ok(path)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionIds {
    pub group: String,
    pub logical: String,
    pub instance: String,
}

pub struct Channel {
    pub session: Option<SessionIds>,
    pub label: String,
    pub path: String,
    pub output_id: Option<String>,
    control: Control,
}
enum Control {
    Silent,
    Master(IAudioEndpointVolume),
    Session(ISimpleAudioVolume),
}

impl Channel {
    pub fn silent(pid: u32) -> Option<Self> {
        let path = process_name(pid).ok()?;
        let label = std::path::Path::new(&path)
            .file_stem()?
            .to_string_lossy()
            .into_owned();
        Some(Self {
            session: None,
            output_id: None,
            label,
            path,
            control: Control::Silent,
        })
    }
    pub fn is_silent(&self) -> bool {
        matches!(self.control, Control::Silent)
    }
    pub fn read(&self) -> Result<(u8, bool)> {
        // SAFETY: Each handle retains its COM interface until this call returns.
        let (level, muted) = unsafe {
            match &self.control {
                Control::Silent => {
                    return Err(windows_core::Error::from_hresult(
                        windows::Win32::Foundation::E_NOTIMPL,
                    ));
                }
                Control::Master(m) => (m.GetMasterVolumeLevelScalar()?, m.GetMute()?),
                Control::Session(s) => (s.GetMasterVolume()?, s.GetMute()?),
            }
        };
        Ok(((level * 100.).round() as u8, muted.as_bool()))
    }

    pub fn apply(&self, change: Change) -> Result<()> {
        // SAFETY: Scalar values are restricted to [0,1]. Null selects the
        // default event context. Never resolve a stale index to a new session.
        unsafe {
            match (&self.control, change) {
                (Control::Silent, _) => Err(windows_core::Error::from_hresult(
                    windows::Win32::Foundation::E_NOTIMPL,
                )),
                (Control::Master(m), Change::Volume(v)) => {
                    m.SetMasterVolumeLevelScalar(v.scalar(), null())
                }
                (Control::Master(m), Change::Mute(b)) => m.SetMute(b, null()),
                (Control::Session(s), Change::Volume(v)) => s.SetMasterVolume(v.scalar(), null()),
                (Control::Session(s), Change::Mute(b)) => s.SetMute(b, null()),
            }
        }
    }
}

pub mod output;
