//! Which screens are on, and the virtual one that a closed laptop can stream.
//!
//! The virtual screen comes from Virtual Display Driver (MIT). It is always
//! plugged in. Windows uses it by itself when it is the only one. While a real
//! screen is on it would only be a place where windows get lost.

use crate::windows_pc::text;
use windows::Win32::Devices::Display::{
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig, SetDisplayConfig,
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_MODE_INFO,
    DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
    DISPLAYCONFIG_TARGET_DEVICE_NAME, QDC_ALL_PATHS, QDC_ONLY_ACTIVE_PATHS, QUERY_DISPLAY_CONFIG_FLAGS,
    SDC_ALLOW_CHANGES, SDC_APPLY, SDC_SAVE_TO_DATABASE, SDC_TOPOLOGY_EXTEND, SDC_USE_SUPPLIED_DISPLAY_CONFIG,
    SET_DISPLAY_CONFIG_FLAGS,
};
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Real,
    Virtual,
    /// With the lid closed, Windows lists a screen without a device behind it.
    /// Nothing can be captured from it.
    Placeholder,
}

impl Kind {
    /// From the address of the monitor. The driver's screen says that its
    /// maker is "MTT" and its product number 1337.
    fn of(device: &str) -> Self {
        if device.is_empty() {
            Self::Placeholder
        } else if device.to_ascii_uppercase().contains("DISPLAY#MTT1337#") {
            Self::Virtual
        } else {
            Self::Real
        }
    }
}

/// Screens that are on: the name that Windows gives them, such as
/// `\\.\DISPLAY1`, and their kind. Windows may refuse to say, for example
/// while another person is signed in. That does not mean that none is on.
pub fn active() -> Result<Vec<(String, Kind)>, String> {
    let (paths, _) = ask(QDC_ONLY_ACTIVE_PATHS)?;
    Ok(paths.iter().map(|p| (name(p), kind(p))).collect())
}

/// Whether the virtual screen is there, on or off.
pub fn has_virtual() -> bool {
    let (paths, _) = ask(QDC_ALL_PATHS).unwrap_or_default();
    paths
        .iter()
        .any(|p| p.targetInfo.targetAvailable.as_bool() && kind(p) == Kind::Virtual)
}

/// Turn the virtual screen off because a real one is on. Windows remembers it
/// for the next time with the same screens.
pub fn rest_virtual() -> Result<(), String> {
    let (paths, mut modes) = ask(QDC_ONLY_ACTIVE_PATHS)?;
    let kinds: Vec<_> = paths.iter().map(kind).collect();
    if !kinds.contains(&Kind::Real) || !kinds.contains(&Kind::Virtual) {
        return Ok(());
    }
    let left: Vec<_> = paths
        .into_iter()
        .zip(kinds)
        .filter(|(_, kind)| *kind != Kind::Virtual)
        .map(|(path, _)| path)
        .collect();
    main_screen_at_zero(&left, &mut modes);
    set(
        Some((&left, &modes)),
        SDC_APPLY | SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_SAVE_TO_DATABASE | SDC_ALLOW_CHANGES,
    )
}

/// Turn on every screen that is plugged in. For when Windows did not take the
/// virtual one by itself.
pub fn use_all() -> Result<(), String> {
    set(None, SDC_APPLY | SDC_TOPOLOGY_EXTEND)
}

/// One screen must be at (0, 0). If the virtual one was, move the others.
fn main_screen_at_zero(paths: &[DISPLAYCONFIG_PATH_INFO], modes: &mut [DISPLAYCONFIG_MODE_INFO]) {
    // SAFETY: Windows filled these with plain numbers, and the type says which
    // part of the union is used.
    let places: Vec<usize> = paths
        .iter()
        .map(|p| unsafe { p.sourceInfo.Anonymous.modeInfoIdx } as usize)
        .filter(|i| {
            modes
                .get(*i)
                .is_some_and(|m| m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE)
        })
        .collect();
    let at = |modes: &[DISPLAYCONFIG_MODE_INFO], i: usize| unsafe { modes[i].Anonymous.sourceMode.position };
    let Some(first) = places.first().map(|i| at(modes, *i)) else {
        return;
    };
    if places.iter().any(|i| (at(modes, *i).x, at(modes, *i).y) == (0, 0)) {
        return;
    }
    let mut moved = Vec::new();
    for i in places {
        // Two paths can show the same source: a copy of the picture.
        if !moved.contains(&i) {
            moved.push(i);
            // SAFETY: as above.
            let place = unsafe { &mut modes[i].Anonymous.sourceMode.position };
            place.x -= first.x;
            place.y -= first.y;
        }
    }
}

fn set(
    wanted: Option<(&[DISPLAYCONFIG_PATH_INFO], &[DISPLAYCONFIG_MODE_INFO])>,
    flags: SET_DISPLAY_CONFIG_FLAGS,
) -> Result<(), String> {
    // SAFETY: both lists live until the call returns.
    let result = unsafe { SetDisplayConfig(wanted.map(|w| w.0), wanted.map(|w| w.1), flags) };
    if result == 0 {
        Ok(())
    } else {
        Err(format!("Windows did not change the screens (code {result})."))
    }
}

