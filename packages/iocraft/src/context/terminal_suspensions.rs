use crate::terminal::Terminal;
use futures::{channel::oneshot, future::BoxFuture, FutureExt};
use std::{
    future::Future,
    io, mem,
    sync::{Arc, Mutex, Weak},
};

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

impl Slot {
    fn is_idle(&self) -> bool {
        match self {
            Slot::Idle => true,
            Slot::Pending(request) => request.is_canceled(),
            Slot::Active => false,
        }
    }
}

#[derive(Default)]
pub(crate) struct TerminalSuspensions(Mutex<Slot>);

pub(crate) struct PendingSuspension<T> {
    receiver: oneshot::Receiver<io::Result<T>>,
    suspensions: Weak<TerminalSuspensions>,
}

impl<T> PendingSuspension<T> {
    pub async fn wait(mut self) -> io::Result<T> {
        (&mut self.receiver)
            .await
            .unwrap_or_else(|_| Err(io::ErrorKind::BrokenPipe.into()))
    }
}

impl<T> Drop for PendingSuspension<T> {
    fn drop(&mut self) {
        self.receiver.close();
        if let Some(suspensions) = self.suspensions.upgrade() {
            suspensions.clear_canceled();
        }
    }
}

impl TerminalSuspensions {
    pub fn request<F, T>(self: &Arc<Self>, work: F) -> io::Result<PendingSuspension<T>>
    where
        F: Future<Output = T> + Send + 'static,
        T: Send + 'static,
    {
        let (sender, receiver) = oneshot::channel();
        let mut slot = self.0.lock().unwrap();
        if !slot.is_idle() {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let previous = mem::replace(
            &mut *slot,
            Slot::Pending(Box::new(Request { work, sender })),
        );
        drop(slot);
        drop(previous);
        Ok(PendingSuspension {
            receiver,
            suspensions: Arc::downgrade(self),
        })
    }

    fn clear_canceled(&self) {
        let mut slot = self.0.lock().unwrap();
        if matches!(&*slot, Slot::Pending(request) if request.is_canceled()) {
            let canceled = mem::take(&mut *slot);
            drop(slot);
            drop(canceled);
        }
    }

    pub fn has_pending(&self) -> bool {
        matches!(&*self.0.lock().unwrap(), Slot::Pending(request) if !request.is_canceled())
    }

    // Takes the pending request, if it hasn't been canceled, and marks the terminal as suspended
    // until `finish` is called.
    pub fn take(&self) -> Option<Box<dyn SuspensionRequest>> {
        let mut slot = self.0.lock().unwrap();
        match mem::take(&mut *slot) {
            Slot::Pending(request) if !request.is_canceled() => {
                *slot = Slot::Active;
                Some(request)
            }
            Slot::Pending(request) => {
                drop(slot);
                drop(request);
                None
            }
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
