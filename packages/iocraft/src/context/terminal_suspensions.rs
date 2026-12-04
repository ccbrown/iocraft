use crate::terminal::Terminal;
use futures::{channel::oneshot, future::BoxFuture, FutureExt};
use std::{future::Future, io, mem, sync::Mutex};

pub(crate) type SuspensionCompletion = Box<dyn FnOnce() + Send>;

pub(crate) trait SuspensionRequest: Send {
    fn is_canceled(&self) -> bool;

    fn start<'a>(
        self: Box<Self>,
        terminal: &'a mut Terminal<'_>,
    ) -> BoxFuture<'a, SuspensionCompletion>;
}

struct Request<F, T> {
    work: F,
    sender: oneshot::Sender<io::Result<T>>,
}

impl<F, T> SuspensionRequest for Request<F, T>
where
    F: Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    fn is_canceled(&self) -> bool {
        self.sender.is_canceled()
    }

    fn start<'a>(
        self: Box<Self>,
        terminal: &'a mut Terminal<'_>,
    ) -> BoxFuture<'a, SuspensionCompletion> {
        let Self { work, sender } = *self;
        async move {
            let result = terminal.suspend(work).await;
            let complete: SuspensionCompletion = Box::new(move || {
                let _ = sender.send(result);
            });
            complete
        }
        .boxed()
    }
}

#[derive(Default)]
enum Slot {
    #[default]
    Idle,
    Pending(Box<dyn SuspensionRequest>),
    Active,
}

#[derive(Default)]
pub(crate) struct TerminalSuspensions(Mutex<Slot>);

impl TerminalSuspensions {
    pub fn request<F, T>(&self, work: F) -> io::Result<oneshot::Receiver<io::Result<T>>>
    where
        F: Future<Output = T> + Send + 'static,
        T: Send + 'static,
    {
        let (sender, receiver) = oneshot::channel();
        let mut slot = self.0.lock().unwrap();
        if !matches!(*slot, Slot::Idle) {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        *slot = Slot::Pending(Box::new(Request { work, sender }));
        Ok(receiver)
    }

    pub fn has_pending(&self) -> bool {
        matches!(*self.0.lock().unwrap(), Slot::Pending(_))
    }

    /// Takes the pending request, if it hasn't been canceled, and marks the terminal as suspended
    /// until [`finish`](Self::finish) is called.
    pub fn take(&self) -> Option<Box<dyn SuspensionRequest>> {
        let mut slot = self.0.lock().unwrap();
        match mem::take(&mut *slot) {
            Slot::Pending(request) if !request.is_canceled() => {
                *slot = Slot::Active;
                Some(request)
            }
            Slot::Pending(_) => None,
            previous => {
                *slot = previous;
                None
            }
        }
    }

    pub fn finish(&self) {
        *self.0.lock().unwrap() = Slot::Idle;
    }
}
