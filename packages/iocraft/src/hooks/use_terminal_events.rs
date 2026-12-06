use crate::{ComponentUpdater, FullscreenMouseEvent, Hook, Hooks, TerminalEvent, TerminalEvents};
use core::{
    pin::{pin, Pin},
    task::{Context, Poll},
};
use futures::stream::Stream;
use taffy::{Point, Rect, Size};

mod private {
    pub trait Sealed {}
    impl Sealed for crate::Hooks<'_, '_> {}
}

/// `UseTerminalEvents` is a hook that allows you to listen for user input such as key strokes.
///
/// # Example
///
/// ```
/// # use iocraft::prelude::*;
/// # use unicode_width::UnicodeWidthStr;
/// const AREA_WIDTH: u32 = 80;
/// const AREA_HEIGHT: u32 = 11;
/// const FACE: &str = "👾";
///
/// #[component]
/// fn Example(mut hooks: Hooks) -> impl Into<AnyElement<'static>> {
///     let system = hooks.use_context::<SystemContext>();
///     let mut x = hooks.use_state(|| 0);
///     let mut y = hooks.use_state(|| 0);
///     let mut should_exit = hooks.use_state(|| false);
///
///     hooks.use_terminal_events({
///         move |event| match event {
///             TerminalEvent::Key(KeyEvent { code, kind, .. }) if kind != KeyEventKind::Release => {
///                 match code {
///                     KeyCode::Char('q') => should_exit.set(true),
///                     KeyCode::Up => y.set((y.get() as i32 - 1).max(0) as _),
///                     KeyCode::Down => y.set((y.get() + 1).min(AREA_HEIGHT - 1)),
///                     KeyCode::Left => x.set((x.get() as i32 - 1).max(0) as _),
///                     KeyCode::Right => x.set((x.get() + 1).min(AREA_WIDTH - FACE.width() as u32)),
///                     _ => {}
///                 }
///             }
///             _ => {}
///         }
///     });
///
///     if should_exit.get() {
///         system.exit();
///     }
///
///     element! {
///         View(
///             flex_direction: FlexDirection::Column,
///             padding: 2,
///             align_items: AlignItems::Center
///         ) {
///             Text(content: "Use arrow keys to move. Press \"q\" to exit.")
///             View(
///                 border_style: BorderStyle::Round,
///                 border_color: Color::Green,
///                 height: AREA_HEIGHT + 2,
///                 width: AREA_WIDTH + 2,
///             ) {
///                 #(if should_exit.get() {
///                     element! {
///                         View(
///                             width: 100pct,
///                             height: 100pct,
///                             justify_content: JustifyContent::Center,
///                             align_items: AlignItems::Center,
///                         ) {
///                             Text(content: format!("Goodbye! {}", FACE))
///                         }
///                     }
///                 } else {
///                     element! {
///                         View(
///                             padding_left: x.get(),
///                             padding_top: y.get(),
///                         ) {
///                             Text(content: FACE)
///                         }
///                     }
///                 })
///             }
///         }
///     }
/// }
/// ```
pub trait UseTerminalEvents: private::Sealed {
    /// Defines a callback to be invoked whenever a terminal event occurs.
    ///
    /// This hook will be called for all terminal events, including those that occur outside of the
    /// component. If you only want to listen for events within the component, use
    /// [`Self::use_local_terminal_events`] instead.
    fn use_terminal_events<F>(&mut self, f: F)
    where
        F: FnMut(TerminalEvent) + Send + 'static;

    /// Defines a callback to be invoked whenever a terminal event occurs within a component.
    ///
    /// Unlike [`Self::use_terminal_events`], this hook ignores mouse events outside the component's
    /// visible area, including ancestor clipping. Coordinates are relative to the component's
    /// original, unclipped origin and are clamped to `u16::MAX` on each axis.
    fn use_local_terminal_events<F>(&mut self, f: F)
    where
        F: FnMut(TerminalEvent) + Send + 'static;
}

impl UseTerminalEvents for Hooks<'_, '_> {
    fn use_terminal_events<F>(&mut self, f: F)
    where
        F: FnMut(TerminalEvent) + Send + 'static,
    {
        let h = self.use_hook(move || UseTerminalEventsImpl {
            events: None,
            component_location: Default::default(),
            in_component: false,
            f: None,
        });
        h.f = Some(Box::new(f));
    }

