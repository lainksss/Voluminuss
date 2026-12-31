use super::*;
use windows_core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, PCWSTR, interface};

// Undocumented Windows 11 policy interface. Reserve ten pointer-sized slots
// before SetDefaultEndpoint. Never invoke the reserved methods.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn slot0(&self) -> HRESULT;
    fn slot1(&self) -> HRESULT;
    fn slot2(&self) -> HRESULT;
    fn slot3(&self) -> HRESULT;
    fn slot4(&self) -> HRESULT;
    fn slot5(&self) -> HRESULT;
    fn slot6(&self) -> HRESULT;
    fn slot7(&self) -> HRESULT;
    fn slot8(&self) -> HRESULT;
    fn slot9(&self) -> HRESULT;
    fn set_default(&self, id: PCWSTR, role: ERole) -> HRESULT;
}
const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

fn devices() -> Result<IMMDeviceEnumerator> {
    // SAFETY: Called from the initialized audio thread.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

pub fn list() -> Result<Vec<(String, String, bool)>> {
    let devices = devices()?;
    // SAFETY: Hold the collection for the entire snapshot and free each returned ID.
    unsafe {
        let active = devices
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .and_then(|d| d.GetId())
            .map(|s| take_string(s))
            .unwrap_or_default();
        let endpoints = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut items = Vec::new();
        for i in 0..endpoints.GetCount()? {
            let device = endpoints.Item(i)?;
            let id = take_string(device.GetId()?);
            if !id.is_empty() {
                items.push((name(&device)?, id.clone(), id == active));
            }
        }
        Ok(items)
    }
}

pub fn select(id: &str) -> Result<()> {
    let devices = devices()?;
    let text = windows_core::HSTRING::from(id);
    // SAFETY: The endpoint ID comes from the current Windows enumeration. The
    // HSTRING remains live for both calls. Leave communications routing alone.
    unsafe {
        let policy: IPolicyConfig = CoCreateInstance(&POLICY, None, CLSCTX_ALL)?;
        for role in [eConsole, eMultimedia] {
            policy.set_default(PCWSTR(text.as_ptr()), role).ok()?;
            let current = devices.GetDefaultAudioEndpoint(eRender, role)?;
            if take_string(current.GetId()?) != id {
                return Err(windows::Win32::Foundation::E_FAIL.into());
            }
        }
    }
    Ok(())
}
