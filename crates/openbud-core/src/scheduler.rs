use crate::OpenBudEngine;
use std::time::Duration;
use tracing::{info, warn};

pub fn spawn_scheduler(engine: OpenBudEngine) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(15));
        let mut tick_count: u64 = 0;
        loop {
            interval.tick().await;
            tick_count += 1;

            // Approval expiry: decisions left pending too long are rejected
            // so waiting runs are never parked forever.
            if let Err(e) = engine.expire_stale_approvals().await {
                warn!("Approval expiry sweep failed: {e}");
            }

            // Runtime supervision (~60s cadence): re-probe OpenCode health,
            // respawn the default server if it died, keep the UI truthful.
            if tick_count.is_multiple_of(4) {
                engine.refresh_runtime_status().await;
            }

            // Fail closed: on DB error, do not fire autonomous work.
            if engine.db.is_kill_switch_paused().unwrap_or(true) {
                continue;
            }

            match engine.db.due_routines() {
                Ok(routines) => {
                    for routine in routines {
                        info!("Enqueueing due routine: {} ({})", routine.title, routine.id);
                        if let Err(e) = engine.run_routine_now(&routine.id).await {
                            warn!("Routine {} enqueue failed: {}", routine.id, e);
                        }
                    }
                }
                Err(e) => warn!("Failed to query due routines: {}", e),
            }
        }
    });
}