type Screens = (Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>);

fn ask(which: QUERY_DISPLAY_CONFIG_FLAGS) -> Result<Screens, String> {
    // The number can change between the two questions.
    for _ in 0..4 {
        let (mut paths, mut modes) = (0, 0);
        // SAFETY: both counts are valid for writing.
        let result = unsafe { GetDisplayConfigBufferSizes(which, &mut paths, &mut modes) };
        if result != ERROR_SUCCESS {
            return Err(format!("Windows did not list the screens (code {}).", result.0));
        }
        let mut path_list = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
        let mut mode_list = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
        // SAFETY: the counts are the lengths of the two lists.
        let result = unsafe {
            QueryDisplayConfig(
                which,
                &mut paths,
                path_list.as_mut_ptr(),
                &mut modes,
                mode_list.as_mut_ptr(),
                None,
            )
        };
        if result == ERROR_INSUFFICIENT_BUFFER {
            continue;
        }
        if result != ERROR_SUCCESS {
            return Err(format!("Windows did not list the screens (code {}).", result.0));
        }
        path_list.truncate(paths as usize);
        mode_list.truncate(modes as usize);
        return Ok((path_list, mode_list));
    }
    Err("The screens keep changing.".into())
}

fn kind(path: &DISPLAYCONFIG_PATH_INFO) -> Kind {
    let mut about = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
    about.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
    about.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
    about.header.adapterId = path.targetInfo.adapterId;
    about.header.id = path.targetInfo.id;
    // SAFETY: the header is the first field and says the full size.
    if unsafe { DisplayConfigGetDeviceInfo(&mut about.header) } != 0 {
        return Kind::Placeholder;
    }
    Kind::of(&text(&about.monitorDevicePath))
}

fn name(path: &DISPLAYCONFIG_PATH_INFO) -> String {
    let mut about = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
    about.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
    about.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
    about.header.adapterId = path.sourceInfo.adapterId;
    about.header.id = path.sourceInfo.id;
    // SAFETY: the header is the first field and says the full size.
    match unsafe { DisplayConfigGetDeviceInfo(&mut about.header) } {
        0 => text(&about.viewGdiDeviceName),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_virtual_screen_is_recognised() {
        let end = "5&1a2b&0&UID256#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";
        assert_eq!(Kind::of(&format!(r"\\?\DISPLAY#MTT1337#{end}")), Kind::Virtual);
        assert_eq!(Kind::of(&format!(r"\\?\DISPLAY#BOE0B7E#{end}")), Kind::Real);
        assert_eq!(Kind::of(""), Kind::Placeholder);
    }

    /// Paths and modes as Windows gives them, one mode for each place.
    fn desk(places: &[(i32, i32)]) -> Screens {
        let mut out = Screens::default();
        for (i, (x, y)) in places.iter().enumerate() {
            let mut path = DISPLAYCONFIG_PATH_INFO::default();
            path.sourceInfo.Anonymous.modeInfoIdx = i as u32;
            let mut mode = DISPLAYCONFIG_MODE_INFO {
                infoType: DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE,
                ..Default::default()
            };
            mode.Anonymous.sourceMode.position.x = *x;
            mode.Anonymous.sourceMode.position.y = *y;
            out.0.push(path);
            out.1.push(mode);
        }
        out
    }

    fn places(modes: &[DISPLAYCONFIG_MODE_INFO]) -> Vec<(i32, i32)> {
        // SAFETY: `desk` wrote this part.
        let place = |m: &DISPLAYCONFIG_MODE_INFO| unsafe { m.Anonymous.sourceMode.position };
        modes.iter().map(|m| (place(m).x, place(m).y)).collect()
    }

    #[test]
    fn a_main_screen_is_left_after_the_virtual_one_goes() {
        // The virtual one was the main screen, left of the two others.
        let (paths, mut modes) = desk(&[(0, 0), (1920, 0), (4480, -200)]);
        main_screen_at_zero(&paths[1..], &mut modes);
        assert_eq!(places(&modes)[1..], [(0, 0), (2560, -200)]);
        // It was not: nothing moves.
        let (paths, mut modes) = desk(&[(0, 0), (1920, 0), (-2560, 0)]);
        main_screen_at_zero(&[paths[0], paths[2]], &mut modes);
        assert_eq!(places(&modes), [(0, 0), (1920, 0), (-2560, 0)]);
        // Two screens with the same picture move once.
        let (mut paths, mut modes) = desk(&[(0, 0), (1920, 0)]);
        paths[0] = paths[1];
        main_screen_at_zero(&paths, &mut modes);
        assert_eq!(places(&modes)[1], (0, 0));
    }

    #[test]
    fn looking_changes_nothing_and_works() {
        let on = active().unwrap_or_default();
        assert!(on
            .iter()
            .all(|(name, kind)| *kind == Kind::Placeholder || name.starts_with(r"\\.\DISPLAY")));
        let _ = has_virtual();
    }
}
