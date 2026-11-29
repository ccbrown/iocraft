use futures::{channel::oneshot, future::BoxFuture, FutureExt};
use std::{future::Future, io, mem, sync::Mutex};

pub(crate) type SuspensionCompletion = Box<dyn FnOnce() + Send>;
type Suspension = BoxFuture<'static, SuspensionCompletion>;
pub(crate) type SuspensionRequest = Box<dyn FnOnce() -> Option<Suspension> + Send>;

#[derive(Default)]
enum Slot {
    #[default]
    Idle,
    Pending(SuspensionRequest),
    Active,
}

#[derive(Default)]
pub(crate) struct TerminalSuspensions(Mutex<Slot>);

impl TerminalSuspensions {
    pub fn request<F, T>(&self, work: F) -> io::Result<oneshot::Receiver<T>>
    where
        F: Future<Output = T> + Send + 'static,
        T: Send + 'static,
    {
        let (sender, receiver) = oneshot::channel();
        let mut slot = self.0.lock().unwrap();
        if !matches!(*slot, Slot::Idle) {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        *slot = Slot::Pending(Box::new(move || {
            if sender.is_canceled() {
                return None;
            }
            Some(
                async move {
                    let output = work.await;
                    let complete: SuspensionCompletion = Box::new(move || {
                        let _ = sender.send(output);
                    });
                    complete
                }
                .boxed(),
            )
        }));
        Ok(receiver)
    }

    pub fn has_pending(&self) -> bool {
        matches!(*self.0.lock().unwrap(), Slot::Pending(_))
    }

    pub fn take(&self) -> Option<SuspensionRequest> {
        let mut slot = self.0.lock().unwrap();
        match mem::replace(&mut *slot, Slot::Active) {
            Slot::Pending(request) => Some(request),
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
