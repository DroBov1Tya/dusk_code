-- Keep the actual connection on future calls. A model ID can contain slashes
-- and several providers may serve it, so older calls remain unattributed.
ALTER TABLE model_usage ADD COLUMN provider TEXT;
CREATE INDEX model_usage_date ON model_usage(created_at);