    fn use_local_terminal_events<F>(&mut self, f: F)
    where
        F: FnMut(TerminalEvent) + Send + 'static,
    {
        let h = self.use_hook(move || UseTerminalEventsImpl {
            events: None,
            component_location: Default::default(),
            in_component: true,
            f: None,
        });
        h.f = Some(Box::new(f));
    }
}

struct UseTerminalEventsImpl {
    events: Option<TerminalEvents>,
    component_location: (Point<i64>, Size<i64>, Rect<i64>),
    in_component: bool,
    f: Option<Box<dyn FnMut(TerminalEvent) + Send + 'static>>,
}

impl Hook for UseTerminalEventsImpl {
    fn poll_change(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        while let Some(Poll::Ready(Some(event))) = self
            .events
            .as_mut()
            .map(|events| pin!(events).poll_next(cx))
        {
            if self.in_component {
                let (location, size, clip) = self.component_location;
                match event {
                    TerminalEvent::FullscreenMouse(event) => {
                        let row = i64::from(event.row);
                        let column = i64::from(event.column);
                        if column < clip.left
                            || column >= clip.right
                            || row < clip.top
                            || row >= clip.bottom
                        {
                            continue;
                        }
                        let row = row.saturating_sub(location.y);
                        let column = column.saturating_sub(location.x);
                        if row >= 0 && column >= 0 && row < size.height && column < size.width {
                            if let Some(f) = &mut self.f {
                                f(TerminalEvent::FullscreenMouse(FullscreenMouseEvent {
                                    row: u16::try_from(row).unwrap_or(u16::MAX),
                                    column: u16::try_from(column).unwrap_or(u16::MAX),
                                    ..event
                                }));
                            }
                        }
                    }
                    TerminalEvent::Key(_)
                    | TerminalEvent::Resize(..)
                    | TerminalEvent::BracketedPaste(_)
                    | TerminalEvent::FocusGained
                    | TerminalEvent::FocusLost => {
                        if let Some(f) = &mut self.f {
                            f(event);
                        }
                    }
                }
            } else if let Some(f) = &mut self.f {
                f(event);
            }
        }
        Poll::Pending
    }

    fn post_component_update(&mut self, updater: &mut ComponentUpdater) {
        if self.events.is_none() {
            self.events = updater.terminal_events();
        }
    }

    fn post_component_draw(&mut self, drawer: &mut crate::ComponentDrawer) {
        if self.in_component {
            self.component_location = drawer.geometry();
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::prelude::*;
    use crate::MouseButton;
    use futures::stream::{self, StreamExt};
    use macro_rules_attribute::apply;
    use smol_macros::test;
    use std::sync::{Arc, Mutex};

    #[component]
    fn MyComponent(mut hooks: Hooks) -> impl Into<AnyElement<'static>> {
        let system = hooks.use_context::<SystemContext>();
        let mut should_exit = hooks.use_state(|| false);
        hooks.use_terminal_events(move |_event| {
            should_exit.set(true);
        });

        if should_exit.get() {
            system.exit();
            element!(Text(content:"received event")).into_any()
        } else {
            element!(View).into_any()
        }
    }

    #[apply(test!)]
    async fn test_use_terminal_events() {
        let canvases: Vec<_> = element!(MyComponent)
            .mock_terminal_render_loop(MockTerminalConfig::with_events(stream::iter(vec![
                TerminalEvent::Key(KeyEvent {
                    code: KeyCode::Char('f'),
                    modifiers: KeyModifiers::empty(),
                    kind: KeyEventKind::Press,
                }),
            ])))
            .collect()
            .await;
        let actual = canvases.iter().map(|c| c.to_string()).collect::<Vec<_>>();
        let expected = vec!["", "received event\n"];
        assert_eq!(actual, expected);
    }

    #[component]
    fn ExitFromHandler(mut hooks: Hooks) -> impl Into<AnyElement<'static>> {
        let system = hooks.use_context::<SystemContext>().clone();
        hooks.use_terminal_events(move |_event| system.exit());
        element!(Text(content: "waiting"))
    }

