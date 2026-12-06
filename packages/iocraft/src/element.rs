use crate::{
    any_key::AnyKey,
    backend::{default_terminal_size, default_terminal_write, TerminalBackend},
    component::{Component, ComponentHelper, ComponentHelperExt},
    mock_terminal_render_loop,
    props::AnyProps,
    render, terminal_render_loop, Canvas, MockTerminalConfig, Terminal,
};
use futures::Stream;
use std::{
    fmt::Debug,
    future::Future,
    hash::Hash,
    io::{self, stderr, stdout, IsTerminal, LineWriter, Write},
    pin::Pin,
    sync::Arc,
};

/// Used by the `element!` macro to extend a collection with elements.
#[doc(hidden)]
pub trait ExtendWithElements<T>: Sized {
    fn extend_with_elements<E: Extend<T>>(self, dest: &mut E);
}

impl<'a, T, U> ExtendWithElements<T> for Element<'a, U>
where
    U: ElementType + 'a,
    T: From<Element<'a, U>>,
{
    fn extend_with_elements<E: Extend<T>>(self, dest: &mut E) {
        dest.extend([self.into()]);
    }
}

impl<'a> ExtendWithElements<AnyElement<'a>> for AnyElement<'a> {
    fn extend_with_elements<E: Extend<AnyElement<'a>>>(self, dest: &mut E) {
        dest.extend([self]);
    }
}

impl<T, U, I> ExtendWithElements<T> for I
where
    I: IntoIterator<Item = U>,
    U: Into<T>,
{
    fn extend_with_elements<E: Extend<T>>(self, dest: &mut E) {
        dest.extend(self.into_iter().map(|e| e.into()));
    }
}

/// Used by the `element!` macro to extend a collection with elements.
#[doc(hidden)]
pub fn extend_with_elements<T, U, E>(dest: &mut T, elements: U)
where
    T: Extend<E>,
    U: ExtendWithElements<E>,
{
    elements.extend_with_elements(dest);
}

/// Used to identify an element within the scope of its parent. This is used to minimize the number
/// of times components are destroyed and recreated from render-to-render.
#[derive(Clone, Hash, PartialEq, Eq, Debug)]
pub struct ElementKey(Arc<Box<dyn AnyKey + Send + Sync>>);

impl ElementKey {
    /// Constructs a new key.
    pub fn new<K: Debug + Hash + Eq + Send + Sync + 'static>(key: K) -> Self {
        Self(Arc::new(Box::new(key)))
    }
}

/// An element is a description of an uninstantiated component, including its key and properties.
#[derive(Clone)]
pub struct Element<'a, T: ElementType + 'a> {
    /// The key of the element.
    pub key: ElementKey,
    /// The properties of the element.
    pub props: T::Props<'a>,
}

/// A trait implemented by all element types to define the properties that can be passed to them.
///
/// This trait is automatically implemented for all types that implement [`Component`].
pub trait ElementType {
    /// The type of the properties that can be passed to the element.
    type Props<'a>
    where
        Self: 'a;
}

/// A type-erased element that can be created from any [`Element`].
pub struct AnyElement<'a> {
    key: ElementKey,
    props: AnyProps<'a>,
    helper: Box<dyn ComponentHelperExt>,
}

impl<'a, T> Element<'a, T>
where
    T: Component + 'a,
{
    /// Converts the element into an [`AnyElement`].
    pub fn into_any(self) -> AnyElement<'a> {
        self.into()
    }
}

impl<'a, T> From<Element<'a, T>> for AnyElement<'a>
where
    T: Component + 'a,
{
    fn from(e: Element<'a, T>) -> Self {
        Self {
            key: e.key,
            props: AnyProps::owned(e.props),
            helper: ComponentHelper::<T>::boxed(),
        }
    }
}

impl<'a, 'b: 'a, T> From<&'a mut Element<'b, T>> for AnyElement<'a>
where
    T: Component,
{
    fn from(e: &'a mut Element<'b, T>) -> Self {
        Self {
            key: e.key.clone(),
            props: AnyProps::borrowed(&mut e.props),
            helper: ComponentHelper::<T>::boxed(),
        }
    }
}

impl<'a, 'b: 'a> From<&'a mut AnyElement<'b>> for AnyElement<'b> {
    fn from(e: &'a mut AnyElement<'b>) -> Self {
        Self {
            key: e.key.clone(),
            props: e.props.borrow(),
            helper: e.helper.copy(),
        }
    }
}

