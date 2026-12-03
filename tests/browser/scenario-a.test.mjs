/**
 * Scenario A — End-to-End Browser-Based Session Synchronization (Deterministic Fixtures)
 *
 * Exercises:
 * 1. Real SessionMesh Rust runtime (`sessionmesh start`) with SQLite WAL persistence
 * 2. Real @sessionmesh/adapter-claude, @sessionmesh/adapter-gemini, @sessionmesh/adapter-chatgpt
 *    running over deterministic HTML fixtures (`tests/fixtures/{claude,gemini,chatgpt}.html`)
 * 3. Live authenticated WebSocket broadcast propagation across connected provider tabs
 * 4. Context Compiler handoff preview + explicit user authorization
 * 5. Non-submitting editor preparation + loop suppression + cross-provider continuation
 */
import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawn } from "node:child_process";
import { parseHTML } from "linkedom";
import { SessionMeshClient } from "../../packages/typescript-sdk/dist/index.js";
import { createClaudeAdapter } from "../../adapters/claude/dist/index.js";
import { createGeminiAdapter } from "../../adapters/gemini/dist/index.js";
import { createChatGptAdapter } from "../../adapters/chatgpt/dist/index.js";
import { createCopilotAdapter } from "../../adapters/copilot/dist/index.js";

const ROOT = process.cwd();
const BIN = path.join(ROOT, "target", "debug", process.platform === "win32" ? "sessionmesh.exe" : "sessionmesh");

async function waitForHealth(baseUrl, timeoutMs = 15000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const r = await fetch(`${baseUrl}/api/v1/health`);
      if (r.ok) return await r.json();
    } catch {
      // retry
    }
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error(`Runtime did not become healthy within ${timeoutMs}ms`);
}