    #[apply(test!)]
    async fn test_exit_from_handler() {
        let events = stream::iter(vec![TerminalEvent::Key(KeyEvent {
            code: KeyCode::Char('q'),
            modifiers: KeyModifiers::empty(),
            kind: KeyEventKind::Press,
        })])
        .chain(stream::pending());
        let canvases: Vec<_> = element!(ExitFromHandler)
            .mock_terminal_render_loop(MockTerminalConfig::with_events(events))
            .collect()
            .await;
        let actual = canvases.iter().map(|c| c.to_string()).collect::<Vec<_>>();
        assert_eq!(actual, vec!["waiting\n"]);
    }

    #[component]
    fn MyClickableComponent(mut hooks: Hooks) -> impl Into<AnyElement<'static>> {
        let system = hooks.use_context::<SystemContext>();
        let mut should_exit = hooks.use_state(|| false);
        hooks.use_local_terminal_events(move |event| {
            if let TerminalEvent::FullscreenMouse(FullscreenMouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                row,
                column,
                ..
            }) = event
            {
                assert_eq!(row, 8);
                assert_eq!(column, 8);
                should_exit.set(true);
            }
        });

        if should_exit.get() {
            system.exit();
            element!(Text(content:"received click")).into_any()
        } else {
            element!(View(width: 10, height: 10)).into_any()
        }
    }

    #[apply(test!)]
    async fn test_use_local_terminal_events() {
        let canvases: Vec<_> = element! {
            View(padding: 2) {
                MyClickableComponent
            }
        }
        .mock_terminal_render_loop(MockTerminalConfig::with_events(stream::iter(vec![
            TerminalEvent::FullscreenMouse(FullscreenMouseEvent::new(
                MouseEventKind::Down(MouseButton::Left),
                10,
                10,
            )),
        ])))
        .collect()
        .await;
        let actual = canvases
            .iter()
            .map(|c| c.to_string().trim().to_string())
            .collect::<Vec<_>>();
        assert_eq!(actual, vec!["", "received click"]);
    }

    #[derive(Props)]
    struct FocusRecorderProps {
        #[iocraft(required)]
        events: Arc<Mutex<Vec<&'static str>>>,
    }

    #[component]
    fn FocusRecorder(
        mut hooks: Hooks,
        props: &FocusRecorderProps,
    ) -> impl Into<AnyElement<'static>> {
        let mut quit = hooks.use_state(|| false);
        let events = props.events.clone();
        hooks.use_local_terminal_events(move |event| match event {
            TerminalEvent::FocusGained => events.lock().unwrap().push("gained"),
            TerminalEvent::FocusLost => events.lock().unwrap().push("lost"),
            TerminalEvent::Key(_) => quit.set(true),
            _ => {}
        });
        if quit.get() {
            hooks.use_context_mut::<SystemContext>().exit();
        }
        element!(View(width: 1, height: 1))
    }

    #[apply(test!)]
    async fn test_local_terminal_events_receive_focus_changes() {
        let events = Arc::new(Mutex::new(Vec::new()));
        element!(FocusRecorder(events: events.clone()))
            .mock_terminal_render_loop(MockTerminalConfig::with_events(stream::iter(vec![
                TerminalEvent::FocusLost,
                TerminalEvent::FocusGained,
                TerminalEvent::Key(KeyEvent::new(KeyEventKind::Press, KeyCode::Char('q'))),
            ])))
            .for_each(|_| async {})
            .await;
        assert_eq!(*events.lock().unwrap(), vec!["lost", "gained"]);
    }

    #[derive(Props)]
    struct ClippedMouseTargetProps {
        #[iocraft(required)]
        hits: Arc<Mutex<Vec<(u16, u16)>>>,
        #[iocraft(required)]
        left: i32,
        #[iocraft(required)]
        width: i32,
        #[iocraft(required)]
        height: i32,
    }

    #[component]
    fn ClippedMouseTarget(
        mut hooks: Hooks,
        props: &ClippedMouseTargetProps,
    ) -> impl Into<AnyElement<'static>> {
        let mut quit = hooks.use_state(|| false);
        let hits = props.hits.clone();
        hooks.use_local_terminal_events(move |event| match event {
            TerminalEvent::FullscreenMouse(event) => {
                hits.lock().unwrap().push((event.column, event.row));
            }
            TerminalEvent::Key(_) => quit.set(true),
            _ => {}
        });
        if quit.get() {
            hooks.use_context_mut::<SystemContext>().exit();
        }
        element! {
            View(
                position: Position::Absolute,
                left: props.left,
                width: props.width,
                height: props.height,
            )
        }
    }

    #[apply(test!)]
    async fn test_local_mouse_respects_ancestor_clip_without_moving_origin() {
        let hits = Arc::new(Mutex::new(Vec::new()));
        element! {
            View(width: 10, height: 1) {
                View(width: 4, height: 1, overflow: Overflow::Hidden) {
                    ClippedMouseTarget(hits: hits.clone(), left: -3, width: 10, height: 1)
                }
            }
        }
        .mock_terminal_render_loop(MockTerminalConfig::with_events(stream::iter(vec![
            TerminalEvent::FullscreenMouse(FullscreenMouseEvent::new(
                MouseEventKind::Down(MouseButton::Left),
                0,
                0,
            )),
            TerminalEvent::FullscreenMouse(FullscreenMouseEvent::new(
                MouseEventKind::Down(MouseButton::Left),
                4,
                0,
            )),
            TerminalEvent::Key(KeyEvent::new(KeyEventKind::Press, KeyCode::Char('q'))),
        ])))
        .for_each(|_| async {})
        .await;
        assert_eq!(*hits.lock().unwrap(), vec![(3, 0)]);
    }

    #[apply(test!)]
    async fn test_local_mouse_respects_wide_geometry_after_nested_translation() {
        for (offset, expected_column) in [(20000, 40001), (40000, u16::MAX)] {
            let hits = Arc::new(Mutex::new(Vec::new()));
            element! {
                View(width: 4, height: 1, overflow: Overflow::Hidden) {
                    View(position: Position::Absolute, left: -offset, width: offset * 2 + 4, height: 1) {
                        View(position: Position::Absolute, left: -offset, width: offset * 2 + 2, height: 1, overflow: Overflow::Hidden) {
                            ClippedMouseTarget(hits: hits.clone(), left: 0, width: offset * 2 + 3, height: 1)
                        }
                    }
                }
            }
            .mock_terminal_render_loop(MockTerminalConfig::with_events(stream::iter([
                TerminalEvent::FullscreenMouse(FullscreenMouseEvent::new(
                    MouseEventKind::Down(MouseButton::Left),
                    1,
                    0,
                )),
                TerminalEvent::FullscreenMouse(FullscreenMouseEvent::new(
                    MouseEventKind::Down(MouseButton::Left),
                    2,
                    0,
                )),
                TerminalEvent::Key(KeyEvent::new(KeyEventKind::Press, KeyCode::Char('q'))),
            ])))
            .for_each(|_| async {})
            .await;
            assert_eq!(*hits.lock().unwrap(), vec![(expected_column, 0)]);
        }
    }

    #[apply(test!)]
    async fn test_local_mouse_coordinates_do_not_wrap_at_integer_boundaries() {
        for (width, height, left, target_width, target_height, column, row, expected) in [
            (1, 40001, -32768, 32769, 40001, 0, 40000, (32768, 40000)),
            (40001, 1, 0, 40001, 1, 40000, 0, (40000, 0)),
            (65536, 1, 0, 65536, 1, u16::MAX, 0, (u16::MAX, 0)),
        ] {
            let hits = Arc::new(Mutex::new(Vec::new()));
            element! {
                View(width: width, height: height, overflow: Overflow::Visible) {
                    ClippedMouseTarget(
                        hits: hits.clone(),
                        left: left,
                        width: target_width,
                        height: target_height,
                    )
                }
            }
            .mock_terminal_render_loop(MockTerminalConfig::with_events(stream::iter(vec![
                TerminalEvent::FullscreenMouse(FullscreenMouseEvent::new(
                    MouseEventKind::Down(MouseButton::Left),
                    column,
                    row,
                )),
                TerminalEvent::Key(KeyEvent::new(KeyEventKind::Press, KeyCode::Char('q'))),
            ])))
            .for_each(|_| async {})
            .await;
            assert_eq!(*hits.lock().unwrap(), vec![expected]);
        }
    }
}
