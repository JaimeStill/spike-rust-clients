//! Sending something again when no answer came.

use std::time::Duration;

use native_http::runtime::pause;

/// Sends until an answer comes, at most once more for each of `pauses`, after waiting that long. It is for what is safe
/// to send twice.
///
/// `is_unanswered` says of an error that no answer came. An answer that refuses is final.
pub async fn resend<T, E, F: Future<Output = Result<T, E>>>(
    pauses: &[Duration],
    is_unanswered: impl Fn(&E) -> bool,
    mut send: impl FnMut() -> F,
) -> Result<T, E> {
    let mut answer = send().await;
    for &length in pauses {
        match &answer {
            Err(error) if is_unanswered(error) => {}
            _ => return answer,
        }
        pause(length).await;
        answer = send().await;
    }
    answer
}
