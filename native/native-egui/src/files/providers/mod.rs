//! Where files come from, a module for each technology that brings them. Each turns what its system gives into paths and
//! refusals, for [`FileList`](native_surface::FileList) to bound and check, and hands them in at the door above. A phone's
//! would join them here.
//!
//! For one system, one of them has the dialog, by the name `Picker`, which opens and closes it; and one hears the drops
//! that winit doesn't tell, by `hear`, for as long as the `Drops` it gives are kept.

#[cfg(any(target_os = "ios", target_os = "android"))]
mod phone;
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
mod portal;
#[cfg(any(windows, target_os = "macos"))]
mod rfd;
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
mod uri_list;
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
mod wayland;
mod winit;

#[cfg(any(target_os = "ios", target_os = "android"))]
pub use self::phone::Picker;
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
pub use self::portal::Picker;
#[cfg(any(windows, target_os = "macos"))]
pub use self::rfd::Picker;
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
pub use self::wayland::{Drops, hear};
#[cfg(not(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
)))]
pub use self::winit::{Drops, hear};
