use crate::{db::Database, models::ServerEvent, OpenBudEngine, RunJob};
use anyhow::{ensure, Result};
use rusqlite::params;

impl Database {
    // Commit this boundary before sending any potentially side-effecting request.
    pub(crate) fn mark_dispatch(&self, id: &str, session: &str) -> Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        ensure!(
            tx.execute(
                "UPDATE checkpoints SET phase='sent' WHERE run_id=?1 AND phase IN ('ready','sent')",
                [id]
            )? == 1,
            "Checkpoint missing or cancelled"
        );
        ensure!(
            tx.execute(
                "UPDATE runs SET opencode_session_id=?2 WHERE id=?1 AND status='running'",
                params![id, session]
            )? == 1,
            "Run no longer active"
        );
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn cancel_checkpoint(&self, id: &str) -> Result<()> {
        self.conn.lock().unwrap().execute(
            "UPDATE checkpoints SET phase='cancelled' WHERE run_id=?1",
            [id],
        )?;
        Ok(())
    }
    pub fn interrupted_request(&self, id: &str) -> Result<String> {
        Ok(self.conn.lock().unwrap().query_row("SELECT request FROM checkpoints JOIN runs ON runs.id=run_id WHERE run_id=?1 AND status='interrupted'",[id],|r|r.get(0))?)
    }
}

impl OpenBudEngine {
    pub(crate) async fn restore_queue(&self) -> Result<()> {
        let rows = {
            let conn = self.db.conn.lock().unwrap();
            let mut stmt=conn.prepare("SELECT run_id,request,workspace FROM checkpoints JOIN runs ON runs.id=run_id WHERE phase='ready' AND status='queued' ORDER BY runs.rowid")?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        for (id, request, path) in rows {
            let Some(run) = self.db.get_run(&id)? else {
                continue;
            };
            let Some(agent) = self.db.get_agent(&run.agent_id)? else {
                continue;
            };
            if path != self.resolve_workspace(&agent).await {
                self.db.update_run_status(
                    &id,
                    "interrupted",
                    None,
                    Some("Workspace changed. Review before continuing."),
                    None,
                )?;
                if let Some(rid) = run.routine_id {
                    self.db.toggle_routine(&rid, false)?;
                }
                continue;
            }
            let (job, block) = match run.routine_id.clone() {
                Some(routine_id) => (
                    RunJob::Routine {
                        routine_id,
                        trigger: run.kind == "trigger",
                    },
                    format!("[Scheduled Routine: {}]\n{}", run.title, request),
                ),
                None => (RunJob::Chat, format!("[User Message]\n{request}")),
            };
            let prompt = self.compose_prompt(&agent, &request, &block);
            self.record_run_event(
                &id,
                "status",
                serde_json::json!({"phase":"recovered before dispatch"}),
            );
            let _ = self.events.send(ServerEvent::RunUpdated(run));
            self.spawn_run(id, prompt, job).await;
        }
        Ok(())
    }
}

#[test]
fn boot_only_retries_unsent_work() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("db");
    let db = Database::open(&path).unwrap();
    db.install_test_agents();
    let enqueue = || {
        let r = db
            .enqueue(
                "chief-of-staff",
                "chat",
                "test",
                None,
                "short",
                Some(("full original", ".")),
            )
            .unwrap();
        db.update_run_status(&r.id, "running", None, None, None)
            .unwrap();
        r.id
    };
    let ready = enqueue();
    let sent = enqueue();
    db.mark_dispatch(&sent, "session").unwrap();
    let cancelled = enqueue();
    db.cancel_checkpoint(&cancelled).unwrap();
    drop(db);
    let db = Database::open(&path).unwrap();
    let stale = db.interrupt_stale_runs().unwrap();
    assert_eq!(stale.len(), 1);
    assert_eq!(stale[0].id, sent);
    assert_eq!(db.interrupted_request(&sent).unwrap(), "full original");
    assert_eq!(db.get_run(&ready).unwrap().unwrap().status, "queued");
    assert_eq!(db.get_run(&cancelled).unwrap().unwrap().status, "cancelled");
    assert!(db.interrupted_request(&ready).is_err());
}
