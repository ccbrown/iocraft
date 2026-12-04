use crate::backend::{new_terminal_backend, Passthrough, TerminalBackend};
use crate::canvas::Canvas;
use crate::element::Output;
use futures::{
    channel::mpsc,
    future::{pending, Future},
    stream::{self, BoxStream, Stream, StreamExt},
};
use std::{
    collections::VecDeque,
    io::{self, Write},
    pin::Pin,
    sync::{Arc, Mutex, Weak},
    task::{Context, Poll, Waker},
};

// Re-exports for basic input event types (owned by iocraft; see `crate::event`).
pub use crate::event::{
    KeyCode, KeyEventKind, KeyModifiers, MediaKeyCode, ModifierKeyCode, MouseButton, MouseEventKind,
};

/// An event fired when a key is pressed.
#[non_exhaustive]
#[derive(Clone, Debug)]
pub struct KeyEvent {
    /// A code indicating the key that was pressed.
    pub code: KeyCode,

    /// The modifiers that were active when the key was pressed.
    pub modifiers: KeyModifiers,

    /// Whether the key was pressed or released.
    pub kind: KeyEventKind,
}

impl KeyEvent {
    /// Creates a new `KeyEvent`.
    pub fn new(kind: KeyEventKind, code: KeyCode) -> Self {
        Self {
            code,
            modifiers: KeyModifiers::empty(),
            kind,
        }
    }
}

/// An event fired when the mouse is moved, clicked, scrolled, etc. in fullscreen mode.
#[non_exhaustive]
#[derive(Clone, Debug)]
pub struct FullscreenMouseEvent {
    /// The modifiers that were active when the event occurred.
    pub modifiers: KeyModifiers,

    /// The column that the event occurred on.
    pub column: u16,

    /// The row that the event occurred on.
    pub row: u16,

    /// The kind of mouse event.
    pub kind: MouseEventKind,
}

impl FullscreenMouseEvent {
    /// Creates a new `FullscreenMouseEvent`.
    pub fn new(kind: MouseEventKind, column: u16, row: u16) -> Self {
        Self {
            modifiers: KeyModifiers::empty(),
            column,
            row,
            kind,
        }
    }
}

/// An event fired by the terminal.
#[non_exhaustive]
#[derive(Clone, Debug)]
pub enum TerminalEvent {
    /// A key event, fired when a key is pressed.
    Key(KeyEvent),
    /// A mouse event, fired when the mouse is moved, clicked, scrolled, etc. in fullscreen mode.
    FullscreenMouse(FullscreenMouseEvent),
    /// A resize event, fired when the terminal is resized.
    Resize(u16, u16),
    /// A bracketed paste, fired when the terminal delivers pasted text in one chunk in raw mode.
    /// Needs to be enabled with `enable_bracketed_paste`.
    BracketedPaste(String),
    /// Fired when the terminal gains focus.
    /// Needs to be enabled with `enable_focus_change`.
    FocusGained,
    /// Fired when the terminal loses focus.
    /// Needs to be enabled with `enable_focus_change`.
    FocusLost,
}

struct TerminalEventsInner {
    pending: VecDeque<TerminalEvent>,
    waker: Option<Waker>,
}

/// A stream of terminal events.
pub struct TerminalEvents {
    inner: Arc<Mutex<TerminalEventsInner>>,
}

impl Stream for TerminalEvents {
    type Item = TerminalEvent;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context) -> Poll<Option<Self::Item>> {
        let mut inner = self.inner.lock().unwrap();
        if let Some(event) = inner.pending.pop_front() {
            Poll::Ready(Some(event))
        } else {
            inner.waker = Some(cx.waker().clone());
            Poll::Pending
        }
    }
}

pub(crate) struct MockTerminalOutputStream {
    inner: mpsc::UnboundedReceiver<Canvas>,
}

impl Stream for MockTerminalOutputStream {
    type Item = Canvas;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context) -> Poll<Option<Self::Item>> {
        self.inner.poll_next_unpin(cx)
    }
}

