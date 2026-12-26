//! Keep this PC reachable: a sleeping PC leaves the private network.

/// While this exists, Windows does not go to sleep by itself. The screen may
/// still turn off. Windows ends it too if the program stops in any way.
#[derive(Debug)]
pub struct Awake {
    #[cfg(windows)]
    _request: windows::core::Owned<windows::Win32::Foundation::HANDLE>,
}

impl Awake {
    #[cfg(windows)]
    pub fn hold() -> Result<Self, String> {
        use windows::core::{w, Owned, PWSTR};
        use windows::Win32::System::Power::{PowerCreateRequest, PowerRequestSystemRequired, PowerSetRequest};
        use windows::Win32::System::SystemServices::POWER_REQUEST_CONTEXT_VERSION;
        use windows::Win32::System::Threading::{
            POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0,
        };
        let why = REASON_CONTEXT {
            Version: POWER_REQUEST_CONTEXT_VERSION,
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: REASON_CONTEXT_0 {
                // Windows only reads it, and copies it.
                SimpleReasonString: PWSTR(w!("Hesper keeps this PC reachable").as_ptr().cast_mut()),
            },
        };
        // SAFETY: the text is static, and `Owned` closes the handle once.
        unsafe {
            let request = Owned::new(PowerCreateRequest(&why).map_err(|e| e.to_string())?);
            PowerSetRequest(*request, PowerRequestSystemRequired).map_err(|e| e.to_string())?;
            Ok(Self { _request: request })
        }
    }
}
