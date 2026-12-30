//! The programs that run on this PC (Windows only). SUL looks at them and waits for them; it never changes or stops one.

use std::collections::BTreeSet;
use std::ffi::c_void;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::ptr::from_mut;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit_handle: i32, process_id: u32) -> RawHandle;
    fn QueryFullProcessImageNameW(
        process: RawHandle,
        flags: u32,
        path: *mut u16,
        length: *mut u32,
    ) -> i32;
    fn GetProcessTimes(
        process: RawHandle,
        began: *mut u64,
        ended: *mut u64,
        in_windows: *mut u64,
        in_itself: *mut u64,
    ) -> i32;
    fn K32EnumProcesses(ids: *mut u32, size: u32, used: *mut u32) -> i32;
    fn WaitForSingleObject(handle: RawHandle, milliseconds: u32) -> u32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn EnumWindows(
        each: extern "system" fn(RawHandle, *mut c_void) -> i32,
        given: *mut c_void,
    ) -> i32;
    fn IsWindowVisible(window: RawHandle) -> i32;
    fn GetWindowThreadProcessId(window: RawHandle, process_id: *mut u32) -> u32;
}

/// The least a program can ask for. Windows grants it for programs with more rights too.
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
/// Being told when it ends.
const SYNCHRONIZE: u32 = 0x0010_0000;
const INFINITE: u32 = u32::MAX;

/// How Windows counts time: in steps of 100 nanoseconds, from 1601 on.
const STEPS_IN_A_SECOND: u64 = 10_000_000;
const SECONDS_FROM_1601_TO_1970: u64 = 11_644_473_600;

/// One program that runs, or that did when it was opened.
pub struct Process(OwnedHandle);

impl Process {
    /// To ask something about it.
    pub fn open(id: u32) -> Option<Self> {
        Self::open_for(id, PROCESS_QUERY_LIMITED_INFORMATION)
    }

    /// To wait for its end as well.
    pub fn open_to_wait(id: u32) -> Option<Self> {
        Self::open_for(id, PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE)
    }

    fn open_for(id: u32, access: u32) -> Option<Self> {
        // SAFETY: takes no pointers and has no preconditions.
        let process = unsafe { OpenProcess(access, 0, id) };
        if process.is_null() {
            return None;
        }
        // SAFETY: `process` is a valid handle that nothing else owns; it is closed when this goes out of scope.
        Some(Self(unsafe { OwnedHandle::from_raw_handle(process) }))
    }

    /// Where its file is. Windows has no answer for a program that has ended, even while something still holds on to it.
    pub fn path(&self) -> Option<String> {
        let mut path = [0u16; 1024];
        let mut length = path.len() as u32;
        // SAFETY: the handle is open, `path` has room for `length` units, and both outlive the call.
        let known = unsafe {
            QueryFullProcessImageNameW(self.0.as_raw_handle(), 0, path.as_mut_ptr(), &mut length)
        };
        (known != 0).then(|| String::from_utf16_lossy(&path[..length as usize]))
    }

    pub fn began(&self) -> Option<SystemTime> {
        let mut times = [0u64; 4];
        let [began, ended, in_windows, in_itself] = &mut times;
        // SAFETY: the handle is open. Windows writes two 32-bit halves to each address, the lower half first, which on this
        // processor is one `u64`; all four outlive the call.
        let known =
            unsafe { GetProcessTimes(self.0.as_raw_handle(), began, ended, in_windows, in_itself) };
        if known == 0 {
            return None;
        }
        let began = times[0].checked_sub(SECONDS_FROM_1601_TO_1970 * STEPS_IN_A_SECOND)?;
        let part = Duration::from_nanos(began % STEPS_IN_A_SECOND * 100);
        UNIX_EPOCH.checked_add(Duration::from_secs(began / STEPS_IN_A_SECOND) + part)
    }

    /// Returns when it has ended.
    pub fn wait(&self) {
        // SAFETY: the handle is open for the whole call, which takes no pointers.
        unsafe { WaitForSingleObject(self.0.as_raw_handle(), INFINITE) };
    }
}

impl From<OwnedHandle> for Process {
    fn from(handle: OwnedHandle) -> Self {
        Self(handle)
    }
}

/// The numbers of all programs that run now.
pub fn ids() -> Vec<u32> {
    ids_in(vec![0; 1024])
}

/// As [`ids`], with this much room for a start.
fn ids_in(mut ids: Vec<u32>) -> Vec<u32> {
    loop {
        let size = size_of_val(ids.as_slice()) as u32;
        let mut used = 0;
        // SAFETY: `ids` has room for `size` bytes, and both outlive the call.
        if unsafe { K32EnumProcesses(ids.as_mut_ptr(), size, &mut used) } == 0 {
            return Vec::new();
        }
        if used < size {
            ids.truncate(used as usize / size_of::<u32>());
            return ids;
        }
        // It was full, so there may be more.
        ids.resize(ids.len() * 2, 0);
    }
}