mod private {
    use super::*;

    pub trait Sealed {}
    impl Sealed for AnyElement<'_> {}
    impl Sealed for &mut AnyElement<'_> {}
    impl<T> Sealed for Element<'_, T> where T: Component {}
    impl<T> Sealed for &mut Element<'_, T> where T: Component {}
}

/// Renders `el` sized to the terminal width when `is_terminal` is true and the
/// terminal size can be determined, writing ANSI escape codes. When no terminal
/// backend is compiled in, it is written unstyled, without width constraints. A
/// genuine failure to query the size of a real terminal is propagated.
fn write_sized_or_plain<E: ElementExt, W: Write>(
    el: &mut E,
    w: W,
    is_terminal: bool,
) -> io::Result<()> {
    write_sized_or_plain_with(el, w, is_terminal, default_terminal_size)
}

/// Core of [`write_sized_or_plain`] with the size source injected, so the
/// fallback-vs-propagate logic can be tested without a real terminal.
fn write_sized_or_plain_with<E: ElementExt, W: Write>(
    el: &mut E,
    w: W,
    is_terminal: bool,
    size: impl FnOnce() -> io::Result<(u16, u16)>,
) -> io::Result<()> {
    if is_terminal {
        match size() {
            Ok((width, _)) => {
                let canvas = el.render(Some(width as _));
                return default_terminal_write(&canvas, w);
            }
            // No backend is compiled in to report a size; fall back to plain,
            // unconstrained output rather than failing.
            Err(e) if e.kind() == io::ErrorKind::Unsupported => {}
            // The terminal exists but its size couldn't be determined; surface
            // it, matching the pre-backend behavior.
            Err(e) => return Err(e),
        }
    }
    el.write(w)
}

/// A trait implemented by all element types, providing methods for common operations on them.
pub trait ElementExt: private::Sealed + Sized {
    /// Returns the key of the element.
    fn key(&self) -> &ElementKey;

    #[doc(hidden)]
    fn props_mut(&mut self) -> AnyProps<'_>;

    #[doc(hidden)]
    fn helper(&self) -> Box<dyn ComponentHelperExt>;

    /// Renders the element into a canvas.
    fn render(&mut self, max_width: Option<usize>) -> Canvas;

    /// Returns the element's `(width, height)` in cells after component updates and layout,
    /// without allocating a canvas or drawing.
    fn measure(&mut self, max_width: Option<usize>) -> (usize, usize) {
        crate::render::measure(self, max_width)
    }

    /// Renders the element into a string.
    ///
    /// Note that unlike [`std::fmt::Display`] and [`std::string::ToString`], this method requires
    /// the element to be mutable, as it's possible for the properties of the element to change
    /// during rendering.
    fn to_string(&mut self) -> String {
        self.render(None).to_string()
    }

    /// Renders the element and prints it to stdout.
    fn print(&mut self) {
        self.write_to_is_terminal(stdout()).unwrap();
    }

    /// Renders the element and prints it to stderr.
    fn eprint(&mut self) {
        self.write_to_is_terminal(stderr()).unwrap();
    }

    /// Renders the element and writes it to the given writer.
    fn write<W: Write>(&mut self, w: W) -> io::Result<()> {
        let canvas = self.render(None);
        canvas.write(w)
    }

    /// Renders the element and writes it to the given file descriptor. If the file descriptor
    /// is a TTY, the canvas will be rendered based on its size, with ANSI escape codes. When no
    /// terminal backend is compiled in, the output is written unstyled, without width
    /// constraints.
    #[cfg(unix)]
    fn write_to_fd<F: Write + std::os::fd::AsFd>(&mut self, fd: F) -> io::Result<()> {
        let is_terminal = fd.as_fd().is_terminal();
        write_sized_or_plain(self, fd, is_terminal)
    }

    /// Renders the element and writes it to the given writer also implementing
    /// [`IsTerminal`](std::io::IsTerminal). If the writer is a terminal, the canvas will be
    /// rendered based on its size, with ANSI escape codes. When no terminal backend is compiled
    /// in, the output is written unstyled, without width constraints.
    fn write_to_is_terminal<W: Write + IsTerminal>(&mut self, w: W) -> io::Result<()> {
        let is_terminal = w.is_terminal();
        write_sized_or_plain(self, w, is_terminal)
    }

