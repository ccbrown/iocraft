use crate::{backend::Passthrough, element::Output, Hooks, SystemContext};

mod private {
    pub trait Sealed {}
    impl Sealed for crate::Hooks<'_, '_> {}
}

/// `UseOutput` is a hook that allows you to write to stdout and stderr from a component. The
/// output will be appended to stdout or stderr, above the rendered component output.
///
/// Both `print` and `println` methods are available for writing output with or without newlines.
///
/// # Example
///
/// ```
/// # use iocraft::prelude::*;
/// # use std::time::Duration;
/// #[component]
/// fn Example(mut hooks: Hooks) -> impl Into<AnyElement<'static>> {
///     let (stdout, stderr) = hooks.use_output();
///
///     hooks.use_future(async move {
///         stdout.println("Hello from iocraft to stdout!");
///         stderr.println("  And hello to stderr too!");
///
///         stdout.print("Working...");
///         for _ in 0..5 {
///             smol::Timer::after(Duration::from_secs(1)).await;
///             stdout.print(".");
///         }
///         stdout.println("\nDone!");
///     });
///
///     element! {
///         View(border_style: BorderStyle::Round, border_color: Color::Green) {
///             Text(content: "Hello, use_output!")
///         }
///     }
/// }
/// ```
pub trait UseOutput: private::Sealed {
    /// Gets handles which can be used to write to stdout and stderr.
    fn use_output(&mut self) -> (StdoutHandle, StderrHandle);
}

impl UseOutput for Hooks<'_, '_> {
    fn use_output(&mut self) -> (StdoutHandle, StderrHandle) {
        let system = self.system_context().clone();
        (
            StdoutHandle {
                system: system.clone(),
            },
            StderrHandle { system },
        )
    }
}

fn passthrough(stream: Output, mut content: String, mut newline: bool) -> Passthrough<'static> {
    if !newline && content.ends_with('\n') {
        // Move the trailing newline into the flag so the backend chooses
        // the line terminator (see `Passthrough`).
        content.pop();
        if content.ends_with('\r') {
            content.pop();
        }
        newline = true;
    }
    Passthrough {
        stream,
        content: content.into(),
        newline,
    }
}

fn queue_output<S: ToString>(system: &SystemContext, stream: Output, msg: S, newline: bool) {
    // XXX: Formatting must happen before the queue is locked, since `Display` implementations may
    // write output themselves.
    let content = msg.to_string();
    system.queue_output(passthrough(stream, content, newline));
}

/// A handle to write to stdout, obtained from [`UseOutput::use_output`].
#[derive(Clone)]
pub struct StdoutHandle {
    system: SystemContext,
}

impl StdoutHandle {
    /// Queues a message to be written asynchronously to stdout, above the rendered component
    /// output.
    pub fn println<S: ToString>(&self, msg: S) {
        queue_output(&self.system, Output::Stdout, msg, true);
    }

    /// Queues a message to be written asynchronously to stdout without a newline, above the
    /// rendered component output.
    pub fn print<S: ToString>(&self, msg: S) {
        queue_output(&self.system, Output::Stdout, msg, false);
    }
}

/// A handle to write to stderr, obtained from [`UseOutput::use_output`].
#[derive(Clone)]
pub struct StderrHandle {
    system: SystemContext,
}

impl StderrHandle {
    /// Queues a message to be written asynchronously to stderr, above the rendered component
    /// output.
    pub fn println<S: ToString>(&self, msg: S) {
        queue_output(&self.system, Output::Stderr, msg, true);
    }

