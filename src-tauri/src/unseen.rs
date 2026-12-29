//! SUL's window is seen only once it has its colour.
//!
//! Windows shows a new window first and lets its program paint it after that. In between it gives the window the keyboard, and
//! the first time this takes about a hundredth of a second. For so long the window was white. The part of Windows that puts all
//! windows together on the screen can leave one out ("cloak"). So SUL's window is left out from the moment it is made until the
//! page gets its own window inside it. By then it is shown, has the keyboard and is painted: its colour comes no later than before.

#[cfg(windows)]
pub use windows_impl::{show, until_painted};

#[cfg(windows)]
mod windows_impl {
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::ptr::null_mut;

    type Window = *mut c_void;
    type Hook = *mut c_void;

    /// `CWPSTRUCT`: a message on its way to a window.
    #[repr(C)]
    struct Message {
        l: isize,
        w: usize,
        what: u32,
        window: Window,
    }

    /// `CREATESTRUCTW`: how a window was ordered.
    #[repr(C)]
    struct Order {
        more: *mut c_void,
        module: *mut c_void,
        menu: *mut c_void,
        around: Window,
        height: i32,
        width: i32,
        y: i32,
        x: i32,
        style: u32,
        name: *const u16,
        class: *const u16,
        extra_style: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetWindowsHookExW(
            kind: i32,
            hook: unsafe extern "system" fn(i32, usize, isize) -> isize,
            module: *mut c_void,
            thread: u32,
        ) -> Hook;
        fn UnhookWindowsHookEx(hook: Hook) -> i32;
        fn CallNextHookEx(hook: Hook, code: i32, w: usize, l: isize) -> isize;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(window: Window, what: u32, value: *const c_void, size: u32)
        -> i32;
    }

    /// Before a message reaches a window of the thread.
    const WH_CALLWNDPROC: i32 = 4;
    /// The first message a window gets. It is on no screen yet.
    const WM_NCCREATE: u32 = 0x81;
    const WS_CHILD: u32 = 0x4000_0000;
    const DWMWA_CLOAK: u32 = 13;

    struct Watch {
        hook: Hook,
        /// With the zero at its end.
        title: Vec<u16>,
        /// Null until the window is made.
        window: Window,
    }

    enum Step {
        LeaveOut(Window),
        Show(Watch),
    }

    thread_local! {
        static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
    }

    /// Leave the next window called `title` off the screen until another window is made inside it. For windows of the thread that
    /// calls this.
    pub fn until_painted(title: &str) {
        // SAFETY: `on_its_way` has the form Windows asks for and is a part of this program, so it is there as long as the thread.
        let hook = unsafe {
            SetWindowsHookExW(WH_CALLWNDPROC, on_its_way, null_mut(), GetCurrentThreadId())
        };
        if hook.is_null() {
            // Better a white moment than no window.
            let error = std::io::Error::last_os_error();
            tracing::warn!(%error, "the window cannot wait for its colour");
            return;
        }
        WATCH.set(Some(Watch {
            hook,
            title: title.encode_utf16().chain([0]).collect(),
            window: null_mut(),
        }));
    }

    /// Show the window now, if it is still left out. Nobody could use a window that waits for something that never comes.
    pub fn show() {
        if let Some(watch) = WATCH.take() {
            end(&watch);
        }
    }

    unsafe extern "system" fn on_its_way(code: i32, w: usize, l: isize) -> isize {
        if code >= 0 {
            // SAFETY: with such a code `l` points to a message for as long as this call lasts.
            let message = unsafe { &*(l as *const Message) };
            if message.what == WM_NCCREATE {
                // SAFETY: with this message come the orders for the window.
                let order = unsafe { &*(message.l as *const Order) };
                // What is to be done is only noted while the watch is in use: doing it may send messages, and they come through here.
                match WATCH.with_borrow_mut(|watch| next(watch, message.window, order)) {
                    Some(Step::LeaveOut(window)) => leave_out(window, true),
                    Some(Step::Show(watch)) => end(&watch),
                    None => {}
                }
            }
        }
        // SAFETY: what came in is passed on unchanged, as Windows asks of every hook.
        unsafe { CallNextHookEx(null_mut(), code, w, l) }
    }

    fn next(watch: &mut Option<Watch>, made: Window, order: &Order) -> Option<Step> {
        let is_inside = order.style & WS_CHILD != 0;
        let watching = watch.as_mut()?;
        if watching.window.is_null() {
            if is_inside || !is_called(order.name, &watching.title) {
                return None;
            }
            watching.window = made;
            Some(Step::LeaveOut(made))
        } else if is_inside && order.around == watching.window {
            watch.take().map(Step::Show)
        } else {
            None
        }
    }