    /// Returns a future which renders the element in a loop, allowing it to be dynamic and
    /// interactive.
    ///
    /// This method should only be used when stdio is a TTY terminal. If for example, stdout is a
    /// file, this will probably not produce the desired result. You can determine whether stdout
    /// is a terminal with [`IsTerminal`](std::io::IsTerminal).
    ///
    /// The behavior of the render loop can be configured via the methods on the returned future
    /// before awaiting it.
    fn render_loop(&mut self) -> RenderLoopFuture<'_, Self> {
        RenderLoopFuture::new(self)
    }

    /// Renders the element in a loop using a mock terminal, allowing you to simulate terminal
    /// events for testing purposes.
    ///
    /// A stream of canvases is returned, allowing you to inspect the output of each render pass.
    ///
    /// # Example
    ///
    /// ```
    /// # use iocraft::prelude::*;
    /// # use futures::stream::StreamExt;
    /// # #[component]
    /// # fn MyTextInput() -> impl Into<AnyElement<'static>> {
    /// #     element!(View)
    /// # }
    /// async fn test_text_input() {
    ///     let actual = element!(MyTextInput)
    ///         .mock_terminal_render_loop(MockTerminalConfig::with_events(futures::stream::iter(
    ///             vec![
    ///                 TerminalEvent::Key(KeyEvent::new(KeyEventKind::Press, KeyCode::Char('f'))),
    ///                 TerminalEvent::Key(KeyEvent::new(KeyEventKind::Release, KeyCode::Char('f'))),
    ///                 TerminalEvent::Key(KeyEvent::new(KeyEventKind::Press, KeyCode::Char('o'))),
    ///                 TerminalEvent::Key(KeyEvent::new(KeyEventKind::Repeat, KeyCode::Char('o'))),
    ///                 TerminalEvent::Key(KeyEvent::new(KeyEventKind::Release, KeyCode::Char('o'))),
    ///             ],
    ///         )))
    ///         .map(|c| c.to_string())
    ///         .collect::<Vec<_>>()
    ///         .await;
    ///     let expected = vec!["\n", "foo\n"];
    ///     assert_eq!(actual, expected);
    /// }
    /// ```
    fn mock_terminal_render_loop(
        &mut self,
        config: MockTerminalConfig,
    ) -> impl Stream<Item = Canvas> {
        mock_terminal_render_loop(self, config)
    }

    /// Renders the element as fullscreen in a loop, allowing it to be dynamic and interactive.
    ///
    /// This method should only be used when stdio is a TTY terminal. If for example, stdout is a
    /// file, this will probably not produce the desired result. You can determine whether stdout
    /// is a terminal with [`IsTerminal`](std::io::IsTerminal).
    ///
    /// This is equivalent to `self.render_loop().fullscreen()`.
    fn fullscreen(&mut self) -> RenderLoopFuture<'_, Self> {
        self.render_loop().fullscreen()
    }
}

/// Specifies which handle to render the TUI to.
#[cfg_attr(not(feature = "unstable-output-streams"), doc(hidden))]
#[cfg_attr(docsrs, doc(cfg(feature = "unstable-output-streams")))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Output {
    /// Render to the stdout handle (default).
    #[default]
    Stdout,
    /// Render to the stderr handle.
    Stderr,
}

#[derive(Default)]
enum RenderLoopFutureState<'a, E: ElementExt> {
    #[default]
    Empty,
    Init {
        fullscreen: bool,
        mouse_capture: Option<bool>,
        bracketed_paste: Option<bool>,
        focus_change: Option<bool>,
        ignore_ctrl_c: bool,
        output: Output,
        stdout_writer: Option<Box<dyn Write + Send + 'a>>,
        stderr_writer: Option<Box<dyn Write + Send + 'a>>,
        backend: Option<Box<dyn TerminalBackend + 'a>>,
        element: &'a mut E,
    },
    Running(Pin<Box<dyn Future<Output = io::Result<()>> + Send + 'a>>),
}

/// A future that renders an element in a loop, allowing it to be dynamic and interactive.
///
/// This is created by the [`ElementExt::render_loop`] method.
///
/// Before awaiting the future, you can use its methods to configure its behavior.
pub struct RenderLoopFuture<'a, E: ElementExt + 'a> {
    state: RenderLoopFutureState<'a, E>,
}

