use crate::command::Change;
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
pub fn with_mixer(run: impl FnOnce(&[Channel])) -> Result<()> {
    // SAFETY: This console thread has no UI apartment. Balance even S_FALSE.
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let result = enumerate().map(|channels| run(&channels));
    // SAFETY: All interfaces have been dropped by the consuming map above.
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

fn enumerate() -> Result<Vec<Channel>> {
    // SAFETY: COM is initialized and all typed interfaces stay on this thread.
    let devices: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
    // SAFETY: Only inspect active rendering endpoints within the snapshot.
    let (outputs, count, default) = unsafe {
        let outputs = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let count = outputs.GetCount()?;
        let default = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        (outputs, count, default)
    };
    for i in 0..count {
        // SAFETY: Item validates the index if the endpoint disappears.
        if let Ok(label) = unsafe { outputs.Item(i) }.and_then(|d| name(&d)) {
            println!("  {label}");
        }
    }
    // SAFETY: No activation parameters are needed for endpoint volume.
    let master = unsafe { default.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)? };
    let mut channels = vec![Channel {
        label: name(&default).unwrap_or_else(|_| "Default output".into()),
        control: Control::Master(master),
    }];
    if let Err(error) = sessions(&default, &mut channels) {
        eprintln!("Session enumeration failed: {error}");
    }
    Ok(channels)
}

fn sessions(device: &IMMDevice, channels: &mut Vec<Channel>) -> Result<()> {
    // SAFETY: Activate the manager on the current apartment and retain the
    // enumerator while querying its snapshot.
    let (list, count) = unsafe {
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let list = manager.GetSessionEnumerator()?;
        let count = list.GetCount()?;
        (list, count)
    };
    for i in 0..count {
        // SAFETY: GetSession checks the index. A session can expire mid-read.
        let session = unsafe { list.GetSession(i) }.and_then(|s| s.cast::<IAudioSessionControl2>());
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
    let label = unsafe {
        if session.GetState()? == AudioSessionStateExpired {
            return Ok(None);
        }
        if session.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK {
            "System sounds".into()
        } else {
            let pid = session.GetProcessId()?;
            let display = session
                .GetDisplayName()
                .map(|s| take_string(s))
                .unwrap_or_default();
            let name = if display.is_empty() {
                process_name(pid).unwrap_or_default()
            } else {
                display
            };
            format!("{name} (PID {pid})").trim().to_owned()
        }
    };
    Ok(Some(Channel {
        label,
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
    Ok(path.rsplit('\\').next().unwrap_or_default().to_owned())
}

pub struct Channel {
    pub label: String,
    control: Control,
}
enum Control {
    Master(IAudioEndpointVolume),
    Session(ISimpleAudioVolume),
}

impl Channel {
    pub fn read(&self) -> Result<(u8, bool)> {
        // SAFETY: Each handle retains its COM interface until this call returns.
        let (level, muted) = unsafe {
            match &self.control {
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
