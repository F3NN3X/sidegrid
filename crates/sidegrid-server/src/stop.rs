//! That the server is to stop: asked by the app, by the end of the Windows session, or from the keyboard.
use tokio::sync::watch;

#[derive(Clone)]
pub struct Stop(watch::Sender<bool>);

impl Default for Stop {
    fn default() -> Self {
        Self(watch::Sender::new(false))
    }
}

impl Stop {
    pub fn begin(&self) {
        self.0.send_replace(true);
    }

    pub fn begun(&self) -> bool {
        *self.0.borrow()
    }

    pub async fn wait(&self) {
        // It cannot fail: the sender is held here.
        let _ = self.0.subscribe().wait_for(|stop| *stop).await;
    }
}