impl<'a, E: ElementExt + 'a> RenderLoopFuture<'a, E> {
    pub(crate) fn new(element: &'a mut E) -> Self {
        Self {
            state: RenderLoopFutureState::Init {
                fullscreen: false,
                mouse_capture: None,
                bracketed_paste: None,
                focus_change: None,
                ignore_ctrl_c: false,
                output: Output::default(),
                stdout_writer: None,
                stderr_writer: None,
                backend: None,
                element,
            },
        }
    }

    /// Renders the element as fullscreen in a loop, allowing it to be dynamic and interactive.
    ///
    /// This method should only be used when stdio is a TTY terminal. If for example, stdout is a
    /// file, this will probably not produce the desired result. You can determine whether stdout
    /// is a terminal with [`IsTerminal`](std::io::IsTerminal).
    pub fn fullscreen(mut self) -> Self {
        match &mut self.state {
            RenderLoopFutureState::Init { fullscreen, .. } => {
                *fullscreen = true;
            }
            _ => panic!("fullscreen() must be called before polling the future"),
        }
        self
    }

    /// Enables mouse capture. By default, mouse capture is only enabled in fullscreen mode. Call
    /// this method to enable it in inline mode as well.
    pub fn enable_mouse_capture(mut self) -> Self {
        match &mut self.state {
            RenderLoopFutureState::Init { mouse_capture, .. } => {
                *mouse_capture = Some(true);
            }
            _ => panic!("enable_mouse_capture() must be called before polling the future"),
        }
        self
    }

    /// Disables mouse capture for fullscreen mode. By default, fullscreen mode enables mouse
    /// capture via crossterm's `EnableMouseCapture`. Call this method to opt out.
    pub fn disable_mouse_capture(mut self) -> Self {
        match &mut self.state {
            RenderLoopFutureState::Init { mouse_capture, .. } => {
                *mouse_capture = Some(false);
            }
            _ => panic!("disable_mouse_capture() must be called before polling the future"),
        }
        self
    }

    /// Enables bracketed paste in raw mode. Disabled by default.
    pub fn enable_bracketed_paste(mut self) -> Self {
        match &mut self.state {
            RenderLoopFutureState::Init {
                bracketed_paste, ..
            } => {
                *bracketed_paste = Some(true);
            }
            _ => panic!("enable_bracketed_paste() must be called before polling the future"),
        }
        self
    }

    /// Disables bracketed paste.
    pub fn disable_bracketed_paste(mut self) -> Self {
        match &mut self.state {
            RenderLoopFutureState::Init {
                bracketed_paste, ..
            } => {
                *bracketed_paste = Some(false);
            }
            _ => panic!("disable_bracketed_paste() must be called before polling the future"),
        }
        self
    }

    /// Enables terminal focus change events in raw mode. Disabled by default.
    pub fn enable_focus_change(mut self) -> Self {
        match &mut self.state {
            RenderLoopFutureState::Init { focus_change, .. } => {
                *focus_change = Some(true);
            }
            _ => panic!("enable_focus_change() must be called before polling the future"),
        }
        self
    }

    /// Disables terminal focus change events.
    pub fn disable_focus_change(mut self) -> Self {
        match &mut self.state {
            RenderLoopFutureState::Init { focus_change, .. } => {
                *focus_change = Some(false);
            }
            _ => panic!("disable_focus_change() must be called before polling the future"),
        }
        self
    }

    /// If the terminal is in raw mode, Ctrl-C presses will not trigger the usual interrupt
    /// signals. By default, if the terminal is in raw mode for any reason, iocraft will listen for
    /// Ctrl-C and stop the render loop in response. If you would like to prevent this behavior and
    /// implement your own handling for Ctrl-C, you can call this method.
    pub fn ignore_ctrl_c(mut self) -> Self {
        match &mut self.state {
            RenderLoopFutureState::Init { ignore_ctrl_c, .. } => {
                *ignore_ctrl_c = true;
            }
            _ => panic!("ignore_ctrl_c() must be called before polling the future"),
        }
        self
    }

    /// Uses `backend` for rendering, terminal sizing, input, mouse capture,
    /// synchronized updates, and passthrough output.
    ///
    /// The backend replaces iocraft's built-in crossterm backend. It is also
    /// responsible for any backend-specific initialization and cleanup. The
    /// configured fullscreen and mouse-capture settings are passed to it when
    /// the render loop starts; output stream settings only apply to the
    /// built-in backend.
    pub fn backend<B: TerminalBackend + 'a>(mut self, backend: B) -> Self {
        match &mut self.state {
            RenderLoopFutureState::Init { backend: b, .. } => {
                *b = Some(Box::new(backend));
            }
            _ => panic!("backend() must be called before polling the future"),
        }
        self
    }

    /// Set the stdout handle for hook output and TUI rendering (when output is Stdout).
    ///
    /// See [`output`](Self::output) for known crossterm caveats when mixing streams.
    ///
    /// Default: `std::io::stdout()`
    #[cfg(feature = "unstable-output-streams")]
    #[cfg_attr(docsrs, doc(cfg(feature = "unstable-output-streams")))]
    pub fn stdout<W: Write + Send + 'a>(mut self, writer: W) -> Self {
        match &mut self.state {
            RenderLoopFutureState::Init { stdout_writer, .. } => {
                *stdout_writer = Some(Box::new(writer));
            }
            _ => panic!("stdout() must be called before polling the future"),
        }
        self
    }

    /// Set the stderr handle for hook output and TUI rendering (when output is Stderr).
    ///
    /// See [`output`](Self::output) for known crossterm caveats when mixing streams.
    ///
    /// Default: `LineWriter::new(std::io::stderr())`
    #[cfg(feature = "unstable-output-streams")]
    #[cfg_attr(docsrs, doc(cfg(feature = "unstable-output-streams")))]
    pub fn stderr<W: Write + Send + 'a>(mut self, writer: W) -> Self {
        match &mut self.state {
            RenderLoopFutureState::Init { stderr_writer, .. } => {
                *stderr_writer = Some(Box::new(writer));
            }
            _ => panic!("stderr() must be called before polling the future"),
        }
        self
    }

    /// Choose which handle to render the TUI to.
    ///
    /// When set to [`Output::Stderr`], the TUI will be rendered to the stderr handle.
    /// This is useful for CLI tools that need to pipe stdout to other programs
    /// while still displaying a TUI to the user.
    ///
    /// ## Known crossterm caveats
    ///
    /// Some crossterm operations bypass the provided writer and write directly to
    /// stdout, which can cause issues when stdout is piped:
    ///
    /// - Cursor position queries always write to stdout
    ///   ([#652](https://github.com/crossterm-rs/crossterm/issues/652),
    ///   [#957](https://github.com/crossterm-rs/crossterm/pull/957)).
    /// - Keyboard enhancement queries fall back to stdout on unix
    ///   ([#1026](https://github.com/crossterm-rs/crossterm/pull/1026)).
    ///
    /// Default: [`Output::Stdout`]
    #[cfg(feature = "unstable-output-streams")]
    #[cfg_attr(docsrs, doc(cfg(feature = "unstable-output-streams")))]
    pub fn output(mut self, output: Output) -> Self {
        match &mut self.state {
            RenderLoopFutureState::Init { output: o, .. } => {
                *o = output;
            }
            _ => panic!("output() must be called before polling the future"),
        }
        self
    }
}

