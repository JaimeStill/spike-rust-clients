//! A phone's own way to pick, which isn't built.

use crate::window::Handles;
use native_surface::{Dialog, FileList, NoFiles};

/// Says that there is none.
#[derive(Default)]
pub struct Picker {}

impl Picker {
    #[expect(clippy::unused_self, reason = "other systems' have a dialog to keep")]
    pub fn open(
        &mut self,
        _dialog: &Dialog,
        _handles: Option<Handles>,
        tell: impl FnOnce(Result<FileList, NoFiles>),
    ) {
        tell(Err(NoFiles::NoPicker(
            "This program has none of its own yet".to_owned(),
        )));
    }

    #[expect(clippy::unused_self, reason = "other systems' have a dialog to close")]
    pub fn close(&mut self) {}
}
