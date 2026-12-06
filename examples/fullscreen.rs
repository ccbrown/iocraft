use chrono::Local;
use iocraft::prelude::*;
use std::{backtrace::Backtrace, sync::Mutex, time::Duration};

static PANIC_REPORT: Mutex<Option<String>> = Mutex::new(None);

#[component]
fn Example(mut hooks: Hooks) -> impl Into<AnyElement<'static>> {
    let (width, height) = hooks.use_terminal_size();
    let system = hooks.use_context::<SystemContext>().clone();
    let mut time = hooks.use_state(Local::now);

    hooks.use_future(async move {
        loop {
            smol::Timer::after(Duration::from_secs(1)).await;
            time.set(Local::now());
        }
    });

    hooks.use_terminal_events({
        move |event| match event {
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Char('q'),
                kind,
                ..
            }) if kind != KeyEventKind::Release => system.exit(),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Char('p'),
                kind,
                ..
            }) if kind != KeyEventKind::Release => panic!("oh no!"),
            _ => {}
        }
    });

    element! {
        View(
            width,
            height,
            background_color: Color::DarkGrey,
            border_style: BorderStyle::Double,
            border_color: Color::Blue,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
        ) {
            View(
                border_style: BorderStyle::Round,
                border_color: Color::Blue,
                margin_bottom: 2,
                padding_top: 2,
                padding_bottom: 2,
                padding_left: 8,
                padding_right: 8,
            ) {
                Text(content: format!("Current Time: {}", time.get().format("%r")))
            }
            Text(content: "Press \"q\" to quit or \"p\" to panic.")
        }
    }
}

fn main() {
    // Anything printed while the alternate screen is active is discarded when it is left, so
    // the default panic output would be lost. Record the panic instead and print it once the
    // unwinding has restored the terminal.
    std::panic::set_hook(Box::new(|info| {
        if let Ok(mut report) = PANIC_REPORT.lock() {
            *report = Some(format!("{info}\n{}", Backtrace::capture()));
        }
    }));

    if std::panic::catch_unwind(|| smol::block_on(element!(Example).fullscreen()).unwrap()).is_err()
    {
        let report = PANIC_REPORT.lock().unwrap().take();
        if let Some(report) = report {
            eprintln!("{report}");
        }
        std::process::exit(101);
    }
}