impl<'a, E: ElementExt + Send + 'a> Future for RenderLoopFuture<'a, E> {
    type Output = io::Result<()>;

    fn poll(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        loop {
            match &mut self.state {
                RenderLoopFutureState::Init { .. } => {
                    let (
                        fullscreen,
                        mouse_capture,
                        bracketed_paste,
                        focus_change,
                        ignore_ctrl_c,
                        output,
                        stdout_writer,
                        stderr_writer,
                        backend,
                        element,
                    ) = match std::mem::replace(&mut self.state, RenderLoopFutureState::Empty) {
                        RenderLoopFutureState::Init {
                            fullscreen,
                            mouse_capture,
                            bracketed_paste,
                            focus_change,
                            ignore_ctrl_c,
                            output,
                            stdout_writer,
                            stderr_writer,
                            backend,
                            element,
                        } => (
                            fullscreen,
                            mouse_capture,
                            bracketed_paste,
                            focus_change,
                            ignore_ctrl_c,
                            output,
                            stdout_writer,
                            stderr_writer,
                            backend,
                            element,
                        ),
                        _ => unreachable!(),
                    };
                    let effective_mouse_capture = mouse_capture.unwrap_or(fullscreen);
                    let effective_bracketed_paste = bracketed_paste.unwrap_or(false);
                    let effective_focus_change = focus_change.unwrap_or(false);
                    let mut terminal = match backend {
                        Some(backend) => Terminal::with_backend(backend),
                        None => {
                            let stdout_handle = stdout_writer.unwrap_or_else(|| Box::new(stdout()));
                            // Unlike stdout, stderr is unbuffered by default in the standard library
                            let stderr_handle = stderr_writer
                                .unwrap_or_else(|| Box::new(LineWriter::new(stderr())));
                            match Terminal::new(stdout_handle, stderr_handle, output) {
                                Ok(t) => t,
                                Err(e) => return std::task::Poll::Ready(Err(e)),
                            }
                        }
                    };
                    if let Err(e) = terminal.set_fullscreen(fullscreen) {
                        return std::task::Poll::Ready(Err(e));
                    }
                    let mouse_capture_result = if effective_mouse_capture {
                        terminal.enable_mouse_capture()
                    } else {
                        terminal.disable_mouse_capture()
                    };
                    if let Err(e) = mouse_capture_result {
                        return std::task::Poll::Ready(Err(e));
                    }
                    let bracketed_paste_result = if effective_bracketed_paste {
                        terminal.enable_bracketed_paste()
                    } else {
                        terminal.disable_bracketed_paste()
                    };
                    if let Err(e) = bracketed_paste_result {
                        return std::task::Poll::Ready(Err(e));
                    }
                    let focus_change_result = if effective_focus_change {
                        terminal.enable_focus_change()
                    } else {
                        terminal.disable_focus_change()
                    };
                    if let Err(e) = focus_change_result {
                        return std::task::Poll::Ready(Err(e));
                    }
                    if ignore_ctrl_c {
                        terminal.ignore_ctrl_c();
                    }
                    let fut = Box::pin(terminal_render_loop(element, terminal));
                    self.state = RenderLoopFutureState::Running(fut);
                }
                RenderLoopFutureState::Running(fut) => {
                    return fut.as_mut().poll(cx);
                }
                RenderLoopFutureState::Empty => {
                    panic!("polled after completion");
                }
            }
        }
    }
}

