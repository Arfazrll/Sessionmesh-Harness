import test from "node:test";
import assert from "node:assert/strict";
import { validateEventEnvelope, USP_PROTOCOL_VERSION, type EventEnvelope } from "./index.js";

test("validateEventEnvelope accepts valid USP v1.0.0 envelope and rejects invalid version", () => {
  const valid: EventEnvelope = {
    protocol_version: USP_PROTOCOL_VERSION,
    event_id: "019412a0-0001-7000-8000-000000000001",
    session_id: "019412a0-0000-7000-8000-000000000000",
    branch_id: "019412a0-0000-7000-8000-000000000010",
    origin_id: "ext:test",
    provider_id: "claude-web",
    event_type: "message.created",
    logical_clock: 1,
    sequence: 1,
    parent_event_ids: [],
    idempotency_key: "k1",
    timestamp: new Date().toISOString(),
    payload: { role: "user", text: "hi" },
    content_hash: "",
    schema_version: 1,
  };
  assert.deepEqual(validateEventEnvelope(valid), []);
  assert.ok(validateEventEnvelope({ ...valid, protocol_version: "2.0.0" }).length > 0);
});