/// Used to provide the configuration for a mock terminal which can be used for testing.
///
/// This can be passed to [`ElementExt::mock_terminal_render_loop`](crate::ElementExt::mock_terminal_render_loop) for testing your dynamic components.
#[non_exhaustive]
pub struct MockTerminalConfig {
    /// The events to be emitted by the mock terminal.
    pub events: BoxStream<'static, TerminalEvent>,
}

impl MockTerminalConfig {
    /// Creates a new `MockTerminalConfig` with the given event stream.
    pub fn with_events<T: Stream<Item = TerminalEvent> + Send + 'static>(events: T) -> Self {
        Self {
            events: events.boxed(),
        }
    }
}

impl Default for MockTerminalConfig {
    fn default() -> Self {
        Self {
            events: stream::pending().boxed(),
        }
    }
}

struct MockTerminal {
    events: Arc<Mutex<BoxStream<'static, TerminalEvent>>>,
    output: mpsc::UnboundedSender<Canvas>,
}

impl MockTerminal {
    fn new(config: MockTerminalConfig) -> (Self, MockTerminalOutputStream) {
        let (output_tx, output_rx) = mpsc::unbounded();
        let output = MockTerminalOutputStream { inner: output_rx };
        (
            Self {
                events: Arc::new(Mutex::new(config.events.chain(stream::pending()).boxed())),
                output: output_tx,
            },
            output,
        )
    }
}

impl TerminalBackend for MockTerminal {
    fn clear_canvas(&mut self) -> io::Result<()> {
        Ok(())
    }

    fn write_canvas(&mut self, _prev: Option<&Canvas>, canvas: &Canvas) -> io::Result<()> {
        let _ = self.output.unbounded_send(canvas.clone());
        Ok(())
    }

    fn print_above(&mut self, _messages: &[Passthrough<'_>]) -> io::Result<()> {
        // The mock terminal discards passthrough output.
        Ok(())
    }

    fn event_stream(&mut self) -> io::Result<BoxStream<'static, io::Result<TerminalEvent>>> {
        let events = Arc::clone(&self.events);
        Ok(
            stream::poll_fn(move |cx| events.lock().unwrap().poll_next_unpin(cx))
                .map(Ok)
                .boxed(),
        )
    }
}

pub(crate) struct Terminal<'a> {
    inner: Box<dyn TerminalBackend + 'a>,
    event_stream: Option<BoxStream<'static, io::Result<TerminalEvent>>>,
    subscribers: Vec<Weak<Mutex<TerminalEventsInner>>>,
    received_ctrl_c: bool,
    ignore_ctrl_c: bool,
    pending_restore: Option<PendingRestore>,
}

// Restoration still owed after a suspension whose restore failed, so it can be retried.
struct PendingRestore {
    resume: bool,
    reopen_input: bool,
}

impl<'a> Terminal<'a> {
    /// Builds a terminal from an arbitrary [`TerminalBackend`].
    pub fn with_backend(backend: Box<dyn TerminalBackend + 'a>) -> Self {
        Self {
            inner: backend,
            event_stream: None,
            subscribers: Vec::new(),
            received_ctrl_c: false,
            ignore_ctrl_c: false,
            pending_restore: None,
        }
    }

    /// Builds a terminal using the built-in backend, rendering to `output`
    /// (with the other stream available for passthrough writes).
    pub fn new(
        stdout: Box<dyn Write + Send + 'a>,
        stderr: Box<dyn Write + Send + 'a>,
        output: Output,
    ) -> io::Result<Self> {
        Ok(Self::with_backend(new_terminal_backend(
            stdout, stderr, output,
        )?))
    }

    pub fn enable_mouse_capture(&mut self) -> io::Result<()> {
        self.inner.set_mouse_capture(true)
    }

    pub fn disable_mouse_capture(&mut self) -> io::Result<()> {
        self.inner.set_mouse_capture(false)
    }

    pub fn enable_bracketed_paste(&mut self) -> io::Result<()> {
        self.inner.set_bracketed_paste(true)
    }

    pub fn disable_bracketed_paste(&mut self) -> io::Result<()> {
        self.inner.set_bracketed_paste(false)
    }

