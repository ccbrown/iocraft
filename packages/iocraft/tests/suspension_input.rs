// The terminal is process-wide state, so this file holds a single test and runs it in its own
// process, with a pseudoterminal standing in for stdin and stdout.
#![cfg(unix)]

use iocraft::prelude::*;
use rustix::{
    pty::{self, OpenptFlags},
    stdio,
};
use std::{
    fs::File,
    io::{Read, Write},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, OnceLock,
    },
    thread,
    time::Duration,
};

static TERMINAL: OnceLock<File> = OnceLock::new();
static KEYS: Mutex<Vec<(char, bool)>> = Mutex::new(Vec::new());
static CURSOR_QUERIED: AtomicBool = AtomicBool::new(false);

fn type_keys(keys: &str) {
    TERMINAL.get().unwrap().write_all(keys.as_bytes()).unwrap();
}

fn open_pty() -> (File, File) {
    let controller = pty::openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
    pty::grantpt(&controller).unwrap();
    pty::unlockpt(&controller).unwrap();
    let name = pty::ptsname(&controller, Vec::new()).unwrap();
    let user = File::options()
        .read(true)
        .write(true)
        .open(name.to_str().unwrap())
        .unwrap();
    (File::from(controller), user)
}

// Answers the queries crossterm sends so they don't wait for a timeout.
fn answer_terminal_queries(mut controller: File) {
    let mut recent = [0; 4];
    let mut byte = [0];
    while controller.read_exact(&mut byte).is_ok() {
        recent.rotate_left(1);
        recent[3] = byte[0];
        if recent[1..] == *b"\x1b[c" {
            controller.write_all(b"\x1b[?62c").unwrap();
        }
        if recent == *b"\x1b[6n" {
            CURSOR_QUERIED.store(true, Ordering::Relaxed);
            controller.write_all(b"\x1b[1;1R").unwrap();
        }
    }
}

#[component]
fn Editor(mut hooks: Hooks) -> impl Into<AnyElement<'static>> {
    let system = hooks.use_context::<SystemContext>().clone();
    let mut resumed = hooks.use_state(|| false);
    let edit = hooks.use_async_handler({
        let system = system.clone();
        move |()| {
            let system = system.clone();
            async move {
                // Typed just before the handoff, so crossterm reads it ahead.
                type_keys("x");
                thread::sleep(Duration::from_millis(50));
                system.suspend(async {}).await.unwrap();
                resumed.set(true);
                type_keys("q");
            }
        }
    });
    hooks.use_terminal_events(move |event| {
        if let TerminalEvent::Key(KeyEvent {
            code: KeyCode::Char(key),
            kind: KeyEventKind::Press,
            ..
        }) = event
        {
            KEYS.lock().unwrap().push((key, resumed.get()));
            match key {
                'e' => edit(()),
                'q' => system.exit(),
                _ => {}
            }
        }
    });
    element!(Text(content: "Press e to edit"))
}

#[test]
fn input_read_ahead_before_a_suspension_is_not_replayed_after_it() {
    let (controller, user) = open_pty();
    TERMINAL.set(controller.try_clone().unwrap()).unwrap();
    thread::spawn(move || answer_terminal_queries(controller));
    let saved_stdout = rustix::io::dup(stdio::stdout()).unwrap();
    stdio::dup2_stdin(&user).unwrap();
    stdio::dup2_stdout(&user).unwrap();

    type_keys("e");
    let result = smol::block_on(element!(Editor).render_loop());
    stdio::dup2_stdout(&saved_stdout).unwrap();
    result.unwrap();

    assert_eq!(*KEYS.lock().unwrap(), [('e', false), ('q', true)]);
    assert!(!CURSOR_QUERIED.load(Ordering::Relaxed));
}
