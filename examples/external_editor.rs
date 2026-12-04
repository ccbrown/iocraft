use iocraft::prelude::*;
use smol::process::Command;
use std::path::{Path, PathBuf};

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
    let editor = std::env::var("EDITOR").unwrap_or_default();
    if editor.trim().is_empty() {
        return Err("Set EDITOR to the editor command".into());
    }
    let status = editor_command(&editor, &path)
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

#[cfg(unix)]
fn editor_command(editor: &str, path: &Path) -> Command {
    let mut command = Command::new("sh");
    command
        .arg("-c")
        .arg(format!("{editor} \"$@\""))
        .arg(editor)
        .arg(path);
    command
}

#[cfg(not(unix))]
fn editor_command(editor: &str, path: &Path) -> Command {
    // Pass the file directly to the editor so cmd.exe cannot expand characters in its path.
    let mut words = editor.split_whitespace();
    let mut command = Command::new(words.next().unwrap());
    command.args(words).arg(path);
    command
}

fn main() {
    let path = std::env::args_os()
        .nth(1)
        .expect("usage: external_editor FILE");
    smol::block_on(element!(EditFile(path: PathBuf::from(path))).fullscreen()).unwrap();
}

#[cfg(all(test, unix))]
#[test]
fn editor_command_preserves_quoted_arguments_and_the_file_path() {
    let path = Path::new("draft $(echo expanded) & \"notes\".txt");
    let output =
        smol::block_on(editor_command(r#""printf" '%s\n' --wait 'set tw=72'"#, path).output())
            .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("--wait\nset tw=72\n{}\n", path.display())
    );
}
