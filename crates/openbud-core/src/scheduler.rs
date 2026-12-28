use crate::OpenBudEngine;
use chrono::{DateTime, Datelike, Duration, TimeZone, Utc};
use chrono_tz::Tz;
use tracing::{info, warn};

/// Next run instant for a routine schedule, computed from `from`.
/// - "interval": every `interval_seconds` (min 60s).
/// - "daily": at `schedule_time` ("HH:MM") in `timezone` (IANA name such as
///   "Europe/London"; falls back to interval math on any parse problem).
///   DST gaps skip to the next day; ambiguous fall-back times use the
///   earliest occurrence.
pub fn compute_next_run(
    kind: &str,
    interval_seconds: i64,
    schedule_time: Option<&str>,
    timezone: Option<&str>,
    from: DateTime<Utc>,
) -> DateTime<Utc> {
    if kind == "daily" {
        if let (Some(tz_name), Some((hour, minute))) = (
            timezone.and_then(|n| n.parse::<Tz>().ok()),
            schedule_time.and_then(parse_hhmm),
        ) {
            let local_from = from.with_timezone(&tz_name);
            for add_days in 0i64..=2 {
                let date = local_from.date_naive() + Duration::days(add_days);
                if let Some(dt) = tz_name
                    .with_ymd_and_hms(date.year(), date.month(), date.day(), hour, minute, 0)
                    .earliest()
                {
                    let utc = dt.with_timezone(&Utc);
                    if utc > from {
                        return utc;
                    }
                }
            }
        }
    }
    from + Duration::seconds(interval_seconds.clamp(60, 315_360_000))
}

pub(crate) fn parse_hhmm(s: &str) -> Option<(u32, u32)> {
    let (h, m) = s.trim().split_once(':')?;
    let hour: u32 = h.parse().ok()?;
    let minute: u32 = m.trim().parse().ok()?;
    if hour < 24 && minute < 60 {
        Some((hour, minute))
    } else {
        None
    }
}

/// Retry backoff after the Nth consecutive failure: 60s, 120s, 240s... capped at 30m.
pub fn backoff_seconds(attempts: i64) -> i64 {
    let exp = attempts.clamp(1, 10);
    (60 * 2i64.pow(exp as u32 - 1)).min(1800)
}

pub fn spawn_scheduler(engine: OpenBudEngine) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(15));
        loop {
            interval.tick().await;

            // Approval expiry: decisions left pending too long are rejected
            // so waiting runs are never parked forever.
            if let Err(e) = engine.expire_stale_approvals().await {
                warn!("Approval expiry sweep failed: {e}");
            }

            // Runtime supervision every tick (15s): re-probe OpenCode
            // health, respawn the default server if it died, keep the
            // cached status truthful within one tick.
            engine.refresh_runtime_status().await;

            // Fail closed: on DB error, do not fire autonomous work.
            if engine.db.is_kill_switch_paused().unwrap_or(true) {
                continue;
            }

            if let Err(error) = engine.check_followups() {
                warn!("Follow-up scan failed: {error}");
            }
            if let Err(error) = engine.scan_watches().await {
                warn!("Workspace watch failed: {error}");
            }
            match engine.db.due_routines() {
                Ok(routines) => {
                    for routine in routines {
                        if engine
                            .db
                            .has_active_routine_run(&routine.id)
                            .unwrap_or(true)
                        {
                            info!("Skipping routine {} — a run is already active", routine.id);
                            continue;
                        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn utc(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, h, min, 0).unwrap()
    }

    #[test]
    fn tomorrow_dst_gap_skips_to_next_local_day() {
        assert_eq!(
            compute_next_run(
                "daily",
                3600,
                Some("02:30"),
                Some("America/New_York"),
                utc(2026, 3, 7, 20, 0)
            ),
            utc(2026, 3, 9, 6, 30)
        );
    }

    #[test]
    fn interval_next_is_from_plus_interval() {
        let from = utc(2026, 1, 1, 10, 0);
        assert_eq!(
            compute_next_run("interval", 3600, None, None, from),
            from + Duration::seconds(3600)
        );
        // Sub-minute intervals are floored to 60s.
        assert_eq!(
            compute_next_run("interval", 5, None, None, from),
            from + Duration::seconds(60)
        );
    }

    #[test]
    fn daily_next_same_day_or_tomorrow() {
        let morning = utc(2026, 6, 1, 7, 0);
        assert_eq!(
            compute_next_run("daily", 86400, Some("08:30"), Some("UTC"), morning),
            utc(2026, 6, 1, 8, 30)
        );
        let later = utc(2026, 6, 1, 9, 0);
        assert_eq!(
            compute_next_run("daily", 86400, Some("08:30"), Some("UTC"), later),
            utc(2026, 6, 2, 8, 30)
        );
    }

    #[test]
    fn daily_respects_timezone() {
        // Europe/London in June is UTC+1: 08:00 local == 07:00Z.
        let from = utc(2026, 6, 1, 6, 30);
        assert_eq!(
            compute_next_run("daily", 86400, Some("08:00"), Some("Europe/London"), from),
            utc(2026, 6, 1, 7, 0)
        );
    }

    #[test]
    fn daily_invalid_inputs_fall_back_to_interval() {
        let from = utc(2026, 6, 1, 7, 0);
        assert_eq!(
            compute_next_run("daily", 3600, Some("99:99"), Some("Europe/London"), from),
            from + Duration::seconds(3600)
        );
        assert_eq!(
            compute_next_run("daily", 3600, Some("08:00"), Some("Mars/Olympus"), from),
            from + Duration::seconds(3600)
        );
    }

    #[test]
    fn backoff_grows_and_caps() {
        assert_eq!(backoff_seconds(1), 60);
        assert_eq!(backoff_seconds(2), 120);
        assert_eq!(backoff_seconds(3), 240);
        assert_eq!(backoff_seconds(20), 1800);
    }
}
