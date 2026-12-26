//! Installing the driver of the virtual screen. This needs an administrator.
//! The installer script has downloaded and checked the files before.

use crate::{folders, windows_pc, Graphics, Maker};
use std::path::{Path, PathBuf};
use windows::core::{w, BOOL, GUID, HSTRING, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiCallClassInstaller, SetupDiCreateDeviceInfoList, SetupDiCreateDeviceInfoW, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDeviceInfo, SetupDiGetClassDevsW, SetupDiGetDeviceRegistryPropertyW, SetupDiSetDeviceRegistryPropertyW,
    UpdateDriverForPlugAndPlayDevicesW, DICD_GENERATE_ID, DIF_REGISTERDEVICE, DIF_REMOVE, HDEVINFO, INSTALLFLAG_FORCE,
    SETUP_DI_GET_CLASS_DEVS_FLAGS, SPDRP_HARDWAREID, SP_DEVINFO_DATA,
};
use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegSetKeyValueW, HKEY_LOCAL_MACHINE, REG_SZ};

const HARDWARE: &str = r"Root\MttVDD";
/// Where the driver reads which folder has its settings.
const KEY: PCWSTR = w!(r"SOFTWARE\MikeTheTech\VirtualDisplayDriver");
const PLACE: PCWSTR = w!("VDDPATH");
const DISPLAY: GUID = GUID::from_u128(0x4d36e968_e325_11ce_bfc1_08002be10318);

/// Sizes that people stream in, for desks, laptops and tablets.
const SIZES: [(u32, u32); 8] = [
    (1920, 1080),
    (1280, 720),
    (1280, 800),
    (1920, 1200),
    (2560, 1440),
    (2560, 1600),
    (2880, 1800),
    (3840, 2160),
];

/// The fastest chip draws the virtual screen. Then it also encodes the stream.
pub fn best_chip(chips: &[Graphics]) -> Option<&Graphics> {
    chips
        .iter()
        .filter(|g| !g.encodes.is_empty())
        .max_by_key(|g| (g.maker == Maker::Nvidia, g.memory_mb))
}

/// The driver's own settings file.
pub fn settings(chip: Option<&str>) -> String {
    let chip = chip.unwrap_or("default");
    let chip = chip.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let sizes: String = SIZES
        .iter()
        .map(|(w, h)| {
            format!(
                "    <resolution><width>{w}</width><height>{h}</height><refresh_rate>60</refresh_rate></resolution>\n"
            )
        })
        .collect();
    format!(
        "<?xml version='1.0' encoding='utf-8'?>
<!-- Written by EOSIA Hesper for Virtual Display Driver. -->
<vdd_settings>
  <monitors><count>1</count></monitors>
  <gpu><friendlyname>{chip}</friendlyname></gpu>
  <global><g_refresh_rate>120</g_refresh_rate></global>
  <resolutions>
{sizes}  </resolutions>
  <logging><SendLogsThroughPipe>false</SendLogsThroughPipe><logging>false</logging><debuglogging>false</debuglogging></logging>
  <cursor><HardwareCursor>true</HardwareCursor><CursorMaxX>128</CursorMaxX><CursorMaxY>128</CursorMaxY><AlphaCursorSupport>true</AlphaCursorSupport></cursor>
  <iddcx><D3D12SwapChain>true</D3D12SwapChain></iddcx>
</vdd_settings>
"
    )
}

/// Not the driver's usual `C:\VirtualDisplayDriver`: every account may make a
/// folder there, and so own it before an administrator writes in it.
fn home() -> Result<PathBuf, String> {
    let programs = folders::programs().ok_or("Windows did not say where programs are.")?;
    Ok(programs.join("EOSIA").join("Virtual Screen"))
}

/// Whether the driver uses the settings from Hesper, and not somebody's own.
pub fn uses_our_settings() -> bool {
    let place = windows_pc::registry(KEY, PLACE);
    home().is_ok_and(|home| place.is_some_and(|p| home == Path::new(&p)))
}

pub fn write_settings(chip: Option<&str>) -> Result<(), String> {
    let home = home()?;
    std::fs::create_dir_all(&home)
        .and_then(|()| std::fs::write(home.join("vdd_settings.xml"), settings(chip)))
        .map_err(|e| format!("The settings of the virtual screen could not be written: {e}"))?;
    let place = HSTRING::from(home.as_path());
    let bytes = (place.len() + 1) * 2;
    // SAFETY: the text has a zero after its end, which is counted too.
    unsafe {
        RegSetKeyValueW(
            HKEY_LOCAL_MACHINE,
            KEY,
            PLACE,
            REG_SZ.0,
            Some(place.as_ptr().cast()),
            bytes as u32,
        )
    }
    .ok()
    .map_err(|e| format!("The driver could not be told where its settings are: {}", e.message()))
}

pub fn remove_settings() {
    if !uses_our_settings() {
        return;
    }
    // SAFETY: both texts are constants.
    let _ = unsafe { RegDeleteKeyValueW(HKEY_LOCAL_MACHINE, KEY, PLACE) };
    if let Ok(home) = home() {
        let _ = std::fs::remove_dir_all(home);
    }
}

pub fn is_installed() -> Result<bool, String> {
    Ok(!installed()?.1.is_empty())
}

struct Devices(HDEVINFO);

