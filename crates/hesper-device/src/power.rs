//! Sleep, wake-up and restarts.

use serde::Serialize;
use std::net::Ipv4Addr;
use windows::core::{Owned, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, SetLastError, ERROR_BUFFER_OVERFLOW, ERROR_NOT_SUPPORTED, ERROR_SUCCESS, FILETIME, HANDLE,
    SYSTEMTIME, WIN32_ERROR,
};
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
    IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211, IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
use windows::Win32::System::Power::{
    DevicePowerClose, DevicePowerEnumDevices, DevicePowerOpen, DEVICEPOWER_FILTER_DEVICES_PRESENT,
    DEVICEPOWER_FILTER_WAKEENABLED,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::SystemServices::{GUID_ALLOW_RTC_WAKE, GUID_SLEEP_SUBGROUP};
use windows::Win32::System::Threading::{CreateWaitableTimerW, SetWaitableTimer};
use windows::Win32::System::Time::{
    FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime, TzSpecificLocalTimeToSystemTime,
};
use windows::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime;

const A_DAY: u64 = 24 * 3600;
/// Between 1601, where Windows starts to count, and 1970.
const TO_1970: u64 = 11_644_473_600;

/// Wakes the PC from sleep at a time. Ends with the program.
pub struct Alarm {
    timer: Owned<HANDLE>,
    at: Option<u64>,
}

impl Alarm {
    pub fn new() -> Result<Self, String> {
        // SAFETY: `Owned` closes the handle once.
        let timer = unsafe { Owned::new(CreateWaitableTimerW(None, true, PCWSTR::null()).map_err(|e| e.to_string())?) };
        Ok(Self { timer, at: None })
    }

    /// `at` in seconds since 1970. An error when this PC can't do it.
    pub fn set(&mut self, at: Option<u64>) -> Result<(), String> {
        if at == self.at {
            return Ok(());
        }
        // One without a time is set to the far future and may not wake.
        let far = u64::from(u32::MAX);
        let due = ((at.unwrap_or(far) + TO_1970) * 10_000_000) as i64;
        // SAFETY: the timer is ours, and `due` lives until the call returns.
        let result = unsafe {
            SetLastError(WIN32_ERROR(0));
            SetWaitableTimer(*self.timer, &due, 0, None, None, at.is_some())
                .map(|()| GetLastError())
                .map_err(|e| e.to_string())?
        };
        self.at = at;
        if result == ERROR_NOT_SUPPORTED {
            return Err("This PC can't wake itself up.".into());
        }
        Ok(())
    }
}

fn to_file_time(at: u64) -> FILETIME {
    let ticks = (at + TO_1970) * 10_000_000;
    FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    }
}

fn local(at: u64) -> Option<SYSTEMTIME> {
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: all of them live until the calls return.
    unsafe {
        FileTimeToSystemTime(&to_file_time(at), &mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).ok()?;
    }
    Some(local)
}

/// Minutes since midnight on the clock of this PC.
pub fn minute_of_day(at: u64) -> Option<u16> {
    local(at).map(|t| t.wHour * 60 + t.wMinute)
}

/// The next time after `now` when the clock shows this minute of the day.
pub fn next_time(minute: u16, now: u64) -> Option<u64> {
    // Today, tomorrow, and one more, for the days when the clock is changed.
    (0..3).find_map(|day| {
        let mut wanted = local(now + day * A_DAY)?;
        (wanted.wHour, wanted.wMinute) = (minute / 60, minute % 60);
        (wanted.wSecond, wanted.wMilliseconds) = (0, 0);
        let (mut utc, mut file) = (SYSTEMTIME::default(), FILETIME::default());
        // SAFETY: all of them live until the calls return.
        unsafe {
            TzSpecificLocalTimeToSystemTime(None, &wanted, &mut utc).ok()?;
            SystemTimeToFileTime(&utc, &mut file).ok()?;
        }
        let ticks = u64::from(file.dwHighDateTime) << 32 | u64::from(file.dwLowDateTime);
        (ticks / 10_000_000).checked_sub(TO_1970).filter(|at| *at > now)
    })
}

/// Whether Windows lets programs wake this PC while it is plugged in.
/// `None` = not known.
pub fn may_wake_itself() -> Option<bool> {
    // 0 = no, 1 = yes, 2 = only Windows itself, for updates.
    super::windows_pc::setting(&GUID_SLEEP_SUBGROUP, &GUID_ALLOW_RTC_WAKE).map(|v| v == 1)
}

/// Seconds since Windows started, with the time asleep.
pub fn since_start() -> u64 {
    // SAFETY: no conditions.
    unsafe { GetTickCount64() / 1000 }
}

/// Seconds that this PC slept since Windows started.
pub fn slept() -> u64 {
    let mut awake = 0u64;
    // SAFETY: `awake` is valid for writing.
    let known = unsafe { QueryUnbiasedInterruptTime(&mut awake) }.as_bool();
    if known {
        since_start().saturating_sub(awake / 10_000_000)
    } else {
        0
    }
}

