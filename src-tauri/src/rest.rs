//! SUL rests while it is minimised, so a game gets the memory and the graphics card (D-203).
//!
//! The window library does nothing for the page when the window is minimised: it stays "visible", so a moving background keeps
//! being drawn and the page engine keeps its memory. Here the page is told it is hidden, and the engine is asked to use as little
//! memory as it can. Both are undone when the window comes back. Scripts keep running, so nothing the page is waiting for is lost.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{Manager, Runtime, Window};

/// Whether the page is resting now.
#[derive(Debug, Default)]
pub struct Rest(AtomicBool);

impl Rest {
    /// What to do now that the window is (or is not) minimised: `Some(true)` rest, `Some(false)` wake up, `None` nothing, because
    /// it is already so. Windows reports a size many times while a window is dragged.
    fn change(&self, minimised: bool) -> Option<bool> {
        (self.0.swap(minimised, Ordering::Relaxed) != minimised).then_some(minimised)
    }
}

/// Call this whenever the size of `window` changed; being minimised arrives as a change of size.
pub fn follow<R: Runtime>(window: &Window<R>) {
    let Ok(minimised) = window.is_minimized() else {
        return;
    };
    if let Some(rest) = window.state::<Rest>().change(minimised) {
        tracing::info!(rest, "the page rests while SUL is minimised");
        apply(window, rest);
    }
}

/// Only Windows has the page engine this speaks to. Elsewhere (the tests) nothing is done.
#[cfg(not(windows))]
fn apply<R: Runtime>(_window: &Window<R>, _rest: bool) {}

#[cfg(windows)]
fn apply<R: Runtime>(window: &Window<R>, rest: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        ICoreWebView2_19,
    };
    use windows_core::Interface;

    let Some(page) = window.get_webview_window(window.label()) else {
        return;
    };
    let asked = page.with_webview(move |page| {
        let controller = page.controller();
        let level = if rest {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        };
        // SAFETY: `with_webview` runs this on the thread that owns the page engine, as its interface requires, and `controller` is
        // a live, counted reference to it for the whole call.
        let done = unsafe {
            controller.SetIsVisible(!rest).and_then(|()| {
                controller
                    .CoreWebView2()?
                    .cast::<ICoreWebView2_19>()?
                    .SetMemoryUsageTargetLevel(level)
            })
        };
        if let Err(error) = done {
            // Resting is a kindness, not a need: an older page engine without it only uses more memory.
            tracing::warn!(%error, rest, "the page engine did not take the request to rest or wake");
        }
    });
    if let Err(error) = asked {
        tracing::warn!(%error, rest, "the page engine could not be reached to rest or wake");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_acts_once_when_minimised_and_once_when_back() {
        let rest = Rest::default();
        assert_eq!(
            rest.change(false),
            None,
            "an ordinary change of size at the start"
        );
        assert_eq!(rest.change(true), Some(true));
        assert_eq!(rest.change(true), None);
        assert_eq!(rest.change(false), Some(false));
        assert_eq!(rest.change(false), None);
        assert_eq!(rest.change(true), Some(true), "the next time works too");
    }
}