impl Drop for Devices {
    fn drop(&mut self) {
        // SAFETY: the list is ours and is closed once.
        let _ = unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}

fn empty() -> SP_DEVINFO_DATA {
    SP_DEVINFO_DATA {
        cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
        ..Default::default()
    }
}

/// The virtual screens that are installed, also while they are off.
fn installed() -> Result<(Devices, Vec<SP_DEVINFO_DATA>), String> {
    let mut found = Vec::new();
    // SAFETY: every structure says its size, and the list lives as long as it is used.
    unsafe {
        let list = SetupDiGetClassDevsW(Some(&DISPLAY), None, None, SETUP_DI_GET_CLASS_DEVS_FLAGS(0));
        let list = Devices(list.map_err(|e| e.to_string())?);
        for i in 0.. {
            let mut device = empty();
            if SetupDiEnumDeviceInfo(list.0, i, &mut device).is_err() {
                break;
            }
            let mut buffer = [0u8; 1024];
            let known =
                SetupDiGetDeviceRegistryPropertyW(list.0, &device, SPDRP_HARDWAREID, None, Some(&mut buffer), None);
            if known.is_ok() && is_ours(&buffer) {
                found.push(device);
            }
        }
        Ok((list, found))
    }
}

/// Several texts, each with a zero at its end.
fn is_ours(ids: &[u8]) -> bool {
    let wide: Vec<u16> = ids.as_chunks().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
    wide.split(|c| *c == 0)
        .any(|id| String::from_utf16_lossy(id).eq_ignore_ascii_case(HARDWARE))
}

fn ids() -> Vec<u8> {
    HARDWARE
        .encode_utf16()
        .chain([0, 0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// Add the virtual screen, or give an installed one this driver. `true` when
/// Windows needs a restart.
pub fn install(driver: &Path) -> Result<bool, String> {
    if !driver.is_file() {
        return Err(format!("{} is missing.", driver.display()));
    }
    let (_, already) = installed()?;
    if already.is_empty() {
        add()?;
    }
    let mut restart = BOOL(0);
    // SAFETY: the texts live until the call returns.
    let done = unsafe {
        UpdateDriverForPlugAndPlayDevicesW(
            None,
            &HSTRING::from(HARDWARE),
            &HSTRING::from(driver),
            INSTALLFLAG_FORCE,
            Some(&mut restart),
        )
    };
    if let Err(e) = done {
        // Don't leave a device without a driver behind.
        if already.is_empty() {
            let _ = remove();
        }
        return Err(format!("Windows did not install the virtual screen: {}", e.message()));
    }
    Ok(restart.as_bool())
}

fn add() -> Result<(), String> {
    let failed = |e: windows::core::Error| format!("The virtual screen could not be added: {}", e.message());
    // SAFETY: every structure says its size, and the list lives as long as it is used.
    unsafe {
        let list = Devices(SetupDiCreateDeviceInfoList(Some(&DISPLAY), None).map_err(failed)?);
        let mut device = empty();
        SetupDiCreateDeviceInfoW(
            list.0,
            w!("Display"),
            &DISPLAY,
            None,
            None,
            DICD_GENERATE_ID,
            Some(&mut device),
        )
        .map_err(failed)?;
        SetupDiSetDeviceRegistryPropertyW(list.0, &mut device, SPDRP_HARDWAREID, Some(&ids())).map_err(failed)?;
        SetupDiCallClassInstaller(DIF_REGISTERDEVICE, list.0, Some(&device)).map_err(failed)
    }
}

pub fn remove() -> Result<(), String> {
    let (list, devices) = installed()?;
    for device in devices {
        // SAFETY: the device is from this list.
        unsafe { SetupDiCallClassInstaller(DIF_REMOVE, list.0, Some(&device)) }
            .map_err(|e| format!("The virtual screen could not be removed: {}", e.message()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chip(name: &str, maker: Maker, memory_mb: u64, encodes: Vec<&'static str>) -> Graphics {
        Graphics {
            name: name.into(),
            maker,
            memory_mb,
            drives_screen: false,
            encodes,
        }
    }

    #[test]
    fn the_fast_chip_draws_the_virtual_screen() {
        let intel = chip("UHD", Maker::Intel, 128, vec!["HEVC"]);
        let nvidia = chip("RTX", Maker::Nvidia, 8_000, vec!["AV1"]);
        let old = chip("GT", Maker::Nvidia, 2_000, vec![]);
        assert_eq!(best_chip(&[intel.clone(), nvidia]).unwrap().name, "RTX");
        assert_eq!(best_chip(&[old.clone(), intel]).unwrap().name, "UHD");
        assert_eq!(best_chip(&[old]), None);
    }

    #[test]
    fn the_settings_file_is_complete_and_safe() {
        let text = settings(Some("A <b> & c"));
        assert!(text.contains("<friendlyname>A &lt;b&gt; &amp; c</friendlyname>"));
        assert!(settings(None).contains("<friendlyname>default</friendlyname>"));
        assert_eq!(text.matches("<refresh_rate>60</refresh_rate>").count(), SIZES.len());
        // The driver takes the last "count" that it finds.
        assert_eq!(text.matches("<count>").count(), 1);
    }

    #[test]
    fn only_our_device_is_touched() {
        assert!(is_ours(&ids()));
        let other: Vec<u8> = "PCI\\VEN_10DE\0\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert!(!is_ours(&other));
        // Reading the real list works without an administrator.
        is_installed().unwrap();
        assert!(!uses_our_settings() || home().unwrap().is_dir());
        assert!(install(Path::new(r"C:\no\such.inf")).unwrap_err().contains("missing"));
    }
}