    pub fn enable_focus_change(&mut self) -> io::Result<()> {
        self.inner.set_focus_change(true)
    }

    pub fn disable_focus_change(&mut self) -> io::Result<()> {
        self.inner.set_focus_change(false)
    }

    pub fn set_fullscreen(&mut self, enabled: bool) -> io::Result<()> {
        self.inner.set_fullscreen(enabled)
    }

    // Fails without running `work` if the terminal can't be released or an earlier restore still
    // fails.
    pub async fn suspend<T>(&mut self, work: impl Future<Output = T>) -> io::Result<T> {
        self.restore()?;
        let _suspension = Suspension::begin(self)?;
        Ok(work.await)
    }

    fn release(&mut self) -> io::Result<()> {
        self.pending_restore = Some(PendingRestore {
            resume: true,
            reopen_input: self.event_stream.take().is_some(),
        });
        self.inner.suspend()
    }

    pub fn restore(&mut self) -> io::Result<()> {
        let Some(pending) = &mut self.pending_restore else {
            return Ok(());
        };
        if pending.resume {
            self.inner.resume()?;
            pending.resume = false;
        }
        let reopen_input = pending.reopen_input;
        if reopen_input {
            self.event_stream = Some(self.inner.event_stream()?);
        }
        self.pending_restore = None;
        if reopen_input {
            // A resize read before the handoff may have been dropped with the old stream, so
            // subscribers can't be assumed to know the current size.
            self.refresh_size();
            if let Some((width, height)) = self.size() {
                self.dispatch_event(TerminalEvent::Resize(width, height));
            }
        }
        Ok(())
    }

    pub fn ignore_ctrl_c(&mut self) {
        self.ignore_ctrl_c = true;
    }

    pub fn refresh_size(&mut self) {
        self.inner.refresh_size()
    }

    pub fn size(&self) -> Option<(u16, u16)> {
        self.inner.size()
    }

    pub fn clear_canvas(&mut self) -> io::Result<()> {
        self.inner.clear_canvas()
    }

    pub fn write_canvas(&mut self, prev: Option<&Canvas>, canvas: &Canvas) -> io::Result<()> {
        self.inner.write_canvas(prev, canvas)
    }

    pub fn received_ctrl_c(&self) -> bool {
        self.received_ctrl_c
    }

    /// Emits passthrough output above the rendered canvas (used by `use_output`).
    pub fn print_above(&mut self, messages: &[Passthrough<'_>]) -> io::Result<()> {
        self.inner.print_above(messages)
    }

    /// Wraps a series of terminal updates in a synchronized update block, making sure to end the
    /// synchronized update even if there is an error or panic.
    /// If ending the synchronized update fails, its error is returned unless the update itself
    /// already failed.
    pub fn synchronized_update<F>(&mut self, f: F) -> io::Result<()>
    where
        F: FnOnce(&mut Self) -> io::Result<()>,
    {
        let mut t = SynchronizedUpdate::begin(self)?;
        let result = f(t.inner.as_deref_mut().unwrap());
        result.and(t.finish())
    }

    pub async fn wait(&mut self) -> io::Result<()> {
        while let Some(event_stream) = &mut self.event_stream {
            let Some(event) = event_stream.next().await else {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "terminal event stream ended",
                ));
            };
            let event = event?;
            if !self.ignore_ctrl_c {
                if let TerminalEvent::Key(KeyEvent {
                    code: KeyCode::Char('c'),
                    kind: KeyEventKind::Press,
                    modifiers: KeyModifiers::CONTROL,
                }) = event
                {
                    self.received_ctrl_c = true;
                }
                if self.received_ctrl_c {
                    return Ok(());
                }
            }
            self.dispatch_event(event);
        }
        pending().await
    }

    fn dispatch_event(&mut self, event: TerminalEvent) {
        self.subscribers.retain(|subscriber| {
            let Some(subscriber) = subscriber.upgrade() else {
                return false;
            };
            let waker = {
                let mut subscriber = subscriber.lock().unwrap();
                subscriber.pending.push_back(event.clone());
                subscriber.waker.take()
            };
            if let Some(waker) = waker {
                waker.wake();
            }
            true
        });
    }

    pub fn events(&mut self) -> io::Result<TerminalEvents> {
        if self.event_stream.is_none() {
            if let Some(pending) = &mut self.pending_restore {
                pending.reopen_input = true;
            } else {
                self.event_stream = Some(self.inner.event_stream()?);
            }
        }
        let inner = Arc::new(Mutex::new(TerminalEventsInner {
            pending: VecDeque::new(),
            waker: None,
        }));
        self.subscribers.push(Arc::downgrade(&inner));
        Ok(TerminalEvents { inner })
    }
}

