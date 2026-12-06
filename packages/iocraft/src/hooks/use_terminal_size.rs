use crate::{
    hooks::{UseState, UseTerminalEvents},
    Hooks, TerminalEvent,
};

mod private {
    pub trait Sealed {}
    impl Sealed for crate::Hooks<'_, '_> {}
}

/// `UseTerminalSize` is a hook that returns the current terminal size.
pub trait UseTerminalSize: private::Sealed {
    /// Returns the current terminal size as a tuple of `(width, height)`.
    fn use_terminal_size(&mut self) -> (u16, u16);
}

impl UseTerminalSize for Hooks<'_, '_> {
    fn use_terminal_size(&mut self) -> (u16, u16) {
        let initial_size = self.terminal_size().unwrap_or((0, 0));
        let mut size = self.use_state(|| initial_size);
        self.use_terminal_events(move |event| {
            if let TerminalEvent::Resize(width, height) = event {
                if size.get() != (width, height) {
                    size.set((width, height));
                }
            }
        });
        size.get()
    }
}

#[cfg(test)]
mod tests {
    use crate::prelude::*;
    use futures::stream::StreamExt;
    use macro_rules_attribute::apply;
    use smol_macros::test;

    #[component]
    fn MyComponent(mut hooks: Hooks) -> impl Into<AnyElement<'static>> {
        let system = hooks.use_context::<SystemContext>();
        let (width, height) = hooks.use_terminal_size();

        if width == 100 && height == 40 {
            system.exit();
        }

        element! {
            Text(content: format!("{}x{}", width, height))
        }
    }

    #[apply(test!)]
    async fn test_use_terminal_size() {
        let actual = element!(MyComponent)
            .mock_terminal_render_loop(MockTerminalConfig::with_events(futures::stream::iter(
                vec![TerminalEvent::Resize(100, 40)],
            )))
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .await;
        assert_eq!(actual.last().unwrap(), "100x40\n");
    }

    #[apply(test!)]
    async fn duplicate_resize_does_not_update_the_component() {
        use futures::{channel::mpsc, FutureExt};
        use std::sync::{
            atomic::{AtomicUsize, Ordering::Relaxed},
            Arc,
        };

        #[derive(Default, Props)]
        struct ProbeProps {
            updates: Arc<AtomicUsize>,
        }

        #[component]
        fn Probe(mut hooks: Hooks, props: &ProbeProps) -> impl Into<AnyElement<'static>> {
            props.updates.fetch_add(1, Relaxed);
            let (width, height) = hooks.use_terminal_size();
            element!(Text(content: format!("{width}x{height}")))
        }

        let updates = Arc::new(AtomicUsize::new(0));
        let (sender, events) = mpsc::unbounded();
        let mut app = element!(Probe(updates: Arc::clone(&updates)));
        let mut frames = app.mock_terminal_render_loop(MockTerminalConfig::with_events(events));
        frames.next().await.unwrap();
        let resize = |width, height| {
            sender
                .unbounded_send(TerminalEvent::Resize(width, height))
                .unwrap();
        };

        resize(80, 24);
        assert_eq!(frames.next().await.unwrap().to_string(), "80x24\n");
        let before = updates.load(Relaxed);
        resize(80, 24);
        for _ in 0..4 {
            assert!(frames.next().now_or_never().is_none());
        }
        assert_eq!(updates.load(Relaxed), before);

        resize(80, 30);
        assert_eq!(frames.next().await.unwrap().to_string(), "80x30\n");
        resize(100, 30);
        assert_eq!(frames.next().await.unwrap().to_string(), "100x30\n");
    }
}
