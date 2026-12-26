use super::{Graphics, Maker, Pc, Screen, Service};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::ERROR_SERVICE_DOES_NOT_EXIST;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
use windows::Win32::System::Power::{
    GetSystemPowerStatus, PowerGetActiveScheme, PowerReadACValueIndex, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS,
    SERVICE_RUNNING, SERVICE_STATUS,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::SystemServices::{GUID_SLEEP_SUBGROUP, GUID_STANDBY_TIMEOUT};

const CPU: PCWSTR = w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0");
const WINDOWS: PCWSTR = w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");

pub fn look() -> Pc {
    let (graphics, screens) = graphics_and_screens().unwrap_or_default();
    Pc {
        processor: registry(CPU, w!("ProcessorNameString")).unwrap_or_else(|| "Unknown".into()),
        memory_gb: memory_gb(),
        windows_build: registry(WINDOWS, w!("CurrentBuildNumber"))
            .and_then(|b| b.parse().ok())
            .unwrap_or(0),
        graphics,
        screens,
        sleep_minutes: sleep_minutes(),
        on_battery: on_battery(),
        engine: service("SunshineService"),
        private_network: service("Tailscale"),
    }
}

fn text(wide: &[u16]) -> String {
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
            let before = screens.len();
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
                    });
                }
            }
            chips.push(Graphics {
                maker: Maker::from_id(about.VendorId),
                memory_mb: about.DedicatedVideoMemory as u64 / 1_048_576,
                drives_screen: screens.len() > before,
                name,
            });
        }
    }
    Ok((chips, screens))
}

fn registry(key: PCWSTR, value: PCWSTR) -> Option<String> {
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

fn on_battery() -> bool {
    let mut s = SYSTEM_POWER_STATUS::default();
    // SAFETY: `s` is valid for writing.
    unsafe { GetSystemPowerStatus(&mut s) }.is_ok() && s.ACLineStatus == 0
}

fn sleep_minutes() -> Option<u32> {
    let mut scheme = std::ptr::null_mut();
    let mut seconds = 0u32;
    // SAFETY: Windows allocates `scheme`; it is used once and then freed.
    unsafe {
        PowerGetActiveScheme(None, &mut scheme).ok().ok()?;
        let result = PowerReadACValueIndex(
            None,
            Some(scheme),
            Some(&GUID_SLEEP_SUBGROUP),
            Some(&GUID_STANDBY_TIMEOUT),
            &mut seconds,
        );
        windows::Win32::Foundation::LocalFree(Some(windows::Win32::Foundation::HLOCAL(scheme.cast())));
        (result == windows::Win32::Foundation::ERROR_SUCCESS).then_some(seconds.div_ceil(60))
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
