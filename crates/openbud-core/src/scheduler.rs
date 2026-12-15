use crate::OpenBudEngine;
use std::time::Duration;
use tracing::{info, warn};

pub fn spawn_scheduler(engine: OpenBudEngine) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(15));
        loop {
            interval.tick().await;
            if engine.db.is_kill_switch_paused().unwrap_or(false) {
                continue;
            }
            match engine.db.due_routines() {
                Ok(routines) => {
                    for routine in routines {
                        info!("Running due routine: {} ({})", routine.title, routine.id);
                        if let Err(e) = engine.run_routine_now(&routine.id).await {
                            warn!("Routine {} failed: {}", routine.id, e);
                        }
                    }
                }
                Err(e) => warn!("Failed to query due routines: {}", e),
            }
        }
    });
}