impl Terminal<'static> {
    pub fn mock(config: MockTerminalConfig) -> (Self, MockTerminalOutputStream) {
        let (term, output_stream) = MockTerminal::new(config);
        (Self::with_backend(Box::new(term)), output_stream)
    }

    #[cfg(test)]
    pub(crate) fn mock_with_event_error(error: io::Error) -> Self {
        let (mut terminal, _output) = Self::mock(MockTerminalConfig::default());
        terminal.event_stream = Some(stream::once(async move { Err(error) }).boxed());
        terminal
    }
}

/// Synchronized update terminal guard.
/// Begins a frame on creation, ends it when dropped (even on error or panic).
pub(crate) struct SynchronizedUpdate<'a, 'b> {
    inner: Option<&'a mut Terminal<'b>>,
}

impl<'a, 'b> SynchronizedUpdate<'a, 'b> {
    pub fn begin(terminal: &'a mut Terminal<'b>) -> io::Result<Self> {
        terminal.inner.begin_frame()?;
        Ok(Self {
            inner: Some(terminal),
        })
    }

    fn finish(mut self) -> io::Result<()> {
        self.inner.take().unwrap().inner.end_frame()
    }
}

impl Drop for SynchronizedUpdate<'_, '_> {
    fn drop(&mut self) {
        if let Some(inner) = self.inner.as_deref_mut() {
            let _ = inner.inner.end_frame();
        }
    }
}

struct Suspension<'a, 'b>(&'a mut Terminal<'b>);

impl<'a, 'b> Suspension<'a, 'b> {
    fn begin(terminal: &'a mut Terminal<'b>) -> io::Result<Self> {
        let suspension = Self(terminal);
        suspension.0.release()?;
        Ok(suspension)
    }
}

impl Drop for Suspension<'_, '_> {
    fn drop(&mut self) {
        let _ = self.0.restore();
    }
}

#[cfg(test)]
mod suspension_tests {
    use super::*;
    use futures::{future, FutureExt};

    type Calls = Arc<Mutex<Vec<&'static str>>>;

