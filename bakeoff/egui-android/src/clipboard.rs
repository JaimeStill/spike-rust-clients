//! Android's clipboard, which egui-winit leaves out: what egui is asked to copy goes there.

use jni::objects::{JObject, JValue};
use jni::{JavaVM, jni_sig, jni_str};
use winit::platform::android::activity::AndroidApp;

/// Puts a text on the system's clipboard.
#[allow(
    unsafe_code,
    reason = "android-activity gives the virtual machine and the activity as pointers"
)]
pub fn copy(app: &AndroidApp, text: &str) {
    // SAFETY: both pointers stay valid while `app` is held, which its documentation promises.
    let (machine, activity) = unsafe {
        (
            JavaVM::from_raw(app.vm_as_ptr().cast()),
            app.activity_as_ptr().cast(),
        )
    };
    let done = machine.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: as above, and nothing here deletes the reference.
        let activity = unsafe { JObject::from_raw(env, activity) };
        let name = env.new_string("clipboard")?;
        let manager = env
            .call_method(
                &activity,
                jni_str!("getSystemService"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[JValue::Object(&name)],
            )?
            .l()?;
        let (label, text) = (env.new_string("Copied")?, env.new_string(text)?);
        let clip = env
            .call_static_method(
                jni_str!("android/content/ClipData"),
                jni_str!("newPlainText"),
                jni_sig!(
                    "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;"
                ),
                &[JValue::Object(&label), JValue::Object(&text)],
            )?
            .l()?;
        env.call_method(
            &manager,
            jni_str!("setPrimaryClip"),
            jni_sig!("(Landroid/content/ClipData;)V"),
            &[JValue::Object(&clip)],
        )?;
        Ok(())
    });
    match done {
        Ok(()) => log::info!("copied {} letters", text.chars().count()),
        Err(error) => log::warn!("copying failed: {error}"),
    }
}
