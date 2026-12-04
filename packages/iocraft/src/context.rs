use crate::backend::Passthrough;
use core::{
    any::Any,
    cell::{Ref, RefCell, RefMut},
    future::{poll_fn, Future},
    mem,
    sync::atomic::{AtomicBool, AtomicU8, Ordering},
    task::{Poll, Waker},
};
use std::{
    io,
    sync::{Arc, Mutex, Weak},
};

mod terminal_suspensions;
pub(crate) use terminal_suspensions::TerminalSuspensions;

const MOUSE_CAPTURE_UNSET: u8 = 0;
const MOUSE_CAPTURE_DISABLED: u8 = 1;
const MOUSE_CAPTURE_ENABLED: u8 = 2;

#[derive(Default)]
struct SystemContextInner {
    should_exit: AtomicBool,
    mouse_capture: AtomicU8,
    output: Mutex<Vec<Passthrough<'static>>>,
    suspensions: Mutex<Weak<TerminalSuspensions>>,
    has_changed: AtomicBool,
    waker: Mutex<Option<Waker>>,
}

/// The system context, which is always available to all components.
///
/// The context is a cheap handle that can be cloned and moved into event handlers or futures.
///
/// # Example
///
/// ```
/// # use iocraft::prelude::*;
/// #[component]
/// fn Example(mut hooks: Hooks) -> impl Into<AnyElement<'static>> {
///     let system = hooks.use_context::<SystemContext>().clone();
///
///     hooks.use_terminal_events(move |event| match event {
///         TerminalEvent::Key(KeyEvent { code: KeyCode::Char('q'), .. }) => system.exit(),
///         _ => {}
///     });
///
///     element! {
///         Text(content: "Press \"q\" to quit.")
///     }
/// }
/// ```
#[derive(Clone)]
pub struct SystemContext {
    inner: Arc<SystemContextInner>,
}

impl SystemContext {
    pub(crate) fn new() -> Self {
        Self {
            inner: Arc::default(),
        }
    }

    /// Causes a dynamic render loop to exit and return to the caller.
    ///
    /// If called while a component is rendering, the current render pass is completed before
    /// exiting. Otherwise, such as when called from an event handler or future, the loop exits
    /// without starting another render pass, so any state changes made alongside the call will not
    /// be displayed. To render a final frame before exiting, set some state instead and call this
    /// method from the component when that state is observed.
    ///
    /// If the terminal is suspended, the loop waits for the active handoff to finish before
    /// exiting.
    pub fn exit(&self) {
        if !self.inner.should_exit.swap(true, Ordering::Relaxed) {
            self.notify();
        }
    }

    pub(crate) fn should_exit(&self) -> bool {
        self.inner.should_exit.load(Ordering::Relaxed)
    }

    /// Temporarily releases the terminal to run a future, such as an interactive editor.
    ///
    /// Terminal input, rendering, and component hooks pause until the future completes.
    /// Independent executor tasks can continue running during the handoff. The terminal is
    /// restored before this method returns the future's output. If the terminal can't be
    /// restored, the output is still returned and the render loop may end with that error.
    ///
    /// While the terminal is suspended, Ctrl-C sends an interrupt signal to this process as well
    /// as to any child process it's running, which terminates the program by default.
    ///
    /// Custom terminal backends that manage terminal settings must implement
    /// [`suspend`](crate::backend::TerminalBackend::suspend) and
    /// [`resume`](crate::backend::TerminalBackend::resume) to release and reclaim them.
    ///
    /// Returns [`io::ErrorKind::NotConnected`] without a running terminal render loop and
    /// [`io::ErrorKind::WouldBlock`] if another suspension is pending or active. If the terminal
    /// can't be released, returns that error without running the future. If the loop ends
    /// before the future completes, returns [`io::ErrorKind::BrokenPipe`].
    /// Dropping the request before it starts skips the work. Once started, the render loop
    /// drives the work even if the caller stops awaiting its result.
    pub async fn suspend<F, T>(&self, work: F) -> io::Result<T>
    where
        F: Future<Output = T> + Send + 'static,
        T: Send + 'static,
    {
        let suspensions = self.inner.suspensions.lock().unwrap().upgrade();
        let suspensions = suspensions.ok_or(io::ErrorKind::NotConnected)?;
        let request = suspensions.request(work)?;
        drop(suspensions);
        self.notify();
        request.wait().await
    }

    pub(crate) fn open_terminal_suspensions(&self) -> Arc<TerminalSuspensions> {
        let suspensions = Arc::new(TerminalSuspensions::default());
        *self.inner.suspensions.lock().unwrap() = Arc::downgrade(&suspensions);
        suspensions
    }

    /// Toggles mouse capture on the terminal. If called from a component that is being dynamically
    /// rendered, mouse capture will be enabled or disabled after the current render pass.
    pub fn set_mouse_capture(&self, enabled: bool) {
        let value = if enabled {
            MOUSE_CAPTURE_ENABLED
        } else {
            MOUSE_CAPTURE_DISABLED
        };
        if self.inner.mouse_capture.swap(value, Ordering::Relaxed) != value {
            self.notify();
        }
    }

