//! The [`TerminalBackend`] trait: iocraft's seam between the renderer and a
//! concrete terminal.
//!
//! To replace crossterm, implement [`TerminalBackend`] for your terminal library
//! and pass an instance to
//! [`element.render_loop().backend(backend)`](crate::RenderLoopFuture::backend).
//! Set `default-features = false` on your `iocraft` dependency to omit crossterm
//! entirely.
//!
//! For one-shot output, use [`ElementExt::render`](crate::ElementExt::render)
//! to get a [`Canvas`] you can pass to your own renderer.
//! [`ElementExt::print`](crate::ElementExt::print) doesn't use your custom
//! backend; it prints plain text when crossterm is disabled.
//!
use crate::{canvas::Canvas, element::Output, terminal::TerminalEvent};
use futures::stream::BoxStream;
use std::{borrow::Cow, io};

#[cfg(not(feature = "crossterm"))]
use std::io::Write;

#[cfg(feature = "crossterm")]
mod crossterm;

#[cfg(feature = "crossterm")]
pub(crate) use crossterm::{default_terminal_size, default_terminal_write, new_terminal_backend};

#[cfg(not(feature = "crossterm"))]
pub(crate) fn new_terminal_backend<'a>(
    _stdout: Box<dyn Write + Send + 'a>,
    _stderr: Box<dyn Write + Send + 'a>,
    _output: Output,
) -> io::Result<Box<dyn TerminalBackend + 'a>> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "no terminal backend is enabled; enable the `crossterm` feature",
    ))
}

#[cfg(not(feature = "crossterm"))]
pub(crate) fn default_terminal_size() -> io::Result<(u16, u16)> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "terminal size is unavailable without a terminal backend",
    ))
}

#[cfg(not(feature = "crossterm"))]
pub(crate) fn default_terminal_write<W: Write>(canvas: &Canvas, writer: W) -> io::Result<()> {
    let _ = (canvas, writer);
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "terminal output is unavailable without a terminal backend",
    ))
}

/// A single chunk of passthrough output to be emitted *above* the rendered UI
/// via [`use_output`](crate::hooks::UseOutput).
///
/// The backend decides how to place this relative to the rendered canvas. ANSI
/// backends move the cursor above the canvas, write the text, and reflow; a
/// grid backend might insert scrollback lines. The backend also chooses the
/// line terminator (e.g. `\r\n` in raw mode) and must translate newlines
/// embedded in the content to it.
#[derive(Clone, Debug)]
pub struct Passthrough<'a> {
    /// Which standard stream this text should be written to.
    pub stream: Output,
    /// The text to write. May contain embedded newlines. When
    /// [`newline`](Self::newline) is `false` it never ends with one:
    /// `use_output` normalizes a trailing newline into the flag so that the
    /// backend picks the line terminator.
    pub content: Cow<'a, str>,
    /// Whether to terminate the text with a newline.
    pub newline: bool,
}

/// A rendering and input backend for iocraft's terminal render loop.
///
/// Implementations must be [`Send`] so the render loop can move across threads.
/// The trait is object-safe and used as `Box<dyn TerminalBackend>`.
///
/// Most methods mirror a single terminal capability. Rendering is expressed in
/// terms of [`Canvas`] rather than raw bytes, so a backend is free to diff and
/// emit ANSI (as `CrosstermBackend` does) or to push cells directly into a
/// grid.
pub trait TerminalBackend: Send {
    /// Queries the current terminal size as `(columns, rows)` outside an
    /// active render loop.
    ///
    /// Backends which cannot query a terminal without an active instance may
    /// leave the default implementation. This associated function does not
    /// affect object safety because it is only available on concrete types.
    fn query_size() -> io::Result<(u16, u16)>
    where
        Self: Sized,
    {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "terminal size is unavailable from this backend",
        ))
    }

    /// Writes a single canvas to a terminal outside an active render loop.
    ///
    /// This is the one-shot counterpart to [`write_canvas`](Self::write_canvas)
    /// and should include any final line ending expected by normal terminal
    /// output. Backends which only support render loops may leave the default
    /// implementation.
    fn write_once<W: io::Write>(canvas: &Canvas, writer: W) -> io::Result<()>
    where
        Self: Sized,
    {
        let _ = (canvas, writer);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "one-shot terminal output is unavailable from this backend",
        ))
    }

    /// Re-samples the terminal size. Called once per frame before rendering.
    ///
    /// The default implementation does nothing, for backends with a fixed or
    /// externally-driven size.
    fn refresh_size(&mut self) {}

    /// The most recently sampled size as `(columns, rows)`, or `None` if
    /// unknown.
    fn size(&self) -> Option<(u16, u16)> {
        None
    }

    /// Enables or disables fullscreen presentation. Idempotent.
    ///
    /// ANSI backends typically implement this with the alternate screen.
    /// Backends without a fullscreen concept may leave the default no-op.
    fn set_fullscreen(&mut self, enabled: bool) -> io::Result<()> {
        let _ = enabled;
        Ok(())
    }

    /// Enables or disables mouse event reporting. Idempotent.
    ///
    /// The default implementation is a no-op, for backends without mouse
    /// support.
    fn set_mouse_capture(&mut self, enabled: bool) -> io::Result<()> {
        let _ = enabled;
        Ok(())
    }

    /// Enables or disables bracketed paste event reporting. Idempotent.
    ///
    /// The default implementation is a no-op.
    fn set_bracketed_paste(&mut self, enabled: bool) -> io::Result<()> {
        let _ = enabled;
        Ok(())
    }

    /// Enables or disables terminal focus change event reporting. Idempotent.
    ///
    /// The default implementation is a no-op.
    fn set_focus_change(&mut self, enabled: bool) -> io::Result<()> {
        let _ = enabled;
        Ok(())
    }

    /// Brackets the start of a frame so partial updates aren't shown (e.g. a
    /// DEC 2026 synchronized update on ANSI terminals).
    ///
    /// Called once per frame, paired with [`end_frame`](Self::end_frame).
    /// Backends that never tear may leave this as the default no-op.
    fn begin_frame(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Brackets the end of a frame. See [`begin_frame`](Self::begin_frame).
    fn end_frame(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Returns the terminal to its normal state so that another program can use it, such as an
    /// interactive editor. Paired with [`resume`](Self::resume).
    ///
    /// Any active input event stream is dropped before suspension and requested again after
    /// [`resume`](Self::resume). The default implementation is a no-op.
    fn suspend(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Prepares the terminal for rendering again after [`suspend`](Self::suspend). The next
    /// [`write_canvas`](Self::write_canvas) call has no previous canvas to diff against.
    ///
    /// The default implementation is a no-op.
    fn resume(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Erases the previously rendered canvas from the display.
    fn clear_canvas(&mut self) -> io::Result<()>;

    /// Renders `canvas`, diffing against `prev` when it is supplied.
    fn write_canvas(&mut self, prev: Option<&Canvas>, canvas: &Canvas) -> io::Result<()>;

    /// Emits passthrough output above the rendered canvas, preserving the UI
    /// beneath it.
    ///
    /// The whole batch queued since the last call is passed at once so the
    /// backend can sequence stdout/stderr writes and any cursor bookkeeping in
    /// one pass.
    fn print_above(&mut self, messages: &[Passthrough<'_>]) -> io::Result<()>;

    /// Returns a stream of input events, enabling input (and, for terminal
    /// backends, raw mode) if it isn't already.
    fn event_stream(&mut self) -> io::Result<BoxStream<'static, io::Result<TerminalEvent>>>;
}
