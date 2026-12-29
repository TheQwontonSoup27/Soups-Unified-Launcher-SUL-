//! What SUL's page may ask of the PC: nothing.
//!
//! A web page can ask its browser for the camera, the microphone, where the PC is, the clipboard, the screen and more. SUL's pages
//! use none of these, so a page that asks is not doing SUL's work, and Windows must not even put the question to the person. What
//! listens or looks one day does it in SUL's own Rust parts, behind the owner's switch, never through the page.

use tauri::webview::{PermissionKind, PermissionResponse};

/// The answer to one such question. SUL refuses all of them, also those a newer page engine invents. Starting a film by itself
/// is the one exception: the background may be a film (without sound).
pub fn answer(kind: PermissionKind) -> PermissionResponse {
    if kind == PermissionKind::Autoplay {
        return PermissionResponse::Default;
    }
    tracing::warn!(%kind, "the page asked for something of the PC that SUL's pages never use; refused");
    PermissionResponse::Deny
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_gets_no_camera_no_microphone_and_nothing_else_of_the_pc() {
        for kind in [
            PermissionKind::Microphone,
            PermissionKind::Camera,
            PermissionKind::Geolocation,
            PermissionKind::Notifications,
            PermissionKind::ClipboardRead,
            PermissionKind::DisplayCapture,
            PermissionKind::Midi,
            PermissionKind::Sensors,
            PermissionKind::MediaKeySystemAccess,
            PermissionKind::LocalFonts,
            PermissionKind::WindowManagement,
            PermissionKind::PointerLock,
            PermissionKind::AutomaticDownloads,
            PermissionKind::FileSystemAccess,
            PermissionKind::Other,
        ] {
            assert_eq!(answer(kind), PermissionResponse::Deny, "{kind}");
        }
    }

    #[test]
    fn the_background_film_still_starts_by_itself() {
        assert_eq!(
            answer(PermissionKind::Autoplay),
            PermissionResponse::Default
        );
    }
}
