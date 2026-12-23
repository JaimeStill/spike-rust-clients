//! The system's own dialog to pick files, opened by the window's loop, which has the window's handles: the desktop's
//! portal on Linux (`portal.rs`), and `rfd` on Windows and macOS, which can't close its dialog.

use crate::files::{self, Ask, By};
use crate::window::Handles;
use eframe::egui::Context;

/// Opens dialogs for one window. Dropped, it closes the one that is open, where the system can.
#[derive(Default)]
pub struct Picker {
    #[cfg(all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    ))]
    linux: linux::Picker,
}

impl Picker {
    /// Does what the program asked for. The window of `handles` is the one it stands over, where it has some.
    pub fn answer(&mut self, ctx: &Context, ask: Ask, handles: Option<Handles>) {
        match ask {
            Ask::Open(title, ask) => {
                let own = ctx.clone();
                self.open(&title, handles, move |list| {
                    files::arrive(&own, list, None, By::Pick(ask));
                });
            }
            Ask::Close => self.close(),
        }
    }
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
mod linux {
    use super::Handles;
    use crate::{activation, portal};
    use native_toolkit::{FileList, NoFiles};

    #[derive(Default)]
    pub struct Picker {
        open: Option<portal::Dialog>,
        /// The window's name for other programs, asked for once.
        name: Option<String>,
    }

    impl super::Picker {
        pub(super) fn open(
            &mut self,
            title: &str,
            handles: Option<Handles>,
            tell: impl FnOnce(Result<FileList, NoFiles>) + Send + Clone + 'static,
        ) {
            let own = &mut self.linux;
            if let (None, Some(handles)) = (&own.name, handles) {
                // Without a name the dialog stands by itself.
                own.name = activation::name(handles)
                    .inspect_err(|why| eprintln!("the file dialog stands by itself: {why}"))
                    .ok();
            }
            let name = own.name.clone().unwrap_or_default();
            match portal::open(title, name, tell.clone()) {
                Ok(dialog) => own.open = Some(dialog),
                Err(why) => tell(Err(why)),
            }
        }

        pub(super) fn close(&mut self) {
            self.linux.open = None;
        }
    }
}

#[cfg(any(windows, target_os = "macos"))]
mod other {
    use super::Handles;
    use native_toolkit::{FileList, NoFiles};
    use raw_window_handle::{
        DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
    };
    use std::pin::pin;
    use std::sync::Arc;
    use std::task::{Context, Poll, Wake, Waker};
    use std::thread::{self, Thread};

    impl super::Picker {
        pub(super) fn open(
            &mut self,
            title: &str,
            handles: Option<Handles>,
            tell: impl FnOnce(Result<FileList, NoFiles>) + Send + Clone + 'static,
        ) {
            let mut dialog = rfd::AsyncFileDialog::new().set_title(title);
            if let Some(handles) = handles {
                dialog = dialog.set_parent(&Parent(handles));
            }
            // Made here, since macOS opens it on the main thread alone, and waited for elsewhere.
            let picked = dialog.pick_files();
            let own = tell.clone();
            let wait = move || {
                // It says nothing of a dialog that failed: that is `None` too.
                let picked = wait_for(picked).ok_or(NoFiles::Cancelled);
                own(picked.and_then(|picked| {
                    FileList::from_paths(picked.iter().map(|it| it.path().to_owned()))
                }));
            };
            let started = thread::Builder::new().name("pick".to_owned()).spawn(wait);
            if let Err(why) = started {
                tell(Err(NoFiles::Failed(why.to_string())));
            }
        }

        /// It has no way to close its dialog: what is picked there still is dropped at the door.
        #[expect(clippy::unused_self, reason = "the desktop's portal has one to close")]
        pub(super) fn close(&mut self) {}
    }

    /// The window, as `rfd` takes it.
    struct Parent(Handles);

    impl HasWindowHandle for Parent {
        #[expect(unsafe_code, reason = "the platform's window, for its own dialog")]
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            // SAFETY: the loop hands on the handles of a window that is open, and `rfd` reads them before this returns.
            Ok(unsafe { WindowHandle::borrow_raw(self.0.1) })
        }
    }

    impl HasDisplayHandle for Parent {
        #[expect(unsafe_code, reason = "the platform's display, for its own dialog")]
        fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
            // SAFETY: as above.
            Ok(unsafe { DisplayHandle::borrow_raw(self.0.0) })
        }
    }

    struct Unpark(Thread);

    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }

    /// Waits for one future on this thread, for as long as the person is at the dialog.
    fn wait_for<T>(future: impl Future<Output = T>) -> T {
        let waker = Waker::from(Arc::new(Unpark(thread::current())));
        let (mut future, mut context) = (pin!(future), Context::from_waker(&waker));
        loop {
            match future.as_mut().poll(&mut context) {
                Poll::Ready(it) => return it,
                Poll::Pending => thread::park(),
            }
        }
    }
}

#[cfg(any(target_os = "ios", target_os = "android"))]
impl Picker {
    fn open(
        &mut self,
        _: &str,
        _: Option<Handles>,
        tell: impl FnOnce(Result<native_toolkit::FileList, native_toolkit::NoFiles>),
    ) {
        tell(Err(native_toolkit::NoFiles::NoPicker(
            "none is built in here".to_owned(),
        )));
    }

    fn close(&mut self) {}
}