/// A network card, for waking this PC from another device at home.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Card {
    pub name: String,
    pub wired: bool,
    /// For example "AA-BB-CC-DD-EE-FF".
    pub mac: String,
    pub address: Option<Ipv4Addr>,
    /// Windows lets this card wake the PC.
    pub may_wake: bool,
}

/// The real network cards of this PC.
pub fn cards() -> Vec<Card> {
    let armed = devices_that_may_wake();
    // SAFETY: the size is that of the buffer, `u64` keeps it aligned, and all
    // pointers in it point into it. It lives until the end of this function.
    unsafe {
        let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        let mut size = 16 * 1024u32;
        let mut buffer = Vec::<u64>::new();
        for _ in 0..4 {
            buffer.resize(size as usize / 8 + 1, 0);
            size = buffer.len() as u32 * 8;
            let first = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
            let result = GetAdaptersAddresses(u32::from(AF_INET.0), flags, None, Some(first), &mut size);
            if result == ERROR_BUFFER_OVERFLOW.0 {
                continue;
            }
            if result != ERROR_SUCCESS.0 {
                break;
            }
            let mut cards = Vec::new();
            let mut next = first.cast_const();
            while let Some(a) = next.as_ref() {
                next = a.Next;
                let wired = a.IfType == IF_TYPE_ETHERNET_CSMACD;
                if !(wired || a.IfType == IF_TYPE_IEEE80211) || a.PhysicalAddressLength != 6 {
                    continue;
                }
                let name = a.Description.to_string().unwrap_or_default();
                let address = a.FirstUnicastAddress.as_ref().and_then(|u| {
                    let socket = u.Address.lpSockaddr.cast::<SOCKADDR_IN>().as_ref()?;
                    (socket.sin_family == AF_INET).then(|| Ipv4Addr::from(socket.sin_addr.S_un.S_addr.to_ne_bytes()))
                });
                cards.push(Card {
                    may_wake: armed.contains(&name),
                    wired,
                    mac: a.PhysicalAddress[..6]
                        .iter()
                        .map(|b| format!("{b:02X}"))
                        .collect::<Vec<_>>()
                        .join("-"),
                    address,
                    name,
                });
            }
            return cards;
        }
    }
    Vec::new()
}

/// By the names that Windows shows. The same as `powercfg /devicequery wake_armed`.
fn devices_that_may_wake() -> Vec<String> {
    let mut found = Vec::new();
    // SAFETY: the size is given in bytes, and nothing longer is written.
    unsafe {
        if !DevicePowerOpen(None) {
            return found;
        }
        for i in 0..256 {
            let mut name = [0u16; 512];
            let mut size = size_of_val(&name) as u32;
            let asked = DEVICEPOWER_FILTER_DEVICES_PRESENT | DEVICEPOWER_FILTER_WAKEENABLED;
            if !DevicePowerEnumDevices(i, asked, 0, Some(name.as_mut_ptr().cast()), &mut size) {
                break;
            }
            found.push(super::windows_pc::text(&name));
        }
        let _ = DevicePowerClose();
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> u64 {
        std::time::UNIX_EPOCH.elapsed().unwrap().as_secs()
    }

    #[test]
    fn the_next_time_is_right_all_year() {
        // Every 5 hours for a year, so also where the clock changes.
        for hour in 0..365 * 24 / 5 {
            let now = 1_767_225_600 + hour * 5 * 3600;
            for minute in [0, 1, 8 * 60, 23 * 60 + 59] {
                let next = next_time(minute, now).unwrap();
                assert!(next > now && next <= now + A_DAY + 2 * 3600, "{now} {minute}");
                assert_eq!(next % 60, 0);
                let shown = minute_of_day(next).unwrap();
                // A time that is skipped when the clock changes comes an hour later.
                assert!(shown == minute || shown == minute + 60, "{now} {minute} {shown}");
            }
        }
    }

    #[test]
    fn windows_takes_the_alarm() {
        let mut alarm = Alarm::new().unwrap();
        // The one in the real past or near future would not disturb anybody
        // either, but this one is taken back before it is due.
        // A virtual PC, like the one that tests Hesper on GitHub, can't wake up.
        if let Err(why) = alarm.set(Some(now() + 3600)) {
            assert_eq!(why, "This PC can't wake itself up.");
        }
        alarm.set(None).unwrap();
        assert_eq!(alarm.at, None);
    }

    #[test]
    fn sleep_is_shorter_than_the_time_since_the_start() {
        assert!(since_start() > 0 && slept() <= since_start());
    }

    #[test]
    fn cards_have_addresses_that_can_be_used() {
        for card in cards() {
            assert_eq!(card.mac.len(), 17, "{card:?}");
            assert!(!card.name.is_empty());
        }
    }
}