    struct RecordDrop(Calls, &'static str);

    impl Drop for RecordDrop {
        fn drop(&mut self) {
            self.0.lock().unwrap().push(self.1);
        }
    }

    #[derive(Default)]
    struct Backend {
        calls: Calls,
        failure: Arc<Mutex<&'static str>>,
        reported_size: Arc<Mutex<Option<(u16, u16)>>>,
        size: Option<(u16, u16)>,
    }

    impl Backend {
        fn call(&self, method: &'static str) -> io::Result<()> {
            let mut calls = self.calls.lock().unwrap();
            let fails = *self.failure.lock().unwrap() == method && !calls.is_empty();
            calls.push(method);
            if fails {
                Err(io::Error::other(method))
            } else {
                Ok(())
            }
        }
    }

    impl TerminalBackend for Backend {
        fn refresh_size(&mut self) {
            self.size = *self.reported_size.lock().unwrap();
        }

        fn size(&self) -> Option<(u16, u16)> {
            self.size
        }

        fn clear_canvas(&mut self) -> io::Result<()> {
            Ok(())
        }

        fn write_canvas(&mut self, _: Option<&Canvas>, _: &Canvas) -> io::Result<()> {
            Ok(())
        }

        fn print_above(&mut self, _: &[Passthrough<'_>]) -> io::Result<()> {
            Ok(())
        }

        fn suspend(&mut self) -> io::Result<()> {
            self.call("suspend")
        }

        fn resume(&mut self) -> io::Result<()> {
            self.call("resume")
        }

        fn event_stream(&mut self) -> io::Result<BoxStream<'static, io::Result<TerminalEvent>>> {
            self.call("events")?;
            let input = RecordDrop(Arc::clone(&self.calls), "drop input");
            Ok(stream::poll_fn(move |_| {
                let _ = &input;
                Poll::Pending
            })
            .boxed())
        }
    }

    #[test]
    fn suspension_releases_and_reclaims_input() {
        let complete = [
            "events",
            "drop input",
            "suspend",
            "editor",
            "resume",
            "events",
        ];
        let rolled_back = ["events", "drop input", "suspend", "resume", "events"];
        for (failure, expected) in [
            ("", &complete[..]),
            ("suspend", &rolled_back[..]),
            ("resume", &complete[..5]),
            ("events", &complete[..]),
            ("editor", &complete[..]),
        ] {
            let calls = Calls::default();
            let mut terminal = Terminal::with_backend(Box::new(Backend {
                calls: Arc::clone(&calls),
                failure: Arc::new(Mutex::new(failure)),
                ..Backend::default()
            }));
            terminal.events().unwrap();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                smol::block_on(terminal.suspend(async {
                    calls.lock().unwrap().push("editor");
                    assert_ne!(failure, "editor", "editor panicked");
                    "edited draft"
                }))
            }));
            match failure {
                "suspend" => assert_eq!(result.unwrap().unwrap_err().to_string(), failure),
                "editor" => assert!(result.is_err()),
                _ => assert_eq!(result.unwrap().unwrap(), "edited draft"),
            }
            assert_eq!(*calls.lock().unwrap(), expected);
        }
    }

    #[test]
    fn failed_restoration_can_be_retried() {
        for (failure, expected) in [
            (
                "resume",
                &[
                    "drop input",
                    "suspend",
                    "resume",
                    "resume",
                    "resume",
                    "events",
                ][..],
            ),
            (
                "events",
                &[
                    "drop input",
                    "suspend",
                    "resume",
                    "events",
                    "events",
                    "events",
                ][..],
            ),
        ] {
            let calls = Calls::default();
            let failing = Arc::new(Mutex::new(failure));
            let mut terminal = Terminal::with_backend(Box::new(Backend {
                calls: Arc::clone(&calls),
                failure: Arc::clone(&failing),
                reported_size: Arc::new(Mutex::new(Some((80, 24)))),
                ..Backend::default()
            }));
            let mut events = terminal.events().unwrap();
            let draft = smol::block_on(terminal.suspend(future::ready("edited draft")));
            assert_eq!(draft.unwrap(), "edited draft");

            let error = terminal.restore().unwrap_err();
            assert_eq!(error.to_string(), failure);
            assert!(events.next().now_or_never().is_none());

            *failing.lock().unwrap() = "";
            let mut new_events = terminal.events().unwrap();
            assert!(terminal.event_stream.is_none());
            terminal.restore().unwrap();
            assert!(terminal.event_stream.is_some());
            for events in [&mut events, &mut new_events] {
                assert!(matches!(
                    events.next().now_or_never(),
                    Some(Some(TerminalEvent::Resize(80, 24)))
                ));
            }
            assert_eq!(calls.lock().unwrap()[1..], *expected);
        }
    }

    #[test]
    fn first_subscription_during_restore_requests_input() {
        let calls = Calls::default();
        let failing = Arc::new(Mutex::new("resume"));
        let mut terminal = Terminal::with_backend(Box::new(Backend {
            calls: Arc::clone(&calls),
            failure: Arc::clone(&failing),
            ..Backend::default()
        }));
        smol::block_on(terminal.suspend(future::ready(()))).unwrap();

        let _events = terminal.events().unwrap();
        assert!(terminal.event_stream.is_none());
        *failing.lock().unwrap() = "";
        terminal.restore().unwrap();

        assert!(terminal.event_stream.is_some());
        assert_eq!(
            *calls.lock().unwrap(),
            ["suspend", "resume", "resume", "events"]
        );
    }

    #[test]
    fn suspension_finishes_an_earlier_failed_restore_first() {
        let calls = Calls::default();
        let failing = Arc::new(Mutex::new("events"));
        let mut terminal = Terminal::with_backend(Box::new(Backend {
            calls: Arc::clone(&calls),
            failure: Arc::clone(&failing),
            ..Backend::default()
        }));
        terminal.events().unwrap();
        smol::block_on(terminal.suspend(future::ready(()))).unwrap();

        let error = smol::block_on(terminal.suspend(future::ready(()))).unwrap_err();
        assert_eq!(error.to_string(), "events");

        *failing.lock().unwrap() = "";
        smol::block_on(terminal.suspend(future::ready(()))).unwrap();
        assert!(terminal.event_stream.is_some());
        assert_eq!(
            calls.lock().unwrap()[1..],
            [
                "drop input",
                "suspend",
                "resume",
                "events",
                "events",
                "events",
                "drop input",
                "suspend",
                "resume",
                "events"
            ]
        );
    }

    #[test]
    fn dropping_suspension_drops_the_work_before_reopening_input() {
        let calls = Calls::default();
        let mut terminal = Terminal::with_backend(Box::new(Backend {
            calls: Arc::clone(&calls),
            ..Backend::default()
        }));
        terminal.events().unwrap();
        let work = RecordDrop(Arc::clone(&calls), "drop editor");
        let mut suspension = Box::pin(terminal.suspend(async move {
            let _work = work;
            future::pending::<()>().await;
        }));
        assert!(suspension.as_mut().now_or_never().is_none());
        assert_eq!(*calls.lock().unwrap(), ["events", "drop input", "suspend"]);
        drop(suspension);
        assert_eq!(
            *calls.lock().unwrap(),
            [
                "events",
                "drop input",
                "suspend",
                "drop editor",
                "resume",
                "events"
            ]
        );
    }

    #[test]
    fn suspension_dispatches_a_resize_on_resume() {
        let size = Arc::new(Mutex::new(Some((100, 24))));
        let mut terminal = Terminal::with_backend(Box::new(Backend {
            reported_size: Arc::clone(&size),
            size: Some((100, 24)),
            ..Backend::default()
        }));
        let mut events = terminal.events().unwrap();
        smol::block_on(terminal.suspend(async { *size.lock().unwrap() = Some((60, 14)) })).unwrap();
        assert!(matches!(
            events.next().now_or_never(),
            Some(Some(TerminalEvent::Resize(60, 14)))
        ));
    }

    #[test]
    fn suspension_redelivers_a_resize_dropped_with_the_input_stream() {
        let size = Arc::new(Mutex::new(Some((100, 24))));
        let mut terminal = Terminal::with_backend(Box::new(Backend {
            reported_size: Arc::clone(&size),
            size: Some((100, 24)),
            ..Backend::default()
        }));
        let mut events = terminal.events().unwrap();
        // The render loop refreshes the cached size before the queued resize event is read.
        *size.lock().unwrap() = Some((60, 14));
        terminal.refresh_size();
        smol::block_on(terminal.suspend(future::ready(()))).unwrap();
        assert!(matches!(
            events.next().now_or_never(),
            Some(Some(TerminalEvent::Resize(60, 14)))
        ));
    }
}

