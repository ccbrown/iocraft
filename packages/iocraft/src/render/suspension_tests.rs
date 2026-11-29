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
    editing: Arc<AtomicBool>,
    keys: channel::Receiver<TerminalEvent>,
    frames: channel::Sender<(bool, String)>,
}

impl TerminalBackend for EditorTerminal {
    fn size(&self) -> Option<(u16, u16)> {
        Some(*self.size.lock().unwrap())
    }

    fn clear_canvas(&mut self) -> io::Result<()> {
        Ok(())
    }

    fn write_canvas(&mut self, prev: Option<&Canvas>, canvas: &Canvas) -> io::Result<()> {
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
    finish: channel::Receiver<()>,
    #[iocraft(required)]
    edited: channel::Sender<&'static str>,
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
                let draft = system
                    .suspend(async move {
                        props.editing.store(true, Relaxed);
                        props.started.send(()).await.unwrap();
                        props.finish.recv().await.unwrap();
                        props.editing.store(false, Relaxed);
                        "Revised draft"
                    })
                    .await
                    .unwrap();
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

#[apply(test!)]
async fn test_async_editor_handoff_redraws_and_resumes_input() {
    let editing = Arc::new(AtomicBool::new(false));
    let (started, editor_started) = channel::bounded(1);
    let (finish_editor, finish) = channel::bounded(1);
    let (edited, editor_result) = channel::bounded(1);
    let (send_key, keys) = channel::unbounded();
    let (frames, output) = channel::unbounded();
    let size = Arc::new(Mutex::new((100, 24)));
    let backend = EditorTerminal {
        size: size.clone(),
        editing: editing.clone(),
        keys,
        frames,
    };
    let mut app = element!(EditOnKey(editing, started, finish, edited));
    let send_key = |key| {
        send_key
            .try_send(TerminalEvent::Key(KeyEvent::new(
                KeyEventKind::Press,
                KeyCode::Char(key),
            )))
            .unwrap();
    };

    future::or(
        async {
            let drive_editor = async {
                assert_eq!(
                    output.recv().await.unwrap(),
                    (true, "Draft at 100x24\n".into())
                );
                send_key('e');
                editor_started.recv().await.unwrap();
                *size.lock().unwrap() = (80, 18);
                send_key('x');
                future::yield_now().await;
                finish_editor.send(()).await.unwrap();
                assert_eq!(
                    output.recv().await.unwrap(),
                    (true, "Draft at 80x18\n".into())
                );
                assert_eq!(editor_result.recv().await.unwrap(), "Revised draft");
                send_key('q');
            };
            let (result, ()) = join!(app.render_loop().backend(backend), drive_editor);
            result.unwrap();
        },
        async {
            Timer::after(Duration::from_secs(5)).await;
            panic!("the editor handoff did not finish");
        },
    )
    .await;
}