impl ElementExt for AnyElement<'_> {
    fn key(&self) -> &ElementKey {
        &self.key
    }

    fn props_mut(&mut self) -> AnyProps<'_> {
        self.props.borrow()
    }

    #[doc(hidden)]
    fn helper(&self) -> Box<dyn ComponentHelperExt> {
        self.helper.copy()
    }

    fn render(&mut self, max_width: Option<usize>) -> Canvas {
        render(self, max_width)
    }
}

impl ElementExt for &mut AnyElement<'_> {
    fn key(&self) -> &ElementKey {
        &self.key
    }

    fn props_mut(&mut self) -> AnyProps<'_> {
        self.props.borrow()
    }

    #[doc(hidden)]
    fn helper(&self) -> Box<dyn ComponentHelperExt> {
        self.helper.copy()
    }

    fn render(&mut self, max_width: Option<usize>) -> Canvas {
        render(&mut **self, max_width)
    }
}

impl<T> ElementExt for Element<'_, T>
where
    T: Component + 'static,
{
    fn key(&self) -> &ElementKey {
        &self.key
    }

    fn props_mut(&mut self) -> AnyProps<'_> {
        AnyProps::borrowed(&mut self.props)
    }

    #[doc(hidden)]
    fn helper(&self) -> Box<dyn ComponentHelperExt> {
        ComponentHelper::<T>::boxed()
    }

    fn render(&mut self, max_width: Option<usize>) -> Canvas {
        render(self, max_width)
    }
}

impl<T> ElementExt for &mut Element<'_, T>
where
    T: Component + 'static,
{
    fn key(&self) -> &ElementKey {
        &self.key
    }

    fn props_mut(&mut self) -> AnyProps<'_> {
        AnyProps::borrowed(&mut self.props)
    }

    #[doc(hidden)]
    fn helper(&self) -> Box<dyn ComponentHelperExt> {
        ComponentHelper::<T>::boxed()
    }

    fn render(&mut self, max_width: Option<usize>) -> Canvas {
        render(&mut **self, max_width)
    }
}

#[cfg(test)]
mod tests {
    use crate::prelude::*;
    use futures::{stream, stream::BoxStream, Future, StreamExt};
    use std::{
        io,
        sync::{Arc, Mutex},
    };

    #[test]
    fn measure_matches_canvas_dimensions() {
        let mut element = element! {
            View(width: 100pct) {
                Text(content: "Build passed\nTests complete", wrap: TextWrap::Wrap)
            }
        };
        for (width, expected) in [(None, (14, 2)), (Some(8), (8, 4)), (Some(32), (32, 2))] {
            assert_eq!(element.measure(width), expected);
            let canvas = element.render(width);
            assert_eq!((canvas.width(), canvas.height()), expected);
        }
        assert_eq!(element!(View).measure(None), (0, 0));
    }