test("Scenario A: Claude -> Gemini -> ChatGPT fixture sync over live Rust runtime & WebSocket", async () => {
  assert.ok(fs.existsSync(BIN), `Expected built binary at ${BIN}`);

  const dataDir = fs.mkdtempSync(path.join(os.tmpdir(), "sessionmesh-scA-"));
  const port = 44180 + Math.floor(Math.random() * 500);
  const token = "sm_admin_scenario_a_deterministic_test_token_001";
  const baseUrl = `http://127.0.0.1:${port}`;

  const proc = spawn(BIN, ["--data-dir", dataDir, "start", "--host", "127.0.0.1", "--port", String(port)], {
    env: { ...process.env, SESSIONMESH_AUTH_TOKEN: token },
    stdio: "pipe",
  });

  try {
    const health = await waitForHealth(baseUrl);
    assert.equal(health.db_integrity_ok, true);

    const client = new SessionMeshClient({ baseUrl, token });
    const { session, branch } = await client.createSession({
      title: "Scenario A Cross-Provider Sync",
      shared_instructions: "Use Rust, SQLite WAL, and strict security boundaries.",
    });

    // Connect all four browser adapters to the same universal session
    for (const [providerId, nativeId] of [
      ["claude-web", "claude-fixture-conv-01"],
      ["gemini-web", "gemini-fixture-conv-01"],
      ["chatgpt-web", "chatgpt-fixture-conv-01"],
      ["copilot-web", "copilot-fixture-conv-01"],
    ]) {
      const r = await fetch(`${baseUrl}/api/v1/sessions/${session.session_id}/connect`, {
        method: "POST",
        headers: { "Content-Type": "application/json", Authorization: `Bearer ${token}` },
        body: JSON.stringify({
          provider_id: providerId,
          origin_id: `ext:${providerId}:tab1`,
          native_conversation_id: nativeId,
        }),
      });
      assert.equal(r.status, 200);
    }

    // Subscribe Gemini and ChatGPT sidebars to live WebSocket events
    const wsReceivedByGemini = [];
    const wsGemini = client.connectWebSocket(session.session_id, 0, (frame) => {
      if (frame.type === "event") wsReceivedByGemini.push(frame);
    });
    await new Promise((resolve) => wsGemini.addEventListener("open", resolve, { once: true }));

    // 1. Capture visible user & assistant messages from Claude fixture
    const claudeHtml = fs.readFileSync(path.join(ROOT, "tests/fixtures/claude.html"), "utf8");
    const claudeDom = parseHTML(claudeHtml);
    const claudeAdapter = createClaudeAdapter();
    assert.equal(claudeAdapter.matchesUrl("https://claude.ai/chat/claude-fixture-conv-01"), true);
    const claudeEvents = claudeAdapter.collectNewEvents(
      claudeDom.document,
      "https://claude.ai/chat/claude-fixture-conv-01",
      session.session_id,
      branch.branch_id,
      "ext:claude-web:tab1",
      1,
    );
    assert.equal(claudeEvents.length, 2, "Should capture 1 user + 1 assistant message from Claude fixture");

    for (const ev of claudeEvents) {
      const ack = await client.ingestEvent(ev);
      assert.equal(ack.duplicate, false);
    }

    // Re-collecting unchanged DOM emits 0 duplicate events
    const duplicateCheck = claudeAdapter.collectNewEvents(
      claudeDom.document,
      "https://claude.ai/chat/claude-fixture-conv-01",
      session.session_id,
      branch.branch_id,
      "ext:claude-web:tab1",
      10,
    );
    assert.equal(duplicateCheck.length, 0, "Adapter must suppress duplicate unchanged messages");

    // Verify real-time WebSocket delivery to Gemini sidebar
    await new Promise((r) => setTimeout(r, 200));
    assert.ok(
      wsReceivedByGemini.some((f) => f.event?.provider_id === "claude-web"),
      "Gemini sidebar WebSocket must receive Claude's normalized USP events",
    );

    // 2. Compile context for Gemini, obtain user authorization, prepare editor (NO auto-submit)
    const compiledForGemini = await client.compileContext(session.session_id, {
      target_provider: "gemini-web",
      policy: "full",
      token_budget: 8192,
    });
    assert.equal(compiledForGemini.included_messages.length, 2);
    assert.ok(compiledForGemini.formatted_prompt.includes("SQLite WAL"));

    const handoffResp = await fetch(`${baseUrl}/api/v1/sessions/${session.session_id}/context/handoff`, {
      method: "POST",
      headers: { "Content-Type": "application/json", Authorization: `Bearer ${token}` },
      body: JSON.stringify({
        snapshot_id: compiledForGemini.snapshot_id,
        source_provider: "claude-web",
        destination_provider: "gemini-web",
        mode: "assisted",
        authorized_by_user: true,
      }),
    });
    assert.equal(handoffResp.status, 200);

    const geminiHtml = fs.readFileSync(path.join(ROOT, "tests/fixtures/gemini.html"), "utf8");
    const geminiDom = parseHTML(geminiHtml);
    globalThis.HTMLTextAreaElement = geminiDom.window.HTMLTextAreaElement;
    globalThis.HTMLInputElement = geminiDom.window.HTMLInputElement;
    globalThis.Event = geminiDom.window.Event;
    const geminiAdapter = createGeminiAdapter();
    const prep = geminiAdapter.prepareContextInEditor(geminiDom.document, compiledForGemini.formatted_prompt);
    assert.equal(prep.ok, true, "Context prepared into Gemini editor");
    assert.ok(
      geminiDom.document.querySelector(".ql-editor").textContent.includes("SessionMesh Context Handoff"),
      "Gemini editor contains prepared context without auto-submitting",
    );

    // 3. Capture Gemini's continuation messages
    const geminiEvents = geminiAdapter.collectNewEvents(
      geminiDom.document,
      "https://gemini.google.com/app/gemini-fixture-conv-01",
      session.session_id,
      branch.branch_id,
      "ext:gemini-web:tab1",
      5,
    );
    assert.equal(geminiEvents.length, 2);
    for (const ev of geminiEvents) {
      await client.ingestEvent(ev);
    }

    // 4. Switch to ChatGPT, compile combined Claude+Gemini context, capture ChatGPT continuation
    const compiledForChatGpt = await client.compileContext(session.session_id, {
      target_provider: "chatgpt-web",
      policy: "full",
      token_budget: 8192,
    });
    assert.equal(compiledForChatGpt.included_messages.length, 4);

    const cgptHtml = fs.readFileSync(path.join(ROOT, "tests/fixtures/chatgpt.html"), "utf8");
    const cgptDom = parseHTML(cgptHtml);
    globalThis.HTMLTextAreaElement = cgptDom.window.HTMLTextAreaElement;
    globalThis.HTMLInputElement = cgptDom.window.HTMLInputElement;
    globalThis.Event = cgptDom.window.Event;
    const cgptAdapter = createChatGptAdapter();
    const cgptPrep = cgptAdapter.prepareContextInEditor(cgptDom.document, compiledForChatGpt.formatted_prompt);
    assert.equal(cgptPrep.ok, true);
    assert.ok(cgptDom.document.querySelector("#prompt-textarea").value.includes("gemini-web"));

    const cgptEvents = cgptAdapter.collectNewEvents(
      cgptDom.document,
      "https://chatgpt.com/c/chatgpt-fixture-conv-01",
      session.session_id,
      branch.branch_id,
      "ext:chatgpt-web:tab1",
      10,
    );
    assert.equal(cgptEvents.length, 2);
    for (const ev of cgptEvents) {
      await client.ingestEvent(ev);
    }

    // 5. Switch to Microsoft / GitHub Copilot Web, prepare combined context without auto-submitting, capture response
    const compiledForCopilot = await client.compileContext(session.session_id, {
      target_provider: "copilot-web",
      policy: "full",
      token_budget: 8192,
    });
    assert.equal(compiledForCopilot.included_messages.length, 6);

    const copilotHtml = fs.readFileSync(path.join(ROOT, "tests/fixtures/copilot.html"), "utf8");
    const copilotDom = parseHTML(copilotHtml);
    globalThis.HTMLTextAreaElement = copilotDom.window.HTMLTextAreaElement;
    globalThis.HTMLInputElement = copilotDom.window.HTMLInputElement;
    globalThis.Event = copilotDom.window.Event;
    const copilotAdapter = createCopilotAdapter();
    assert.equal(copilotAdapter.matchesUrl("https://copilot.microsoft.com/chats/copilot-fixture-conv-01"), true);
    assert.equal(copilotAdapter.matchesUrl("https://github.com/copilot/c/copilot-fixture-conv-01"), true);
    const copilotPrep = copilotAdapter.prepareContextInEditor(copilotDom.document, compiledForCopilot.formatted_prompt);
    assert.equal(copilotPrep.ok, true);
    assert.ok(copilotDom.document.querySelector("#userInput").value.includes("chatgpt-web"));

    const copilotEvents = copilotAdapter.collectNewEvents(
      copilotDom.document,
      "https://copilot.microsoft.com/chats/copilot-fixture-conv-01",
      session.session_id,
      branch.branch_id,
      "ext:copilot-web:tab1",
      15,
    );
    assert.equal(copilotEvents.length, 2);
    for (const ev of copilotEvents) {
      await client.ingestEvent(ev);
    }

    // Verify all 8 messages across Claude, Gemini, ChatGPT, and Copilot exist in one universal session
    const allMsgs = await client.listMessages(session.session_id);
    assert.equal(allMsgs.length, 8);
    const providersSeen = new Set(allMsgs.map((m) => m.provider_id));
    assert.deepEqual(providersSeen, new Set(["claude-web", "gemini-web", "chatgpt-web", "copilot-web"]));

    wsGemini.close();
  } finally {
    proc.kill();
    fs.rmSync(dataDir, { recursive: true, force: true });
  }
});
