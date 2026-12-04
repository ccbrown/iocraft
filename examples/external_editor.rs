use iocraft::prelude::*;
use smol::process::Command;
use std::path::PathBuf;

#[derive(Default, Props)]
struct EditorProps {
    path: PathBuf,
}

#[component]
fn EditFile(mut hooks: Hooks, props: &EditorProps) -> impl Into<AnyElement<'static>> {
    let system = hooks.use_context::<SystemContext>().clone();
    let mut status = hooks.use_state(|| String::from("Press e to open $EDITOR or q to quit"));
    let edit = hooks.use_async_handler({
        let system = system.clone();
        move |path| {
            let system = system.clone();
            async move {
                let result = system.suspend(open_editor(path)).await;
                status.set(match result {
                    Ok(Ok(())) => "Editor finished. Press e to reopen or q to quit".into(),
                    Ok(Err(error)) => error,
                    Err(error) => format!("Could not suspend the terminal: {error}"),
                });
            }
        }
    });
    let path = props.path.clone();
    hooks.use_terminal_events(move |event| {
        if let TerminalEvent::Key(KeyEvent {
            code,
            kind: KeyEventKind::Press,
            ..
        }) = event
        {
            match code {
                KeyCode::Char('e') => edit(path.clone()),
                KeyCode::Char('q') => system.exit(),
                _ => {}
            }
        }
    });

    element!(Text(content: status.to_string()))
}

async fn open_editor(path: PathBuf) -> Result<(), String> {
    let editor = std::env::var_os("EDITOR").ok_or("Set EDITOR to the editor executable")?;
    let status = Command::new(editor)
        .arg(path)
        .kill_on_drop(true)
        .status()
        .await
        .map_err(|error| format!("Could not launch editor: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("Editor failed with {status}"))
    }
}

fn main() {
    let path = std::env::args_os()
        .nth(1)
        .expect("usage: external_editor FILE");
    smol::block_on(element!(EditFile(path: PathBuf::from(path))).fullscreen()).unwrap();
}
