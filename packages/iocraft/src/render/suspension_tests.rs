use crate::backend::{Passthrough, TerminalBackend};
use crate::prelude::*;
use futures::{join, stream, stream::BoxStream, StreamExt};
use macro_rules_attribute::apply;
use smol::{channel, future, Timer};
use smol_macros::test;
use std::{
    io,
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Arc, Mutex,
    },
    time::Duration,
};

struct EditorTerminal {
    size: Arc<Mutex<(u16, u16)>>,
    failures: Vec<&'static str>,
    suspended: bool,
    editing: Arc<AtomicBool>,
    keys: channel::Receiver<TerminalEvent>,
    frames: channel::Sender<(bool, String)>,
}

impl EditorTerminal {
    fn call(&mut self, method: &str) -> io::Result<()> {
        match self.failures.iter().position(|failure| *failure == method) {
            Some(i) => Err(io::Error::other(self.failures.remove(i))),
            None => Ok(()),
        }
    }
}

impl TerminalBackend for EditorTerminal {
    fn suspend(&mut self) -> io::Result<()> {
        self.suspended = true;
        self.call("suspend")
    }

    fn resume(&mut self) -> io::Result<()> {
        self.call("resume")?;
        self.suspended = false;
        Ok(())
    }

    fn size(&self) -> Option<(u16, u16)> {
        Some(*self.size.lock().unwrap())
    }

    fn clear_canvas(&mut self) -> io::Result<()> {
        Ok(())
    }

    fn write_canvas(&mut self, prev: Option<&Canvas>, canvas: &Canvas) -> io::Result<()> {
        assert!(!self.suspended, "rendered before the terminal was resumed");
        self.frames
            .try_send((prev.is_none(), canvas.to_string()))
            .unwrap();
        Ok(())
    }

    fn print_above(&mut self, _: &[Passthrough<'_>]) -> io::Result<()> {
        Ok(())
    }

    fn event_stream(&mut self) -> io::Result<BoxStream<'static, io::Result<TerminalEvent>>> {
        let editing = self.editing.clone();
        Ok(self
            .keys
            .clone()
            .map(move |event| {
                assert!(
                    !editing.load(Relaxed),
                    "read input while the editor owned the terminal"
                );
                Ok(event)
            })
            .chain(stream::pending())
            .boxed())
    }
}

#[derive(Clone, Props)]
struct EditOnKeyProps {
    #[iocraft(required)]
    editing: Arc<AtomicBool>,
    #[iocraft(required)]
    started: channel::Sender<()>,
    #[iocraft(required)]
    finish: channel::Receiver<bool>,
    #[iocraft(required)]
    edited: channel::Sender<io::Result<&'static str>>,
}

#[component]
fn EditOnKey(mut hooks: Hooks, props: &EditOnKeyProps) -> impl Into<AnyElement<'static>> {
    assert!(
        !props.editing.load(Relaxed),
        "rendered while the editor owned the terminal"
    );
    let system = hooks.use_context::<SystemContext>().clone();
    let (width, height) = hooks.use_terminal_size();
    let props = props.clone();
    let edit = hooks.use_async_handler({
        let system = system.clone();
        move |()| {
            let system = system.clone();
            let props = props.clone();
            async move {
                let editor_system = system.clone();
                let draft = system
                    .suspend(async move {
                        props.editing.store(true, Relaxed);
                        props.started.send(()).await.unwrap();
                        if props.finish.recv().await.unwrap() {
                            editor_system.exit();
                        }
                        props.editing.store(false, Relaxed);
                        "Revised draft"
                    })
                    .await;
                props.edited.send(draft).await.unwrap();
            }
        }
    });
    hooks.use_terminal_events(move |event| {
        if let TerminalEvent::Key(event) = event {
            match event.code {
                KeyCode::Char('e') => edit(()),
                KeyCode::Char('q') => system.exit(),
                _ => {}
            }
        }
    });
    element!(Text(content: format!("Draft at {width}x{height}")))
}

struct Harness {
    size: Arc<Mutex<(u16, u16)>>,
    keys: channel::Sender<TerminalEvent>,
    frames: channel::Receiver<(bool, String)>,
    editor_started: channel::Receiver<()>,
    finish_editor: channel::Sender<bool>,
    editor_result: channel::Receiver<io::Result<&'static str>>,
}

impl Harness {
    fn send_key(&self, key: char) {
        self.keys
            .try_send(TerminalEvent::Key(KeyEvent::new(
                KeyEventKind::Press,
                KeyCode::Char(key),
            )))
            .unwrap();
    }

    async fn next_frame(&self) -> (bool, String) {
        self.frames.recv().await.unwrap()
    }

