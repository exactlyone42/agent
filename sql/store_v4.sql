ALTER TABLE tasks ADD COLUMN stop_reason TEXT CHECK (length(stop_reason) > 0);
CREATE INDEX tasks_by_update ON tasks (updated_at, task_id);
CREATE TABLE events_v4 (
    event_id TEXT UNIQUE NOT NULL,
    task_id TEXT NOT NULL REFERENCES tasks(task_id),
    schema_version INTEGER NOT NULL DEFAULT 4 CHECK (schema_version IN (1, 2, 3, 4)),
    generation INTEGER NOT NULL DEFAULT 1 CHECK (generation > 0),
    seq INTEGER NOT NULL CHECK (seq > 0),
    event_type TEXT NOT NULL CHECK (length(event_type) > 0),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    related_id TEXT,
    PRIMARY KEY (task_id, seq)
) STRICT;
INSERT INTO events_v4 SELECT * FROM events;
DROP TABLE events;
ALTER TABLE events_v4 RENAME TO events;
CREATE TABLE tool_intents_v4 (
    intent_id TEXT PRIMARY KEY NOT NULL,
    task_id TEXT NOT NULL REFERENCES tasks(task_id),
    schema_version INTEGER NOT NULL DEFAULT 3 CHECK (schema_version IN (1, 2, 3)),
    generation INTEGER NOT NULL CHECK (generation > 0),
    call_id TEXT NOT NULL,
    tool_name TEXT NOT NULL CHECK (length(tool_name) > 0),
    tool_version INTEGER NOT NULL CHECK (tool_version > 0),
    args_json TEXT NOT NULL,
    args_hash TEXT NOT NULL,
    scope_path TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('prepared', 'denied', 'dispatched', 'succeeded', 'failed', 'cancelled', 'outcome_unknown')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    step_id INTEGER NOT NULL CHECK (step_id >= 0),
    UNIQUE (task_id, generation, step_id, call_id)
) STRICT;
INSERT INTO tool_intents_v4 SELECT * FROM tool_intents;
CREATE TABLE approvals_v4 (
    approval_id TEXT PRIMARY KEY NOT NULL,
    intent_id TEXT UNIQUE NOT NULL REFERENCES tool_intents_v4(intent_id),
    schema_version INTEGER NOT NULL DEFAULT 2 CHECK (schema_version IN (1, 2)),
    spec_revision INTEGER NOT NULL CHECK (spec_revision > 0),
    policy_revision INTEGER NOT NULL CHECK (policy_revision > 0),
    spec_hash TEXT NOT NULL,
    args_hash TEXT NOT NULL,
    tool_version INTEGER NOT NULL CHECK (tool_version > 0),
    status TEXT NOT NULL CHECK (status IN ('pending', 'approved', 'denied', 'revoked', 'expired')),
    decision_source TEXT NOT NULL CHECK (decision_source IN ('task_policy', 'local_cli', 'pending')),
    expires_at INTEGER NOT NULL,
    uses_remaining INTEGER NOT NULL CHECK (uses_remaining IN (0, 1)),
    decided_at TEXT
) STRICT;
INSERT INTO approvals_v4 SELECT * FROM approvals;
DROP TABLE approvals;
DROP TABLE tool_intents;
ALTER TABLE tool_intents_v4 RENAME TO tool_intents;
ALTER TABLE approvals_v4 RENAME TO approvals;
CREATE TABLE task_messages (
    task_id TEXT NOT NULL REFERENCES tasks(task_id),
    position INTEGER NOT NULL CHECK (position > 0),
    generation INTEGER NOT NULL CHECK (generation > 0),
    message_json TEXT NOT NULL CHECK (json_valid(message_json)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (task_id, position)
) STRICT;
CREATE TABLE model_calls (
    call_id TEXT PRIMARY KEY NOT NULL,
    task_id TEXT NOT NULL REFERENCES tasks(task_id),
    generation INTEGER NOT NULL CHECK (generation > 0),
    step_id INTEGER NOT NULL CHECK (step_id >= 0),
    attempt INTEGER NOT NULL CHECK (attempt > 0),
    outcome TEXT NOT NULL CHECK (length(outcome) > 0),
    duration_ms INTEGER NOT NULL CHECK (duration_ms >= 0),
    input_tokens INTEGER CHECK (input_tokens >= 0),
    output_tokens INTEGER CHECK (output_tokens >= 0),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (task_id, generation, step_id, attempt)
) STRICT;
CREATE TABLE task_requests (
    request_id INTEGER PRIMARY KEY,
    task_id TEXT NOT NULL REFERENCES tasks(task_id),
    kind TEXT NOT NULL CHECK (length(kind) > 0),
    body TEXT CHECK (length(body) > 0),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    handled_at TEXT
) STRICT;
CREATE INDEX task_requests_waiting ON task_requests (task_id, request_id) WHERE handled_at IS NULL;
CREATE TABLE file_changes (
    change_id INTEGER PRIMARY KEY,
    task_id TEXT NOT NULL REFERENCES tasks(task_id),
    intent_id TEXT NOT NULL REFERENCES tool_intents(intent_id),
    generation INTEGER NOT NULL CHECK (generation > 0),
    path TEXT NOT NULL CHECK (length(path) > 0),
    change TEXT NOT NULL CHECK (length(change) > 0),
    before_hash TEXT,
    after_hash TEXT,
    original_path TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX file_changes_by_task ON file_changes (task_id, change_id);
CREATE TABLE file_reads (
    task_id TEXT NOT NULL REFERENCES tasks(task_id),
    path TEXT NOT NULL CHECK (length(path) > 0),
    generation INTEGER NOT NULL CHECK (generation > 0),
    content_hash TEXT NOT NULL CHECK (length(content_hash) > 0),
    read_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (task_id, path)
) STRICT;