/// The numbers of the programs that show a window now. One that is minimised counts as shown.
pub fn with_a_window() -> BTreeSet<u32> {
    extern "system" fn note(window: RawHandle, programs: *mut c_void) -> i32 {
        const GO_ON: i32 = 1;
        let mut id = 0;
        // SAFETY: a window that is gone by now is allowed, and `id` outlives the call.
        if unsafe { IsWindowVisible(window) != 0 && GetWindowThreadProcessId(window, &mut id) != 0 }
        {
            // SAFETY: this is the set below. Nothing else uses it until all windows were gone through.
            unsafe { &mut *programs.cast::<BTreeSet<u32>>() }.insert(id);
        }
        GO_ON
    }

    let mut programs = BTreeSet::new();
    // SAFETY: Windows calls `note` before this returns, on this thread, with the set, which outlives the call.
    unsafe { EnumWindows(note, from_mut(&mut programs).cast()) };
    programs
}

/// A window that nobody can see: it lies far outside of every screen, takes no keyboard and is not in the taskbar.
#[cfg(test)]
pub mod window {
    use std::os::windows::io::RawHandle;
    use std::ptr::null_mut;
    use std::sync::{Mutex, MutexGuard};

    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateWindowExW(
            more: u32,
            class: *const u16,
            title: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: RawHandle,
            menu: RawHandle,
            instance: RawHandle,
            given: RawHandle,
        ) -> RawHandle;
        fn DestroyWindow(window: RawHandle) -> i32;
    }

    const WS_POPUP: u32 = 0x8000_0000;
    const WS_VISIBLE: u32 = 0x1000_0000;
    const WS_DISABLED: u32 = 0x0800_0000;
    const WS_EX_TOOLWINDOW: u32 = 0x80;
    const WS_EX_NOACTIVATE: u32 = 0x0800_0000;

    /// All tests are one program. While one of them holds this, no other shows a window.
    pub fn alone() -> MutexGuard<'static, ()> {
        static ALONE: Mutex<()> = Mutex::new(());
        crate::steam::lock(&ALONE)
    }

    pub struct Window(RawHandle);

    impl Window {
        pub fn new(is_shown: bool) -> Self {
            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            let shown = if is_shown { WS_VISIBLE } else { 0 };
            // SAFETY: the class is one of Windows' own, its name ends with a zero and outlives the call; the rest may be null.
            let window = unsafe {
                CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    class.as_ptr(),
                    null_mut(),
                    WS_POPUP | WS_DISABLED | shown,
                    -32_000,
                    -32_000,
                    1,
                    1,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                )
            };
            assert!(!window.is_null());
            Self(window)
        }
    }

    impl Drop for Window {
        fn drop(&mut self) {
            // SAFETY: the thread that made the window destroys it, because a raw handle cannot be sent to another one.
            unsafe { DestroyWindow(self.0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::window::{Window, alone};
    use super::*;

    #[test]
    fn a_program_that_shows_a_window_is_told_from_one_that_does_not() {
        let _alone = alone();
        let me = std::process::id();
        let hidden = Window::new(false);
        assert!(!with_a_window().contains(&me));
        let shown = Window::new(true);
        assert!(with_a_window().contains(&me));
        drop(shown);
        assert!(!with_a_window().contains(&me));
        drop(hidden);
    }

    #[test]
    fn this_very_program_is_among_those_that_run() {
        let me = std::process::id();
        assert!(ids().contains(&me));
        let process = Process::open(me).unwrap();
        let path = std::env::current_exe().unwrap();
        assert_eq!(process.path().as_deref(), path.to_str());
        let runs_for = process.began().unwrap().elapsed().unwrap();
        assert!(runs_for < Duration::from_secs(3600), "{runs_for:?}");
        assert!(Process::open(u32::MAX).is_none());
    }

    #[test]
    fn none_is_left_out_when_there_is_too_little_room_at_first() {
        assert!(ids_in(vec![0; 1]).contains(&std::process::id()));
    }

    #[test]
    fn the_end_of_a_program_is_noticed() {
        use std::os::windows::process::CommandExt;

        /// No window for it.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        // It ends as soon as nobody is left who could type something.
        let mut child = std::process::Command::new("cmd")
            .args(["/C", "set /p nothing="])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        let process = Process::open_to_wait(child.id()).unwrap();
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            process.wait();
            let _ = tell.send(process.path());
        });
        let early = told.recv_timeout(Duration::from_millis(200));
        assert!(early.is_err(), "it still runs");
        drop(child.stdin.take());
        let path = told.recv_timeout(Duration::from_secs(20)).unwrap();
        assert_eq!(path, None, "it has ended");
        child.wait().unwrap();
    }
}
