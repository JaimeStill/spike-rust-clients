//! The system's own dialog on Windows and macOS, by `rfd`, which can't close it.

use crate::window::Handles;
use native_surface::{Dialog, FileList, NoFiles};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

/// What a dialog comes to: several files, or one place.
type Picked = Pin<Box<dyn Future<Output = Option<Vec<rfd::FileHandle>>> + Send>>;

/// Opens dialogs. It holds none, since `rfd` can't close one.
#[derive(Default)]
pub struct Picker {}

impl Picker {
    pub fn open(
        &mut self,
        dialog: &Dialog,
        handles: Option<Handles>,
        tell: impl FnOnce(Result<FileList, NoFiles>) + Send + Clone + 'static,
    ) {
        let mut asks = rfd::AsyncFileDialog::new().set_title(&dialog.title);
        if let Some(handles) = handles {
            asks = asks.set_parent(&Parent(handles));
        }
        // Made here, since macOS opens it on the main thread alone, and waited for elsewhere.
        let picked: Picked = match &dialog.place {
            None => Box::pin(asks.pick_files()),
            Some(name) => {
                let place = asks.set_file_name(name).save_file();
                Box::pin(async move { place.await.map(|it| vec![it]) })
            }
        };
        let own = tell.clone();
        let wait = move || {
            // It says nothing of a dialog that failed: that is `None` too.
            let picked = wait_for(picked).ok_or(NoFiles::Cancelled);
            own(picked.and_then(|picked| {
                FileList::new(picked.iter().map(|it| Ok(it.path().to_owned())))
            }));
        };
        let started = thread::Builder::new().name("pick".to_owned()).spawn(wait);
        if let Err(why) = started {
            tell(Err(NoFiles::Failed(why.to_string())));
        }
    }

    /// It has no way to close its dialog: what is picked there still is dropped at the door.
    #[expect(clippy::unused_self, reason = "the desktop's portal has one to close")]
    pub fn close(&mut self) {}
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
