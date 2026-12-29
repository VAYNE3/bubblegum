//! macOS permission to control other apps: typing the text and the global shortcuts.
//!
//! macOS 27.3 replaced the Accessibility switch with "System & App Protection Override", a list
//! the user adds apps to, for all apps or only chosen ones. The old request shows nothing there
//! and `AXIsProcessTrusted` is true when a single app is allowed, so ask about all apps instead,
//! and always open the settings page: macOS drops repeated requests without saying so.

#[cfg(target_os = "macos")]
mod mac {
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSDictionary, NSNumber, NSString};
    use std::ffi::CStr;

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn AXIsProcessTrustedWithOptions(options: *const NSDictionary<NSString, AnyObject>) -> u8;
        static kAXTrustedCheckOptionPrompt: *const NSString;
    }

    /// A string constant that only newer systems have.
    fn constant(name: &CStr) -> Option<&'static NSString> {
        // SAFETY: the names passed in are CFStringRef constants (toll-free bridged to NSString),
        // which live as long as the process.
        unsafe {
            let symbol = libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) as *const *const NSString;
            symbol.as_ref().and_then(|s| s.as_ref())
        }
    }

    /// The option and value that ask about every app (macOS 27.3 and later).
    fn all_apps() -> Option<(&'static NSString, &'static NSString)> {
        Some((
            constant(c"kAXTrustedCheckOptionTargetBundleIdentifier")?,
            constant(c"kAXTrustedCheckTargetAllApplications")?,
        ))
    }

    pub fn is_list() -> bool {
        all_apps().is_some()
    }

    pub fn trusted(prompt: bool) -> bool {
        let prompt = NSNumber::new_bool(prompt);
        // SAFETY: a system constant, never null.
        let mut keys: Vec<&NSString> = vec![unsafe { &*kAXTrustedCheckOptionPrompt }];
        let mut values: Vec<&AnyObject> = vec![&prompt];
        if let Some((target, all)) = all_apps() {
            keys.push(target);
            values.push(all);
        }
        let options = NSDictionary::from_slices(&keys, &values);
        // SAFETY: NSDictionary is toll-free bridged to CFDictionary and outlives the call.
        unsafe { AXIsProcessTrustedWithOptions(&*options) != 0 }
    }
}

/// Whether Bubblegum may control every app. Always true off macOS.
#[tauri::command]
#[specta::specta]
pub async fn is_accessibility_allowed() -> bool {
    #[cfg(target_os = "macos")]
    return mac::trusted(false);
    #[cfg(not(target_os = "macos"))]
    true
}

/// Asks macOS for the permission and opens its settings page. Returns whether that page is a list
/// to add the app to (macOS 27.3 and later) rather than a switch to turn on.
#[tauri::command]
#[specta::specta]
pub async fn request_accessibility() -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    {
        // Also what puts Bubblegum among the apps the settings page offers.
        mac::trusted(true);
        let status = std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
            .status()
            .map_err(|e| format!("Failed to open the Accessibility settings: {e}"))?;
        if !status.success() {
            return Err(format!("Failed to open the Accessibility settings: {status}"));
        }
        Ok(mac::is_list())
    }
    #[cfg(not(target_os = "macos"))]
    Ok(false)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    /// Reads the constants and calls macOS; without them the check would crash or always say no.
    #[test]
    fn the_check_runs_and_agrees_with_the_system() {
        let version = std::process::Command::new("sw_vers")
            .arg("-productVersion")
            .output()
            .unwrap();
        let version = String::from_utf8(version.stdout).unwrap();
        let mut parts = version.trim().split('.').map(|p| p.parse::<u32>().unwrap());
        let version = (parts.next().unwrap(), parts.next().unwrap_or(0));
        assert_eq!(super::mac::is_list(), version >= (27, 3));
        super::mac::trusted(false);
    }
}
