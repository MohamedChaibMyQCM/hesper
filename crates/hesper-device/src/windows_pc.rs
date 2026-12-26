use super::screens::Kind;
use super::{Graphics, Maker, Pc, Screen, Service};
use windows::core::{w, Interface, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_SERVICE_DOES_NOT_EXIST, ERROR_SUCCESS};
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::{D3D12CreateDevice, ID3D12Device};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
use windows::Win32::Media::MediaFoundation::{
    ID3D12VideoDevice, D3D12_FEATURE_DATA_VIDEO_ENCODER_CODEC, D3D12_FEATURE_VIDEO_ENCODER_CODEC,
    D3D12_VIDEO_ENCODER_CODEC_AV1, D3D12_VIDEO_ENCODER_CODEC_H264, D3D12_VIDEO_ENCODER_CODEC_HEVC,
};
use windows::Win32::System::Power::{
    GetPwrCapabilities, GetSystemPowerStatus, PowerGetActiveScheme, PowerReadACValueIndex, SYSTEM_POWER_CAPABILITIES,
    SYSTEM_POWER_STATUS,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS,
    SERVICE_RUNNING, SERVICE_STATUS,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::SystemServices::{
    GUID_LIDCLOSE_ACTION, GUID_SLEEP_SUBGROUP, GUID_STANDBY_TIMEOUT, GUID_SYSTEM_BUTTON_SUBGROUP,
};

const CPU: PCWSTR = w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0");
const WINDOWS: PCWSTR = w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");

pub fn look() -> Pc {
    let (mut graphics, mut screens) = graphics_and_screens().unwrap_or_default();
    // Windows also lists a placeholder when no screen is on.
    if let Ok(on) = super::screens::active() {
        screens.retain_mut(|s| {
            let kind = on.iter().find(|(name, _)| *name == s.name).map(|(_, kind)| *kind);
            s.is_virtual = kind == Some(Kind::Virtual);
            matches!(kind, Some(Kind::Real | Kind::Virtual))
        });
    }
    for g in &mut graphics {
        g.drives_screen = screens.iter().any(|s| s.graphics == g.name);
    }
    Pc {
        processor: registry(CPU, w!("ProcessorNameString")).unwrap_or_else(|| "Unknown".into()),
        memory_gb: memory_gb(),
        windows_build: registry(WINDOWS, w!("CurrentBuildNumber"))
            .and_then(|b| b.parse().ok())
            .unwrap_or(0),
        graphics,
        screens,
        virtual_screen: super::screens::has_virtual(),
        lid_sleeps: lid_sleeps(),
        sleep_minutes: sleep_minutes(),
        on_battery: on_battery(),
        engine: service("SunshineService"),
        private_network: service("Tailscale"),
    }
}

pub(crate) fn text(wide: &[u16]) -> String {
    let end = wide.iter().position(|c| *c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end]).trim().to_owned()
}

fn graphics_and_screens() -> windows::core::Result<(Vec<Graphics>, Vec<Screen>)> {
    let (mut chips, mut screens) = (Vec::new(), Vec::new());
    // SAFETY: plain COM calls; every object is owned by its smart pointer.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        for i in 0.. {
            let Ok(adapter) = factory.EnumAdapters1(i) else { break };
            let about = adapter.GetDesc1()?;
            if about.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let name = text(&about.Description);
            for o in 0.. {
                let Ok(output) = adapter.EnumOutputs(o) else { break };
                let d = output.GetDesc()?;
                if !d.AttachedToDesktop.as_bool() {
                    continue;
                }
                let mut mode = DEVMODEW {
                    dmSize: size_of::<DEVMODEW>() as u16,
                    ..Default::default()
                };
                if EnumDisplaySettingsW(PCWSTR(d.DeviceName.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode).as_bool() {
                    screens.push(Screen {
                        width: mode.dmPelsWidth,
                        height: mode.dmPelsHeight,
                        hz: mode.dmDisplayFrequency,
                        graphics: name.clone(),
                        name: text(&d.DeviceName),
                        is_virtual: false,
                    });
                }
            }
            chips.push(Graphics {
                maker: Maker::from_id(about.VendorId),
                memory_mb: about.DedicatedVideoMemory as u64 / 1_048_576,
                drives_screen: false,
                encodes: encodes(&adapter),
                name,
            });
        }
    }
    Ok((chips, screens))
}

