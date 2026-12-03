import test from "node:test";
import assert from "node:assert/strict";
import { stableTextFingerprint, DEFAULT_BROWSER_CAPABILITIES } from "./index.js";

test("stableTextFingerprint is deterministic and browser defaults disallow auto-submit", () => {
  assert.equal(stableTextFingerprint("hello world"), stableTextFingerprint("hello world"));
  assert.notEqual(stableTextFingerprint("hello"), stableTextFingerprint("world"));
  assert.equal(DEFAULT_BROWSER_CAPABILITIES.context_preparation, true);
  assert.equal(DEFAULT_BROWSER_CAPABILITIES.context_submission, false);
  assert.equal(DEFAULT_BROWSER_CAPABILITIES.native_history_mutation, false);
});
