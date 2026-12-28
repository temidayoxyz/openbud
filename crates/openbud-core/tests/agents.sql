-- Test-only companion IDs for reproducible engine scenarios.
INSERT INTO agents (id,name,role,avatar_emoji,avatar_color,system_prompt,workspace_path,status,last_active_at,created_at)
SELECT id,id,'test','T','#000000','Test assistant','.','idle',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP
FROM (SELECT 'chief-of-staff' AS id UNION ALL SELECT 'code-watcher' UNION ALL SELECT 'inbox-triage' UNION ALL SELECT 'research-muse');
