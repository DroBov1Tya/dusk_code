-- 0058 took every source named plan.md for a plan, a file the user attached under that
-- name too, which "Delete old plans" could then delete. A plan is only what plan_edit or
-- the plan editor wrote. Of the sources 0058 marked and nothing wrote since, one stays a
-- plan only when its chat called plan_edit and no message of the user attached it; a
-- source the editor alone wrote cannot be told from an attached one, so it goes back to
-- being a source.
UPDATE sources SET plan_written_at = NULL
WHERE name = 'plan.md'
  AND plan_written_at = created_at
  AND (
    NOT EXISTS (
      SELECT 1 FROM messages, json_each(messages.tool_calls_json) AS call
      WHERE messages.thread_id = sources.thread_id
        AND messages.role = 'assistant'
        AND json_extract(call.value, '$.name') = 'plan_edit'
    )
    OR EXISTS (
      SELECT 1 FROM messages
      WHERE messages.thread_id = sources.thread_id
        AND messages.role = 'user'
        AND instr(messages.content, '<source>plan.md</source>') > 0
    )
  );
