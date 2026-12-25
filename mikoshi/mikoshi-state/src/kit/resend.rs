//! Sending something again when no answer came.

use std::time::Duration;

/// Sends until an answer comes, at most once more for each of `pauses`, after waiting that long. It is for what is safe
/// to send twice.
///
/// It rests as `rest` does, which is given the error and the pause, and may end it sooner.
/// `is_unanswered` says of an error that no answer came. An answer that refuses is final.
pub async fn resend<T, E, F: Future<Output = Result<T, E>>, R: Future<Output = ()>>(
    pauses: &[Duration],
    is_unanswered: impl Fn(&E) -> bool,
    rest: impl Fn(&E, Duration) -> R,
    mut send: impl FnMut() -> F,
) -> Result<T, E> {
    let mut answer = send().await;
    for &length in pauses {
        match &answer {
            Err(error) if is_unanswered(error) => rest(error, length).await,
            _ => return answer,
        }
        answer = send().await;
    }
    answer
}