#[cfg(test)]
#[test]
fn mock_events_survive_reopening_input() {
    use futures::FutureExt;

    let input = stream::iter([TerminalEvent::Resize(80, 24)]);
    let (mut mock, _) = MockTerminal::new(MockTerminalConfig::with_events(input));
    drop(mock.event_stream().unwrap());
    let mut events = mock.event_stream().unwrap();
    assert!(matches!(
        events.next().now_or_never(),
        Some(Some(Ok(TerminalEvent::Resize(80, 24))))
    ));
}

#[cfg(test)]
#[test]
fn subscriber_can_read_the_event_during_wake() {
    use futures::FutureExt;
    use std::task::Wake;

    struct ReadOnWake {
        subscriber: Arc<Mutex<TerminalEventsInner>>,
        received: Mutex<Option<TerminalEvent>>,
    }

    impl Wake for ReadOnWake {
        fn wake(self: Arc<Self>) {
            *self.received.lock().unwrap() = self
                .subscriber
                .try_lock()
                .ok()
                .and_then(|mut subscriber| subscriber.pending.pop_front());
        }
    }

    let event = TerminalEvent::Key(KeyEvent::new(KeyEventKind::Press, KeyCode::Enter));
    let (mut terminal, _) = Terminal::mock(MockTerminalConfig::with_events(stream::iter([event])));
    let mut subscriber = terminal.events().unwrap();
    let read = Arc::new(ReadOnWake {
        subscriber: Arc::clone(&subscriber.inner),
        received: Mutex::new(None),
    });
    let waker = Waker::from(Arc::clone(&read));
    assert!(Pin::new(&mut subscriber)
        .poll_next(&mut Context::from_waker(&waker))
        .is_pending());
    let _ = terminal.wait().now_or_never();
    assert!(matches!(
        read.received.lock().unwrap().as_ref(),
        Some(TerminalEvent::Key(KeyEvent {
            code: KeyCode::Enter,
            ..
        }))
    ));
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::prelude::*;
    use std::{
        io::{BufWriter, Read, Write},
        os::unix::net::UnixStream,
    };

    struct BufferedBackend(BufWriter<UnixStream>);

    impl TerminalBackend for BufferedBackend {
        fn clear_canvas(&mut self) -> io::Result<()> {
            self.0.write_all(b"\r")
        }

        fn write_canvas(&mut self, _prev: Option<&Canvas>, canvas: &Canvas) -> io::Result<()> {
            write!(self.0, "{canvas}")
        }

        fn print_above(&mut self, messages: &[Passthrough<'_>]) -> io::Result<()> {
            for message in messages {
                self.0.write_all(message.content.as_bytes())?;
                if message.newline {
                    self.0.write_all(b"\n")?;
                }
            }
            Ok(())
        }

        fn event_stream(&mut self) -> io::Result<BoxStream<'static, io::Result<TerminalEvent>>> {
            Ok(Box::pin(stream::pending()))
        }

        fn end_frame(&mut self) -> io::Result<()> {
            self.0.flush()
        }
    }

    fn buffered_terminal(writer: UnixStream) -> Terminal<'static> {
        Terminal::with_backend(Box::new(BufferedBackend(BufWriter::with_capacity(
            1024, writer,
        ))))
    }

    #[test]
    fn test_end_frame_reports_buffered_write_failure() {
        let (writer, reader) = UnixStream::pair().unwrap();
        drop(reader);
        let mut terminal = buffered_terminal(writer);
        let canvas = element!(Text(content: "frame")).render(None);
        let result =
            terminal.synchronized_update(|terminal| terminal.inner.write_canvas(None, &canvas));
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::BrokenPipe);
    }

    #[test]
    fn test_update_error_takes_precedence_over_flush_failure() {
        let (writer, reader) = UnixStream::pair().unwrap();
        drop(reader);
        let mut terminal = buffered_terminal(writer);
        let canvas = element!(Text(content: "frame")).render(None);
        let result = terminal.synchronized_update(|terminal| {
            terminal.inner.write_canvas(None, &canvas)?;
            Err(io::Error::from(io::ErrorKind::InvalidData))
        });
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn test_panicking_update_still_flushes_before_terminal_drop() {
        let (writer, mut reader) = UnixStream::pair().unwrap();
        reader
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let mut terminal = buffered_terminal(writer);
        let canvas = element!(Text(content: "frame")).render(None);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            terminal.synchronized_update(|terminal| {
                terminal.inner.write_canvas(None, &canvas)?;
                panic!("frame interrupted");
            })
        }));
        assert!(result.is_err());
        let mut bytes = [0; 6];
        reader.read_exact(&mut bytes).unwrap();
        assert_eq!(&bytes, b"frame\n");
    }
}