    fn is_called(name: *const u16, title: &[u16]) -> bool {
        !name.is_null()
            && title.iter().enumerate().all(|(n, unit)| {
                // SAFETY: the name goes on at least to its zero. The units before this one were those of the title, whose only
                // zero is its last, so the end of the name was not among them.
                unsafe { *name.add(n) == *unit }
            })
    }

    fn end(watch: &Watch) {
        // SAFETY: the hook that `until_painted` set. The watch is taken out before this, so it is ended only once.
        unsafe { UnhookWindowsHookEx(watch.hook) };
        if !watch.window.is_null() {
            leave_out(watch.window, false);
        }
    }

    fn leave_out(window: Window, out: bool) {
        let value = i32::from(out);
        // SAFETY: a wrong window is only refused, and `value` has the four bytes this setting takes.
        let result =
            unsafe { DwmSetWindowAttribute(window, DWMWA_CLOAK, (&raw const value).cast(), 4) };
        if result != 0 {
            tracing::warn!(
                out,
                result,
                "Windows did not leave out the window or bring it back"
            );
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[link(name = "user32")]
        unsafe extern "system" {
            fn CreateWindowExW(
                extra_style: u32,
                class: *const u16,
                name: *const u16,
                style: u32,
                x: i32,
                y: i32,
                width: i32,
                height: i32,
                around: Window,
                menu: *mut c_void,
                module: *mut c_void,
                more: *mut c_void,
            ) -> Window;
            fn DestroyWindow(window: Window) -> i32;
        }

        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmGetWindowAttribute(
                window: Window,
                what: u32,
                value: *mut c_void,
                size: u32,
            ) -> i32;
        }

        /// A window of this thread. It is never shown, so the tests put nothing on the screen.
        struct Made(Window);

        impl Made {
            fn new(name: &str, around: Option<&Made>) -> Self {
                let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
                let (class, name) = (wide("STATIC"), wide(name));
                let (style, around) = around.map_or((0, null_mut()), |a| (WS_CHILD, a.0));
                // SAFETY: both texts end in a zero and outlive the call; everything else may be null.
                let window = unsafe {
                    CreateWindowExW(
                        0,
                        class.as_ptr(),
                        name.as_ptr(),
                        style,
                        0,
                        0,
                        100,
                        100,
                        around,
                        null_mut(),
                        null_mut(),
                        null_mut(),
                    )
                };
                assert!(!window.is_null(), "{}", std::io::Error::last_os_error());
                Self(window)
            }

            fn is_left_out(&self) -> bool {
                const DWMWA_CLOAKED: u32 = 14;
                let mut why = 0_u32;
                // SAFETY: the window is open, and `why` has the four bytes this answer takes.
                let result = unsafe {
                    DwmGetWindowAttribute(self.0, DWMWA_CLOAKED, (&raw mut why).cast(), 4)
                };
                assert_eq!(result, 0);
                why != 0
            }
        }

        impl Drop for Made {
            fn drop(&mut self) {
                // SAFETY: made by this thread. A window inside another one may be gone already, which is no harm.
                unsafe { DestroyWindow(self.0) };
            }
        }

        #[test]
        fn the_window_is_left_out_until_another_one_is_made_inside_it() {
            until_painted("Some Window");
            let other = Made::new("Some Window 2", None);
            let _inside_the_other = Made::new("Some Window", Some(&other));
            let window = Made::new("Some Window", None);
            assert!(window.is_left_out());
            assert!(!other.is_left_out(), "only the one with this name");

            let _also_inside_the_other = Made::new("Some Window", Some(&other));
            assert!(window.is_left_out(), "nothing is inside it yet");
            let _inside = Made::new("", Some(&window));
            assert!(!window.is_left_out());

            assert!(!Made::new("Some Window", None).is_left_out(), "only once");
        }

        #[test]
        fn it_can_be_shown_before_that() {
            until_painted("Some Window");
            let window = Made::new("Some Window", None);
            assert!(window.is_left_out());
            show();
            assert!(!window.is_left_out());
            assert!(!Made::new("Some Window", None).is_left_out(), "it is over");
            show();

            // Nor does it wait for a window that is not there yet.
            until_painted("Some Window");
            show();
            assert!(!Made::new("Some Window", None).is_left_out());
        }

        #[test]
        fn a_window_of_another_thread_does_not_count() {
            until_painted("Some Window");
            let there = std::thread::spawn(|| Made::new("Some Window", None).is_left_out());
            assert!(!there.join().unwrap());
            assert!(Made::new("Some Window", None).is_left_out());
            show();
        }
    }
}