/// Ask the chip itself what it can encode. (Media Foundation only lists what the
/// driver installed: Intel's offers AV1 on chips that can't do it.)
fn encodes(adapter: &IDXGIAdapter1) -> Vec<&'static str> {
    let mut device: Option<ID3D12Device> = None;
    // SAFETY: plain COM calls; every object is owned by its smart pointer.
    let video = unsafe { D3D12CreateDevice(adapter, D3D_FEATURE_LEVEL_11_0, &mut device) }
        .ok()
        .and(device)
        .and_then(|d| d.cast::<ID3D12VideoDevice>().ok());
    let Some(video) = video else { return Vec::new() };
    let codecs = [
        ("AV1", D3D12_VIDEO_ENCODER_CODEC_AV1),
        ("HEVC", D3D12_VIDEO_ENCODER_CODEC_HEVC),
        ("H.264", D3D12_VIDEO_ENCODER_CODEC_H264),
    ];
    let can = |codec| {
        let mut ask = D3D12_FEATURE_DATA_VIDEO_ENCODER_CODEC {
            Codec: codec,
            ..Default::default()
        };
        let size = size_of_val(&ask) as u32;
        // SAFETY: `ask` is the structure this question needs, with its size.
        unsafe { video.CheckFeatureSupport(D3D12_FEATURE_VIDEO_ENCODER_CODEC, (&raw mut ask).cast(), size) }.is_ok()
            && ask.IsSupported.as_bool()
    };
    codecs
        .into_iter()
        .filter(|(_, codec)| can(*codec))
        .map(|(name, _)| name)
        .collect()
}

pub fn registry(key: PCWSTR, value: PCWSTR) -> Option<String> {
    let mut buffer = [0u16; 256];
    let mut size = size_of_val(&buffer) as u32;
    // SAFETY: `size` is the size of `buffer` in bytes; the API never writes more.
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key,
            value,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    result.is_ok().then(|| text(&buffer))
}

fn memory_gb() -> u64 {
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `m` is valid and says its own size.
    match unsafe { GlobalMemoryStatusEx(&mut m) } {
        // Windows keeps a little for itself; people know the size on the box.
        Ok(()) => (m.ullTotalPhys as f64 / 1_073_741_824.0).round() as u64,
        Err(_) => 0,
    }
}

pub fn on_battery() -> bool {
    let mut s = SYSTEM_POWER_STATUS::default();
    // SAFETY: `s` is valid for writing.
    unsafe { GetSystemPowerStatus(&mut s) }.is_ok() && s.ACLineStatus == 0
}

fn sleep_minutes() -> Option<u32> {
    setting(&GUID_SLEEP_SUBGROUP, &GUID_STANDBY_TIMEOUT).map(|seconds| seconds.div_ceil(60))
}

/// Whether closing the lid ends everything. `None` = no lid, or not known.
fn lid_sleeps() -> Option<bool> {
    let mut can = SYSTEM_POWER_CAPABILITIES::default();
    // SAFETY: `can` is valid for writing.
    let known = unsafe { GetPwrCapabilities(&mut can) };
    // 0 = do nothing. The rest is sleep, hibernate and shut down.
    let action = setting(&GUID_SYSTEM_BUTTON_SUBGROUP, &GUID_LIDCLOSE_ACTION);
    (known && can.LidPresent).then_some(action? != 0)
}

/// One of Windows' own power settings, for when the PC is plugged in.
pub(crate) fn setting(group: &GUID, which: &GUID) -> Option<u32> {
    let mut scheme = std::ptr::null_mut();
    let mut value = 0u32;
    // SAFETY: Windows allocates `scheme`; it is used once and then freed.
    unsafe {
        PowerGetActiveScheme(None, &mut scheme).ok().ok()?;
        let result = PowerReadACValueIndex(None, Some(scheme), Some(group), Some(which), &mut value);
        windows::Win32::Foundation::LocalFree(Some(windows::Win32::Foundation::HLOCAL(scheme.cast())));
        (result == ERROR_SUCCESS).then_some(value)
    }
}

fn service(name: &str) -> Service {
    // SAFETY: both handles are closed exactly once.
    unsafe {
        let Ok(manager) = OpenSCManagerW(None, None, SC_MANAGER_CONNECT) else {
            return Service::NotInstalled;
        };
        let found = match OpenServiceW(manager, &HSTRING::from(name), SERVICE_QUERY_STATUS) {
            Ok(service) => {
                let mut status = SERVICE_STATUS::default();
                let running =
                    QueryServiceStatus(service, &mut status).is_ok() && status.dwCurrentState == SERVICE_RUNNING;
                let _ = CloseServiceHandle(service);
                if running {
                    Service::Running
                } else {
                    Service::Stopped
                }
            }
            Err(e) if e.code() == ERROR_SERVICE_DOES_NOT_EXIST.to_hresult() => Service::NotInstalled,
            Err(_) => Service::Stopped,
        };
        let _ = CloseServiceHandle(manager);
        found
    }
}
