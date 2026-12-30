//! Whether a connection still lives. A path can die without a word: then nothing closes, and
//! nothing comes. What passes is noted in bytes and not in messages, so that one long answer, or
//! one long upload, is not taken for silence.

use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// The bytes that a slow phone line sends in a second.
pub(super) const SLOWEST_UPLOAD: u64 = 256 * 1024;

#[derive(Default)]
struct State {
    /// Since when nothing was heard while something is due. Nothing is due: `None`.
    since: Option<Instant>,
    /// A sign of life was asked for, and nothing was heard after that.
    checked: bool,
}

#[derive(Clone, Default)]
pub(super) struct Pulse(Arc<Mutex<State>>);

impl Pulse {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().expect("the pulse")
    }

    /// Something is due from now on, if nothing was before.
    pub fn expect(&self) {
        self.lock().since.get_or_insert_with(Instant::now);
    }

    /// A sign of life is due from now on, and the silence before does not count: this device may
    /// have slept through it. False when one is due already.
    pub fn check(&self) -> bool {
        let now = Instant::now();
        let mut state = self.lock();
        if state.checked {
            return false;
        }
        // An upload that is under way keeps the time that it was given.
        state.since = Some(state.since.map_or(now, |since| since.max(now)));
        state.checked = true;
        true
    }

    pub fn nothing_due(&self) {
        *self.lock() = State::default();
    }

    /// Whether the silence is as long as this: `after_check` once a sign of life was asked for.
    pub fn is_silent(&self, usual: Duration, after_check: Duration) -> bool {
        let state = self.lock();
        let limit = if state.checked { after_check } else { usual };
        state.since.is_some_and(|since| since.elapsed() >= limit)
    }

    fn heard(&self) {
        let mut state = self.lock();
        state.checked = false;
        if let Some(since) = &mut state.since {
            *since = Instant::now().max(*since);
        }
    }

    /// The system took these bytes to send. The answer comes after them.
    fn took(&self, bytes: usize) {
        if let Some(since) = &mut self.lock().since {
            *since += Duration::from_micros(bytes as u64 * 1_000_000 / SLOWEST_UPLOAD);
        }
    }
}

/// A stream that notes what passes.
pub(super) struct Heard<S> {
    stream: S,
    pulse: Pulse,
    /// The system takes no more bytes until the other side has taken some.
    full: bool,
}

impl<S> Heard<S> {
    pub fn new(stream: S, pulse: Pulse) -> Self {
        Self {
            stream,
            pulse,
            full: false,
        }
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Heard<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let read = Pin::new(&mut self.stream).poll_read(cx, buf);
        if buf.filled().len() > before {
            self.pulse.heard();
        }
        read
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Heard<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let wrote = Pin::new(&mut self.stream).poll_write(cx, buf);
        match &wrote {
            Poll::Pending => self.full = true,
            Poll::Ready(Ok(bytes)) => {
                // There is room again: the other side has taken what was sent.
                if std::mem::take(&mut self.full) {
                    self.pulse.heard();
                }
                self.pulse.took(*bytes);
            }
            Poll::Ready(Err(_)) => {}
        }
        wrote
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};
    use tokio::time::sleep;

    use super::*;

    const MOMENT: Duration = Duration::from_millis(50);
    /// Longer than the pauses of these tests, and shorter than two of them.
    const LIMIT: Duration = Duration::from_millis(75);

    fn silent(pulse: &Pulse) -> bool {
        pulse.is_silent(LIMIT, LIMIT)
    }

    #[tokio::test]
    async fn an_upload_that_the_other_side_takes_in_is_not_silence() {
        let pulse = Pulse::default();
        let (near, mut far) = duplex(1024);
        let mut near = Heard::new(near, pulse.clone());
        pulse.expect();
        let sending = tokio::spawn(async move { near.write_all(&[0; 4096]).await });

        sleep(MOMENT).await;
        far.read_exact(&mut [0; 4096]).await.unwrap();
        sending.await.unwrap().unwrap();
        sleep(MOMENT).await;
        assert!(!silent(&pulse));

        // It has all been taken, and no answer comes.
        sleep(MOMENT * 2).await;
        assert!(silent(&pulse));
    }

    #[tokio::test]
    async fn an_upload_that_nobody_takes_in_is_silence() {
        let pulse = Pulse::default();
        let (near, _far) = duplex(1024);
        let mut near = Heard::new(near, pulse.clone());
        pulse.expect();
        tokio::spawn(async move { near.write_all(&[0; 4096]).await });

        sleep(MOMENT * 2).await;

        assert!(silent(&pulse));
    }

    #[tokio::test]
    async fn a_part_of_a_long_answer_is_heard_and_leaves_the_rest_due() {
        let pulse = Pulse::default();
        let (near, mut far) = duplex(1024);
        let mut near = Heard::new(near, pulse.clone());
        pulse.expect();

        sleep(MOMENT).await;
        far.write_all(&[0; 10]).await.unwrap();
        near.read_exact(&mut [0; 10]).await.unwrap();
        sleep(MOMENT).await;
        assert!(!silent(&pulse));

        sleep(MOMENT).await;
        assert!(silent(&pulse));
    }
}
