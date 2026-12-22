//! Sending something again when no answer came.

use std::time::Duration;

use native_http::runtime::pause;

/// Sends until an answer comes, at most once more for each of `pauses`, after waiting that long. With none,
/// which is what something unsafe to send twice gets, it is sent once.
///
/// `is_unanswered` says of an error that no answer came. An answer that refuses is final, with one exception:
/// after a send that got no answer, `was_done` may read in the next refusal that the first one did it.
///
/// `send` is told whether it sends again, so that it can first look whether it still should.
pub async fn resend<T, E, F: Future<Output = Result<T, E>>>(
    pauses: &[Duration],
    is_unanswered: impl Fn(&E) -> bool,
    was_done: impl Fn(&E) -> Option<T>,
    mut send: impl FnMut(bool) -> F,
) -> Result<T, E> {
    let mut answer = send(false).await;
    for &length in pauses {
        match &answer {
            Err(error) if is_unanswered(error) => {}
            _ => return answer,
        }
        pause(length).await;
        answer = match send(true).await {
            Err(error) if !is_unanswered(&error) => match was_done(&error) {
                Some(done) => Ok(done),
                None => Err(error),
            },
            other => other,
        };
    }
    answer
}
