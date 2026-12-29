//! Opening SUL a second time shows the window that is already open (D-203).
//!
//! Two copies of SUL with the same data folder would write the same library, builds and settings, and the last one to save would
//! undo the other. So the first SUL makes a named Windows event, a small bell that exists for as long as a program holds it. A
//! second SUL finds the bell, rings it and stops before it opens anything; the first hears it and comes to the front. Windows
//! removes the bell when SUL ends in any way, a crash included, so nothing can be left locked.
//!
//! Tauri's own add-on for this (`tauri-plugin-single-instance` 2.4.5) was tried first. It turns on a networking library inside
//! SUL, which the network guard refuses.

#[cfg(any(windows, test))]
use std::path::Path;

/// The bell's name for one data folder. A portable copy (`Some`) has its own folder and may run beside the installed SUL; the
/// installed one (`None`) has one folder per Windows user, and `Local` already means this user's session.
#[cfg(any(windows, test))]
fn name(portable: Option<&Path>) -> String {
    let which = match portable {
        None => "installed".to_owned(),
        Some(root) => {
            // FNV-1a: short, and the same in every version of SUL. Windows does not tell upper from lower case in paths.
            let folder = root.to_string_lossy().to_lowercase();
            let sum = folder.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| {
                (sum ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
            });
            format!("portable-{sum:016x}")
        }
    };
    format!("Local\\app.soups.unifiedlauncher.show.{which}")
}

#[cfg(windows)]
pub use windows_impl::{Bell, Claim, claim};

#[cfg(windows)]
mod windows_impl {
    use std::ffi::c_void;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::path::Path;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateEventW(
            security: *const c_void,
            manual_reset: i32,
            initial_state: i32,
            name: *const u16,
        ) -> *mut c_void;
        fn SetEvent(event: *mut c_void) -> i32;
        fn WaitForSingleObject(object: *mut c_void, milliseconds: u32) -> u32;
        fn GetLastError() -> u32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn AllowSetForegroundWindow(process: u32) -> i32;
    }

    const ALREADY_EXISTS: u32 = 183;
    const FOREVER: u32 = u32::MAX;
    /// `WAIT_OBJECT_0`: it rang.
    const RANG: u32 = 0;
    /// `ASFW_ANY`: whichever program asks next.
    const ANY_PROGRAM: u32 = u32::MAX;

    /// Held by the first SUL.
    #[derive(Debug)]
    pub struct Bell(OwnedHandle);

    /// Whether this SUL is the first one for its data folder.
    #[derive(Debug)]
    pub enum Claim {
        /// It is: keep the bell and [`listen`](Bell::listen).
        First(Bell),
        /// Another one is open and has been asked to show itself. This one should stop.
        Second,
    }

    /// Be the first SUL for this data folder, or ask the first one to show its window.
    pub fn claim(portable: Option<&Path>) -> std::io::Result<Claim> {
        let name: Vec<u16> = super::name(portable).encode_utf16().chain([0]).collect();
        // SAFETY: `name` ends in a zero and outlives the call; no security settings are given (null is allowed).
        // `GetLastError` is read straight after, before anything else can change it.
        let (event, error) = unsafe {
            (
                CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()),
                GetLastError(),
            )
        };
        if event.is_null() {
            return Err(std::io::Error::from_raw_os_error(error.cast_signed()));
        }
        // SAFETY: a new handle from `CreateEventW`, owned by nobody else.
        let bell = Bell(unsafe { OwnedHandle::from_raw_handle(event) });
        if error != ALREADY_EXISTS {
            return Ok(Claim::First(bell));
        }
        // SAFETY: no pointers. Windows lets the program the person just started pass on the right to come to the front;
        // without that the first SUL would only blink in the taskbar. If it is refused, that is all that happens.
        unsafe { AllowSetForegroundWindow(ANY_PROGRAM) };
        // SAFETY: `bell` is an open event handle.
        if unsafe { SetEvent(bell.0.as_raw_handle()) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Claim::Second)
    }

    impl Bell {
        /// Call `show` every time another SUL rings, on a thread that sleeps in between. A ring from before this call still counts.
        pub fn listen(self, show: impl Fn() + Send + 'static) {
            std::thread::spawn(move || {
                // SAFETY: the thread owns the handle, so it stays open while it waits.
                while unsafe { WaitForSingleObject(self.0.as_raw_handle(), FOREVER) } == RANG {
                    show();
                }
            });
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::sync::mpsc;
        use std::time::Duration;

        #[test]
        fn the_second_one_stops_and_the_first_one_hears_it() {
            let dir = tempfile::tempdir().unwrap();
            let Claim::First(bell) = claim(Some(dir.path())).unwrap() else {
                panic!("nobody else uses this folder");
            };
            // It rings before the first one listens: SUL was opened twice in quick succession.
            assert!(matches!(claim(Some(dir.path())).unwrap(), Claim::Second));
            let (heard, hears) = mpsc::channel();
            bell.listen(move || heard.send(()).unwrap());
            hears.recv_timeout(Duration::from_secs(20)).unwrap();
            assert!(hears.recv_timeout(Duration::from_millis(200)).is_err());

            assert!(matches!(claim(Some(dir.path())).unwrap(), Claim::Second));
            hears.recv_timeout(Duration::from_secs(20)).unwrap();
        }

        #[test]
        fn another_folder_has_its_own_and_a_closed_one_leaves_nothing_behind() {
            let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
            let first = claim(Some(a.path())).unwrap();
            assert!(matches!(first, Claim::First(_)));
            assert!(matches!(claim(Some(b.path())).unwrap(), Claim::First(_)));
            drop(first);
            assert!(matches!(claim(Some(a.path())).unwrap(), Claim::First(_)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_data_folder_has_one_name_that_windows_accepts() {
        let installed = name(None);
        let usb = name(Some(Path::new(r"E:\Tools\SUL")));
        assert_ne!(installed, usb);
        assert_ne!(usb, name(Some(Path::new(r"E:\Tools\SUL2"))));
        assert_eq!(
            usb,
            name(Some(Path::new(r"e:\tools\sul"))),
            "the same folder"
        );
        // Written out: every version of SUL must make the same name, or an old and a new one would not see each other.
        assert_eq!(installed, r"Local\app.soups.unifiedlauncher.show.installed");
        for n in [installed, usb] {
            let rest = n.strip_prefix(r"Local\").unwrap();
            assert!(
                !rest.contains('\\'),
                "only the prefix may hold a backslash: {n}"
            );
            assert!(n.len() < 260);
        }
    }
}
