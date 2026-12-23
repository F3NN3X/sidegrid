//! The sources while they run: on threads of their own, so one that hangs holds up neither a request nor the end of the server.
use super::Values;
use sidegrid_sources::{Host, Running, Source, all, start};
use std::sync::Arc;
use std::time::Duration;
use tokio::runtime::{Builder, Runtime};

/// How long they get to end. One that hasn't by then is left behind.
const LAST: Duration = Duration::from_secs(1);

pub struct Sources {
    runtime: Runtime,
    running: Vec<Running>,
}

/// The sources to run: every one there is, or those `SIDEGRID_SOURCES` names. A test takes the ones that don't look at this PC.
pub fn chosen() -> Vec<Arc<dyn Source>> {
    all().into_iter().filter(|s| is_chosen(s.id())).collect()
}

/// Whether this one may be asked. Themely, which is no source, has a name there too.
pub fn is_chosen(id: &str) -> bool {
    let only = std::env::var("SIDEGRID_SOURCES").ok();
    only.is_none_or(|only| only.split(',').any(|own| own == id))
}

impl Sources {
    pub fn start(sources: Vec<Arc<dyn Source>>, values: &Arc<Values>) -> std::io::Result<Self> {
        let runtime = Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("sources")
            .enable_all()
            .build()?;
        let inside = runtime.enter();
        let begin = |source| start(source, Arc::clone(values) as Arc<dyn Host>);
        let ids: Vec<_> = sources.iter().map(|s| (s.id(), s.declares())).collect();
        let running: Vec<_> = sources.into_iter().map(begin).collect();
        drop(inside);
        values.commands.reach(ids.into_iter().zip(&running));
        Ok(Self { runtime, running })
    }

    /// Not to be called from a task.
    pub fn stop(self) {
        let ends: Vec<_> = self.running.into_iter().map(Running::stop).collect();
        let _ = self.runtime.block_on(async {
            tokio::time::timeout(LAST, futures_util::future::join_all(ends)).await
        });
        self.runtime.shutdown_background();
    }
}
