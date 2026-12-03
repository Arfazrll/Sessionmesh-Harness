import test from "node:test";
import assert from "node:assert/strict";
import { SessionMeshClient } from "./index.js";

test("SessionMeshClient constructs normalized baseUrl", () => {
  const c = new SessionMeshClient({ baseUrl: "http://127.0.0.1:4180/", token: "t" });
  assert.equal(c.baseUrl, "http://127.0.0.1:4180");
});