    pub(crate) fn mouse_capture(&self) -> Option<bool> {
        match self.inner.mouse_capture.load(Ordering::Relaxed) {
            MOUSE_CAPTURE_UNSET => None,
            value => Some(value == MOUSE_CAPTURE_ENABLED),
        }
    }

    pub(crate) fn queue_output(&self, message: Passthrough<'static>) {
        self.inner.output.lock().unwrap().push(message);
        self.notify();
    }

    pub(crate) fn take_output(&self) -> Vec<Passthrough<'static>> {
        mem::take(&mut *self.inner.output.lock().unwrap())
    }

    fn notify(&self) {
        self.inner.has_changed.store(true, Ordering::Release);
        // XXX: The lock must be released before waking, since wakers may queue output themselves.
        let waker = self.inner.waker.lock().unwrap().take();
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// Discards pending change notifications. The render loop calls this after each render pass,
    /// before applying the context's state, so that changes made during the pass don't trigger
    /// another one.
    pub(crate) fn clear_changes(&self) {
        self.inner.has_changed.swap(false, Ordering::Acquire);
    }

    /// Resolves once a change has been made since the last time this resolved.
    pub(crate) async fn wait(&self) {
        poll_fn(|cx| {
            let waker = cx.waker().clone();
            // XXX: The replaced waker must be dropped after the lock is released, since dropping
            // it may queue output.
            let prev_waker = self.inner.waker.lock().unwrap().replace(waker);
            drop(prev_waker);
            if self.inner.has_changed.swap(false, Ordering::Acquire) {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await
    }
}

/// A context that can be passed to components.
pub enum Context<'a> {
    /// Provides the context via a mutable reference. Children will be able to get mutable or
    /// immutable references to the context.
    Mut(&'a mut (dyn Any + Send + Sync)),
    /// Provides the context via an immutable reference. Children will not be able to get a mutable
    /// reference to the context.
    Ref(&'a (dyn Any + Send + Sync)),
    /// Provides the context via an owned value. Children will be able to get mutable or immutable
    /// references to the context.
    Owned(Box<dyn Any + Send + Sync>),
}

impl<'a> Context<'a> {
    /// Creates a new context from an owned value. Children will be able to get mutable or
    /// immutable references to the context.
    pub fn owned<T: Any + Send + Sync>(context: T) -> Self {
        Context::Owned(Box::new(context))
    }

    /// Creates a new context from a mutable reference. Children will be able to get mutable or
    /// immutable references to the context.
    pub fn from_mut<T: Any + Send + Sync>(context: &'a mut T) -> Self {
        Context::Mut(context)
    }

    /// Creates a new context from an immutable reference. Children will not be able to get a
    /// mutable reference to the context.
    pub fn from_ref<T: Any + Send + Sync>(context: &'a T) -> Self {
        Context::Ref(context)
    }

    #[doc(hidden)]
    pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
        match self {
            Context::Mut(context) => context.downcast_ref::<T>(),
            Context::Ref(context) => context.downcast_ref::<T>(),
            Context::Owned(context) => context.downcast_ref::<T>(),
        }
    }

    #[doc(hidden)]
    pub fn downcast_mut<T: Any>(&mut self) -> Option<&mut T> {
        match self {
            Context::Mut(context) => context.downcast_mut::<T>(),
            Context::Ref(_) => None,
            Context::Owned(context) => context.downcast_mut::<T>(),
        }
    }

    #[doc(hidden)]
    pub fn borrow(&mut self) -> Context<'_> {
        match self {
            Context::Mut(context) => Context::Mut(*context),
            Context::Ref(context) => Context::Ref(*context),
            Context::Owned(context) => Context::Mut(&mut **context),
        }
    }
}

#[doc(hidden)]
pub struct ContextStack<'a> {
    contexts: Vec<RefCell<Context<'a>>>,
}

impl<'a> ContextStack<'a> {
    pub(crate) fn root(root_context: &'a mut (dyn Any + Send + Sync)) -> Self {
        Self {
            contexts: vec![RefCell::new(Context::Mut(root_context))],
        }
    }

    pub(crate) fn with_context<'b, F>(&'b mut self, context: Option<Context<'b>>, f: F)
    where
        F: FnOnce(&mut ContextStack),
    {
        if let Some(context) = context {
            // SAFETY: Mutable references to this struct are invariant over 'a, so in order to
            // append a shorter-lived context, we need to transmute 'a to the shorter lifetime.
            //
            // This is only safe because we don't allow any other changes to the stack, and we
            // revert the stack right after the call.
            let shorter_lived_self =
                unsafe { mem::transmute::<&mut Self, &mut ContextStack<'b>>(self) };
            shorter_lived_self.contexts.push(RefCell::new(context));
            f(shorter_lived_self);
            shorter_lived_self.contexts.pop();
        } else {
            f(self);
        }
    }

    pub fn get_context<T: Any>(&self) -> Option<Ref<'_, T>> {
        for context in self.contexts.iter().rev() {
            if let Ok(context) = context.try_borrow() {
                if let Ok(ret) = Ref::filter_map(context, |context| context.downcast_ref::<T>()) {
                    return Some(ret);
                }
            }
        }
        None
    }

    pub fn get_context_mut<T: Any>(&self) -> Option<RefMut<'_, T>> {
        for context in self.contexts.iter().rev() {
            if let Ok(context) = context.try_borrow_mut() {
                if let Ok(ret) = RefMut::filter_map(context, |context| context.downcast_mut::<T>())
                {
                    return Some(ret);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        element::Output,
        terminal::{MockTerminalConfig, Terminal},
    };
    use core::task::Context as TaskContext;
    use futures::{
        task::{noop_waker, noop_waker_ref},
        FutureExt,
    };
    use std::{
        panic::{RefUnwindSafe, UnwindSafe},
        task::Wake,
    };

    #[test]
    fn test_suspension_requires_a_live_render_loop() {
        let system = SystemContext::new();
        let get_draft = || async { String::from("edited draft") };
        let disconnected = smol::block_on(system.suspend(get_draft())).unwrap_err();
        assert_eq!(disconnected.kind(), io::ErrorKind::NotConnected);

        let suspensions = system.open_terminal_suspensions();
        let mut request = Box::pin(system.suspend(get_draft()));
        let mut cx = TaskContext::from_waker(noop_waker_ref());
        assert!(request.poll_unpin(&mut cx).is_pending());
        let busy = smol::block_on(system.suspend(get_draft())).unwrap_err();
        assert_eq!(busy.kind(), io::ErrorKind::WouldBlock);

        drop(suspensions);
        let closed = smol::block_on(request).unwrap_err();
        assert_eq!(closed.kind(), io::ErrorKind::BrokenPipe);
        let disconnected = smol::block_on(system.suspend(get_draft())).unwrap_err();
        assert_eq!(disconnected.kind(), io::ErrorKind::NotConnected);
    }

    #[test]
    fn test_dropped_pending_suspension_is_skipped() {
        let system = SystemContext::new();
        let suspensions = system.open_terminal_suspensions();
        let draft = Arc::new(String::from("canceled draft"));
        let captured_draft = Arc::clone(&draft);
        let mut request = Box::pin(system.suspend(async move { captured_draft }));
        let mut cx = TaskContext::from_waker(noop_waker_ref());
        assert!(request.poll_unpin(&mut cx).is_pending());
        assert_eq!(Arc::strong_count(&draft), 2);
        drop(request);
        assert_eq!(Arc::strong_count(&draft), 1);
        assert!(!suspensions.has_pending());
        assert!(suspensions.take().is_none());
    }

    #[test]
    fn test_canceled_pending_suspension_does_not_block_a_retry() {
        let system = SystemContext::new();
        let suspensions = system.open_terminal_suspensions();
        let mut cx = TaskContext::from_waker(noop_waker_ref());
        let mut canceled = Box::pin(system.suspend(async { "first draft" }));
        assert!(canceled.poll_unpin(&mut cx).is_pending());
        drop(canceled);

        let mut retry = Box::pin(system.suspend(async { "second draft" }));
        assert!(retry.poll_unpin(&mut cx).is_pending());
        assert!(suspensions.has_pending());
        let (mut terminal, _) = Terminal::mock(MockTerminalConfig::default());
        let complete = smol::block_on(suspensions.take().unwrap().start(&mut terminal));
        suspensions.finish();
        complete();
        assert_eq!(smol::block_on(retry).unwrap(), "second draft");
    }

    #[test]
    fn test_waker_can_queue_output_when_dropped() {
        struct QueueOnDrop(SystemContext);

        #[allow(clippy::manual_noop_waker)]
        impl Wake for QueueOnDrop {
            fn wake(self: Arc<Self>) {}
        }

        impl Drop for QueueOnDrop {
            fn drop(&mut self) {
                self.0.queue_output(Passthrough {
                    stream: Output::Stdout,
                    content: "dropped".into(),
                    newline: true,
                });
            }
        }

        let (sender, receiver) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let system = SystemContext::new();
            let waker = Waker::from(Arc::new(QueueOnDrop(system.clone())));
            let mut wait = system.wait().boxed();
            assert!(wait
                .poll_unpin(&mut TaskContext::from_waker(&waker))
                .is_pending());
            drop(waker);
            // Replacing the registered waker drops its last reference.
            assert!(wait
                .poll_unpin(&mut TaskContext::from_waker(&noop_waker()))
                .is_ready());
            sender.send(system.take_output().len()).unwrap();
        });
        assert_eq!(
            receiver
                .recv_timeout(std::time::Duration::from_secs(5))
                .expect("dropping a waker must not deadlock"),
            1
        );
        worker.join().unwrap();
    }

    #[test]
    fn test_system_context_auto_traits() {
        fn assert_traits<T: Send + Sync + UnwindSafe + RefUnwindSafe>() {}
        assert_traits::<SystemContext>();
    }
}