    #[test]
    fn measure_supports_large_layouts_without_drawing() {
        #[component]
        fn Large(mut hooks: Hooks) -> impl Into<AnyElement<'static>> {
            struct FailOnDraw;
            impl Hook for FailOnDraw {
                fn pre_component_draw(&mut self, _: &mut ComponentDrawer) {
                    panic!("measuring must not draw the component");
                }
            }
            hooks.use_hook(|| FailOnDraw);
            element!(View(width: 100pct, height: 70_000))
        }

        assert_eq!(element!(Large).measure(Some(80)), (80, 70_000));
    }

    struct RecordingBackend {
        calls: Arc<Mutex<Vec<&'static str>>>,
        canvases: Arc<Mutex<Vec<String>>>,
    }

    impl RecordingBackend {
        fn record(&self, call: &'static str) {
            self.calls.lock().unwrap().push(call);
        }
    }

    impl TerminalBackend for RecordingBackend {
        fn refresh_size(&mut self) {
            self.record("refresh_size");
        }

        fn size(&self) -> Option<(u16, u16)> {
            self.record("size");
            Some((42, 7))
        }

        fn set_fullscreen(&mut self, enabled: bool) -> io::Result<()> {
            assert!(enabled);
            self.record("set_fullscreen");
            Ok(())
        }

        fn set_mouse_capture(&mut self, enabled: bool) -> io::Result<()> {
            self.record(if enabled {
                "enable_mouse_capture"
            } else {
                "disable_mouse_capture"
            });
            Ok(())
        }

        fn set_bracketed_paste(&mut self, enabled: bool) -> io::Result<()> {
            self.record(if enabled {
                "enable_bracketed_paste"
            } else {
                "disable_bracketed_paste"
            });
            Ok(())
        }

        fn set_focus_change(&mut self, enabled: bool) -> io::Result<()> {
            self.record(if enabled {
                "enable_focus_change"
            } else {
                "disable_focus_change"
            });
            Ok(())
        }

        fn begin_frame(&mut self) -> io::Result<()> {
            self.record("begin_frame");
            Ok(())
        }

        fn end_frame(&mut self) -> io::Result<()> {
            self.record("end_frame");
            Ok(())
        }

        fn clear_canvas(&mut self) -> io::Result<()> {
            self.record("clear_canvas");
            Ok(())
        }

        fn write_canvas(&mut self, _prev: Option<&Canvas>, canvas: &Canvas) -> io::Result<()> {
            self.record("write_canvas");
            self.canvases.lock().unwrap().push(canvas.to_string());
            Ok(())
        }

        fn print_above(&mut self, messages: &[Passthrough<'_>]) -> io::Result<()> {
            assert_eq!(messages.len(), 1);
            self.record("print_above");
            Ok(())
        }

        fn event_stream(&mut self) -> io::Result<BoxStream<'static, io::Result<TerminalEvent>>> {
            self.record("event_stream");
            Ok(stream::pending().boxed())
        }
    }

    #[component]
    fn CustomBackendComponent(mut hooks: Hooks) -> impl Into<AnyElement<'static>> {
        let size = hooks.use_terminal_size();
        let (stdout, _) = hooks.use_output();
        stdout.println("above");
        hooks.use_context_mut::<SystemContext>().exit();
        element!(Text(content: format!("{}x{}", size.0, size.1)))
    }

    #[allow(clippy::needless_borrow, clippy::unnecessary_mut_passed)]
    #[test]
    fn test_element() {
        let mut view_element = element!(View);
        view_element.key();
        view_element.print();
        view_element.eprint();
        (&mut view_element).key();
        (&mut view_element).print();
        (&mut view_element).eprint();

        #[cfg(unix)]
        view_element.write_to_fd(std::io::stdout()).unwrap();

        let mut any_element: AnyElement<'static> = view_element.into_any();
        any_element.key();
        any_element.print();
        any_element.eprint();
        (&mut any_element).key();
        (&mut any_element).print();
        (&mut any_element).eprint();

        let mut view_element = element!(View);
        let mut any_element_ref: AnyElement = (&mut view_element).into();
        any_element_ref.print();
        any_element_ref.eprint();
    }

    #[test]
    fn test_render_loop_future() {
        fn assert_send<F: Future + Send>(_f: F) {}

        let mut element = element!(View);
        let render_loop_future = element.render_loop();
        assert_send(render_loop_future);
    }

    #[test]
    fn test_render_loop_uses_custom_backend_for_all_terminal_operations() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let canvases = Arc::new(Mutex::new(Vec::new()));
        let backend = RecordingBackend {
            calls: calls.clone(),
            canvases: canvases.clone(),
        };
        let mut element = element!(CustomBackendComponent);

        smol::block_on(element.render_loop().fullscreen().backend(backend)).unwrap();

        assert_eq!(canvases.lock().unwrap().as_slice(), ["42x7\n"]);
        let calls = calls.lock().unwrap();
        for expected in [
            "set_fullscreen",
            "enable_mouse_capture",
            "refresh_size",
            "size",
            "begin_frame",
            "event_stream",
            "clear_canvas",
            "print_above",
            "write_canvas",
            "end_frame",
        ] {
            assert!(
                calls.contains(&expected),
                "missing backend call: {expected}"
            );
        }
    }

    #[test]
    fn test_render_loop_disables_mouse_capture_on_custom_backend() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let backend = RecordingBackend {
            calls: calls.clone(),
            canvases: Arc::new(Mutex::new(Vec::new())),
        };
        let mut element = element!(CustomBackendComponent);

        smol::block_on(
            element
                .render_loop()
                .fullscreen()
                .disable_mouse_capture()
                .backend(backend),
        )
        .unwrap();

        assert!(calls.lock().unwrap().contains(&"disable_mouse_capture"));
    }

    #[test]
    fn test_render_loop_disables_bracketed_paste_by_default() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let backend = RecordingBackend {
            calls: calls.clone(),
            canvases: Arc::new(Mutex::new(Vec::new())),
        };
        let mut element = element!(CustomBackendComponent);

        smol::block_on(element.render_loop().fullscreen().backend(backend)).unwrap();

        assert!(calls.lock().unwrap().contains(&"disable_bracketed_paste"));
    }

    #[test]
    fn test_render_loop_enables_bracketed_paste_on_custom_backend() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let backend = RecordingBackend {
            calls: calls.clone(),
            canvases: Arc::new(Mutex::new(Vec::new())),
        };
        let mut element = element!(CustomBackendComponent);

        smol::block_on(
            element
                .render_loop()
                .fullscreen()
                .enable_bracketed_paste()
                .backend(backend),
        )
        .unwrap();

        assert!(calls.lock().unwrap().contains(&"enable_bracketed_paste"));
    }

    #[test]
    fn test_render_loop_disables_focus_change_by_default() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let backend = RecordingBackend {
            calls: calls.clone(),
            canvases: Arc::new(Mutex::new(Vec::new())),
        };
        let mut element = element!(CustomBackendComponent);

        smol::block_on(element.render_loop().fullscreen().backend(backend)).unwrap();

        assert!(calls.lock().unwrap().contains(&"disable_focus_change"));
    }

    #[test]
    fn test_render_loop_enables_focus_change_on_custom_backend() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let backend = RecordingBackend {
            calls: calls.clone(),
            canvases: Arc::new(Mutex::new(Vec::new())),
        };
        let mut element = element!(CustomBackendComponent);

        smol::block_on(
            element
                .render_loop()
                .fullscreen()
                .enable_focus_change()
                .backend(backend),
        )
        .unwrap();

        assert!(calls.lock().unwrap().contains(&"enable_focus_change"));
    }

    #[test]
    fn test_write_sized_or_plain_size_error_handling() {
        use super::write_sized_or_plain_with;
        use std::io;

        // A genuine failure to size a real terminal is propagated, rather than
        // silently downgrading to unstyled output.
        let mut el = element!(View);
        let mut out = Vec::new();
        let err = write_sized_or_plain_with(&mut el, &mut out, true, || {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "no size"))
        })
        .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::BrokenPipe);

        // When no backend can report a size (Unsupported), fall back to plain
        // output without error.
        let mut out = Vec::new();
        write_sized_or_plain_with(&mut el, &mut out, true, || {
            Err(io::Error::new(io::ErrorKind::Unsupported, "no backend"))
        })
        .unwrap();

        // A non-terminal writer never queries the size and writes plain output.
        let mut out = Vec::new();
        write_sized_or_plain_with(&mut el, &mut out, false, || {
            panic!("size must not be queried for a non-terminal")
        })
        .unwrap();
    }
}