    /// Queues a message to be written asynchronously to stderr without a newline, above the
    /// rendered component output.
    pub fn print<S: ToString>(&self, msg: S) {
        queue_output(&self.system, Output::Stderr, msg, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::*;
    use futures::{stream, stream::BoxStream, task::noop_waker, FutureExt, StreamExt};
    use std::{
        io,
        sync::{Arc, Mutex},
        task::{Context, Waker},
    };

    #[test]
    fn test_print_trailing_newline_normalization() {
        let done = passthrough(Output::Stdout, "done\n".to_string(), false);
        let crlf = passthrough(Output::Stdout, "crlf\r\n".to_string(), false);
        let blank = passthrough(Output::Stdout, "blank\n\n".to_string(), true);

        // A trailing newline in no-newline content moves into the flag.
        assert_eq!(done.content, "done");
        assert!(done.newline);
        assert_eq!(crlf.content, "crlf");
        assert!(crlf.newline);
        // println content is left untouched; its newlines are intentional.
        assert_eq!(blank.content, "blank\n\n");
        assert!(blank.newline);
    }

    #[test]
    fn test_output_wakes_render_loop() {
        let system = SystemContext::new();
        let stdout = StdoutHandle {
            system: system.clone(),
        };
        let stderr = StderrHandle {
            system: system.clone(),
        };
        let waker = noop_waker();
        let mut cx = Context::from_waker(&waker);

        assert!(system.wait().boxed().poll_unpin(&mut cx).is_pending());
        stdout.println("Hello, world!");
        assert!(system.wait().boxed().poll_unpin(&mut cx).is_ready());
        stderr.print("Error: ");
        assert!(system.wait().boxed().poll_unpin(&mut cx).is_ready());
        assert!(system.wait().boxed().poll_unpin(&mut cx).is_pending());

        let messages: Vec<_> = system
            .take_output()
            .into_iter()
            .map(|message| message.content.to_string())
            .collect();
        assert_eq!(messages, ["Hello, world!", "Error: "]);
    }

    #[test]
    fn test_formatting_and_waking_can_enqueue_output() {
        struct NestedMessage(StderrHandle);
        impl std::fmt::Display for NestedMessage {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.println("inner");
                f.write_str("outer")
            }
        }
        struct WriteOnWake(StdoutHandle);
        impl std::task::Wake for WriteOnWake {
            fn wake(self: Arc<Self>) {
                self.0.println("wake");
            }
        }

        let (sender, receiver) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let system = SystemContext::new();
            let stdout = StdoutHandle {
                system: system.clone(),
            };
            let stderr = StderrHandle {
                system: system.clone(),
            };
            let waker = Waker::from(Arc::new(WriteOnWake(stdout.clone())));
            assert!(system
                .wait()
                .boxed()
                .poll_unpin(&mut Context::from_waker(&waker))
                .is_pending());
            stdout.println(NestedMessage(stderr));
            let messages: Vec<_> = system
                .take_output()
                .iter()
                .map(|message| {
                    (
                        matches!(message.stream, Output::Stderr),
                        message.content.to_string(),
                    )
                })
                .collect();
            sender.send(messages).unwrap();
        });
        assert_eq!(
            receiver
                .recv_timeout(std::time::Duration::from_secs(5))
                .expect("reentrant output must not deadlock"),
            vec![
                (true, "inner".to_string()),
                (false, "wake".to_string()),
                (false, "outer".to_string()),
            ]
        );
        worker.join().unwrap();
    }

    #[derive(Default)]
    struct Trace {
        stdout: Option<StdoutHandle>,
        events: Vec<String>,
        fail_prints: bool,
        queue_on_every_print: bool,
    }

    /// Records terminal operations. The first batch of output it prints causes it to queue more,
    /// as does every batch if `queue_on_every_print` is set.
    struct RecordingBackend(Arc<Mutex<Trace>>);

    impl TerminalBackend for RecordingBackend {
        fn clear_canvas(&mut self) -> io::Result<()> {
            self.0.lock().unwrap().events.push("clear".to_string());
            Ok(())
        }

        fn write_canvas(&mut self, prev: Option<&Canvas>, _: &Canvas) -> io::Result<()> {
            let event = if prev.is_some() { "diff" } else { "write" };
            self.0.lock().unwrap().events.push(event.to_string());
            Ok(())
        }

        fn print_above(&mut self, messages: &[Passthrough<'_>]) -> io::Result<()> {
            let (nested, fail) = {
                let mut trace = self.0.lock().unwrap();
                let queue_more = trace.queue_on_every_print
                    || !trace.events.iter().any(|e| e.starts_with("print"));
                for message in messages {
                    trace.events.push(format!("print {}", message.content));
                }
                (
                    queue_more.then(|| trace.stdout.clone()).flatten(),
                    trace.fail_prints,
                )
            };
            if let Some(stdout) = nested {
                stdout.println("nested");
            }
            if fail {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            Ok(())
        }

        fn event_stream(&mut self) -> io::Result<BoxStream<'static, io::Result<TerminalEvent>>> {
            Ok(stream::pending().boxed())
        }
    }

    fn run_with_recording_backend<F, E>(trace: Trace, make_element: F) -> Vec<String>
    where
        F: FnOnce(Arc<Mutex<Trace>>) -> E + Send + 'static,
        E: ElementExt + Send,
    {
        let (sender, receiver) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let trace = Arc::new(Mutex::new(trace));
            let mut element = make_element(trace.clone());
            smol::block_on(
                element
                    .render_loop()
                    .backend(RecordingBackend(trace.clone())),
            )
            .unwrap();
            sender
                .send(std::mem::take(&mut trace.lock().unwrap().events))
                .unwrap();
        });
        let events = receiver
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("render loop must exit");
        worker.join().unwrap();
        events
    }

    struct RenderCount(usize);

    impl Hook for RenderCount {}

    #[derive(Default, Props)]
    struct TraceComponentProps {
        trace: Arc<Mutex<Trace>>,
        exit_from_future: bool,
    }

    #[component]
    fn TraceComponent(
        mut hooks: Hooks,
        props: &TraceComponentProps,
    ) -> impl Into<AnyElement<'static>> {
        let (stdout, _) = hooks.use_output();
        let system = hooks.use_context::<SystemContext>().clone();
        let renders = hooks.use_hook(|| RenderCount(0));
        renders.0 += 1;
        let renders = renders.0;

        if renders == 1 {
            props.trace.lock().unwrap().stdout = Some(stdout.clone());
        }
        if props.exit_from_future {
            hooks.use_future(async move {
                stdout.println("done");
                system.exit();
            });
        } else {
            if renders == 1 {
                stdout.println("outer");
            }
            if renders == 2 {
                system.exit();
            }
        }
        element!(Text(content: "frame"))
    }

    #[test]
    fn test_output_is_written_before_the_canvas() {
        let events =
            run_with_recording_backend(Trace::default(), |trace| element!(TraceComponent(trace)));
        // Output queued while rendering is written in the same pass. Output queued while
        // printing is written in the next pass.
        assert_eq!(
            events,
            [
                "clear",
                "print outer",
                "write",
                "clear",
                "print nested",
                "write"
            ]
        );
    }

    #[test]
    fn test_output_errors_do_not_end_the_render_loop() {
        let events = run_with_recording_backend(
            Trace {
                fail_prints: true,
                ..Default::default()
            },
            |trace| element!(TraceComponent(trace)),
        );
        assert_eq!(
            events,
            [
                "clear",
                "print outer",
                "write",
                "clear",
                "print nested",
                "write"
            ]
        );
    }

    #[test]
    fn test_output_queued_before_exit_is_written() {
        let events = run_with_recording_backend(
            Trace::default(),
            |trace| element!(TraceComponent(trace, exit_from_future: true)),
        );
        // Output queued while printing the final output is dropped.
        assert_eq!(events, ["write", "clear", "print done", "write"]);
    }

    #[test]
    fn test_exit_when_printing_always_queues_output() {
        let trace = Trace {
            queue_on_every_print: true,
            ..Default::default()
        };
        let events = run_with_recording_backend(
            trace,
            |trace| element!(TraceComponent(trace, exit_from_future: true)),
        );
        assert_eq!(events, ["write", "clear", "print done", "write"]);
    }

    #[component]
    fn MutablyBorrowedSystemContext(mut hooks: Hooks) -> impl Into<AnyElement<'static>> {
        let system = hooks.use_context_mut::<SystemContext>();
        let (stdout, _) = hooks.use_output();
        stdout.println("borrowed");
        system.exit();
        element!(Text(content: "frame"))
    }

    #[test]
    fn test_use_output_while_system_context_is_mutably_borrowed() {
        let events = run_with_recording_backend(Trace::default(), |_| {
            element!(MutablyBorrowedSystemContext)
        });
        assert_eq!(events, ["clear", "print borrowed", "write"]);
    }

    struct LowLevelComponent;

    impl Component for LowLevelComponent {
        type Props<'a> = NoProps;

        fn new(_props: &Self::Props<'_>) -> Self {
            Self
        }

        fn update(
            &mut self,
            _props: &mut Self::Props<'_>,
            mut hooks: Hooks,
            _updater: &mut ComponentUpdater,
        ) {
            let (stdout, _) = hooks.use_output();
            stdout.println("low level");
            hooks.system_context().exit();
        }
    }

    #[test]
    fn test_use_output_in_low_level_component() {
        let events = run_with_recording_backend(Trace::default(), |_| element!(LowLevelComponent));
        assert_eq!(events, ["clear", "print low level", "write"]);
    }

    #[test]
    fn test_handle_auto_traits() {
        fn assert_traits<T: Send + Sync + std::panic::UnwindSafe + std::panic::RefUnwindSafe>() {}
        assert_traits::<StdoutHandle>();
        assert_traits::<StderrHandle>();
    }
}