    async fn close_editor(&self) {
        self.finish_editor.send(false).await.unwrap();
    }

    async fn exit_from_editor(&self) {
        self.finish_editor.send(true).await.unwrap();
    }
}

async fn run_editor_app<F>(
    failures: &[&'static str],
    drive: impl FnOnce(Harness) -> F,
) -> io::Result<()>
where
    F: std::future::Future<Output = ()>,
{
    let editing = Arc::new(AtomicBool::new(false));
    let (started, editor_started) = channel::bounded(1);
    let (finish_editor, finish) = channel::bounded(1);
    let (edited, editor_result) = channel::bounded(1);
    let (keys, key_input) = channel::unbounded();
    let (frames, output) = channel::unbounded();
    let size = Arc::new(Mutex::new((100, 24)));
    let backend = EditorTerminal {
        size: size.clone(),
        failures: failures.to_vec(),
        suspended: false,
        editing: editing.clone(),
        keys: key_input,
        frames,
    };
    let mut app = element!(EditOnKey(editing, started, finish, edited));
    let harness = Harness {
        size,
        keys,
        frames: output,
        editor_started,
        finish_editor,
        editor_result,
    };
    future::or(
        async {
            let (result, ()) = join!(app.render_loop().backend(backend), drive(harness));
            result
        },
        async {
            Timer::after(Duration::from_secs(5)).await;
            panic!("the editor handoff did not finish");
        },
    )
    .await
}

#[apply(test!)]
async fn test_async_editor_handoff_redraws_and_resumes_input() {
    run_editor_app(&[], |app| async move {
        assert_eq!(app.next_frame().await, (true, "Draft at 100x24\n".into()));
        app.send_key('e');
        app.editor_started.recv().await.unwrap();
        *app.size.lock().unwrap() = (80, 18);
        app.send_key('x');
        future::yield_now().await;
        app.close_editor().await;
        assert_eq!(app.next_frame().await, (true, "Draft at 80x18\n".into()));
        assert_eq!(
            app.editor_result.recv().await.unwrap().unwrap(),
            "Revised draft"
        );
        app.send_key('q');
    })
    .await
    .unwrap();
}

#[apply(test!)]
async fn test_retried_restoration_redraws_at_the_new_size() {
    run_editor_app(&["resume"], |app| async move {
        assert_eq!(app.next_frame().await, (true, "Draft at 100x24\n".into()));
        app.send_key('e');
        app.editor_started.recv().await.unwrap();
        *app.size.lock().unwrap() = (80, 18);
        app.close_editor().await;
        assert_eq!(app.next_frame().await, (true, "Draft at 80x18\n".into()));
        app.send_key('q');
    })
    .await
    .unwrap();
}

#[apply(test!)]
async fn test_failed_suspension_is_reported_to_the_requester() {
    run_editor_app(&["suspend"], |app| async move {
        assert_eq!(app.next_frame().await, (true, "Draft at 100x24\n".into()));
        app.send_key('e');
        let error = app.editor_result.recv().await.unwrap().unwrap_err();
        assert_eq!(error.to_string(), "suspend");
        assert!(app.editor_started.is_empty());
        app.send_key('q');
    })
    .await
    .unwrap();
}

#[apply(test!)]
async fn test_failed_restoration_still_delivers_the_output() {
    run_editor_app(&["resume"], |app| async move {
        assert_eq!(app.next_frame().await, (true, "Draft at 100x24\n".into()));
        app.send_key('e');
        app.editor_started.recv().await.unwrap();
        app.close_editor().await;
        assert_eq!(
            app.editor_result.recv().await.unwrap().unwrap(),
            "Revised draft"
        );
        app.send_key('q');
    })
    .await
    .unwrap();

    let result = run_editor_app(&["resume", "resume"], |app| async move {
        assert_eq!(app.next_frame().await, (true, "Draft at 100x24\n".into()));
        app.send_key('e');
        app.editor_started.recv().await.unwrap();
        app.close_editor().await;
        assert_eq!(
            app.editor_result.recv().await.unwrap().unwrap(),
            "Revised draft"
        );
    })
    .await;
    assert_eq!(result.unwrap_err().to_string(), "resume");
}

#[apply(test!)]
async fn test_failed_restoration_is_reported_when_exiting() {
    let result = run_editor_app(&["resume", "resume"], |app| async move {
        assert_eq!(app.next_frame().await, (true, "Draft at 100x24\n".into()));
        app.send_key('e');
        app.editor_started.recv().await.unwrap();
        app.exit_from_editor().await;
        assert_eq!(
            app.editor_result.recv().await.unwrap().unwrap(),
            "Revised draft"
        );
    })
    .await;
    assert_eq!(result.unwrap_err().to_string(), "resume");
}
