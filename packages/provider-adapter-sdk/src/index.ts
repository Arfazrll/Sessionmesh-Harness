import type {
  ContentBlock,
  EventEnvelope,
  MessageRole,
  ProviderCapabilities,
} from "@sessionmesh/protocol-types";
import { USP_PROTOCOL_VERSION, USP_SCHEMA_VERSION } from "@sessionmesh/protocol-types";

export interface SelectorChain {
  conversationContainer: string[];
  messageNodes: string[];
  userMessageMatch: string[];
  assistantMessageMatch: string[];
  messageTextContainer: string[];
  streamingIndicator: string[];
  promptInput: string[];
}

export interface CapturedMessage {
  nativeMessageId: string;
  role: MessageRole;
  blocks: ContentBlock[];
  plainText: string;
  streaming: boolean;
}

export interface AdapterHealth {
  providerId: string;
  matchedContainerSelector: string | null;
  matchedPromptSelector: string | null;
  capturedCount: number;
  lastError: string | null;
  healthy: boolean;
}

export interface BrowserAdapterConfig {
  providerId: string;
  displayName: string;
  hostPatterns: RegExp[];
  selectors: SelectorChain;
  extractConversationId: (url: string, doc: Document) => string | null;
}

export const DEFAULT_BROWSER_CAPABILITIES: ProviderCapabilities = {
  transcript_capture: true,
  user_message_capture: true,
  assistant_message_capture: true,
  streaming_capture: true,
  native_conversation_identification: true,
  native_message_identification: true,
  context_preparation: true,
  context_submission: false, // Never auto-submit prompts by default
  conversation_history_retrieval: false,
  attachment_access: true,
  artifact_transfer: false,
  native_history_import: false,
  native_history_mutation: false,
  official_api_support: false,
  offline_support: true,
};

/**
 * Computes a deterministic lightweight fingerprint for loop suppression and deduplication
 * without requiring WebCrypto async calls on every DOM mutation tick.
 */
export function stableTextFingerprint(input: string): string {
  let h1 = 0xdeadbeef;
  let h2 = 0x41c6ce57;
  for (let i = 0; i < input.length; i++) {
    const ch = input.charCodeAt(i);
    h1 = Math.imul(h1 ^ ch, 2654435761);
    h2 = Math.imul(h2 ^ ch, 1597334677);
  }
  h1 = Math.imul(h1 ^ (h1 >>> 16), 2246822507) ^ Math.imul(h2 ^ (h2 >>> 13), 3266489909);
  h2 = Math.imul(h2 ^ (h2 >>> 16), 2246822507) ^ Math.imul(h1 ^ (h1 >>> 13), 3266489909);
  return (4294967296 * (2097151 & h2) + (h1 >>> 0)).toString(16).padStart(16, "0");
}

export function queryFirst(root: ParentNode, selectors: string[]): { el: Element | null; selector: string | null } {
  for (const selector of selectors) {
    try {
      const el = root.querySelector(selector);
      if (el) return { el, selector };
    } catch {
      // Ignore malformed selector fallbacks
    }
  }
  return { el: null, selector: null };
}

export function queryAllFallback(root: ParentNode, selectors: string[]): Element[] {
  for (const selector of selectors) {
    try {
      const list = Array.from(root.querySelectorAll(selector));
      if (list.length > 0) return list;
    } catch {
      // Ignore selector error
    }
  }
  return [];
}

export function extractBlocksFromElement(el: Element): { blocks: ContentBlock[]; plainText: string } {
  const blocks: ContentBlock[] = [];
  const codeNodes = Array.from(el.querySelectorAll("pre code, pre"));
  const textParts: string[] = [];

  if (codeNodes.length === 0) {
    const text = (el.textContent ?? "").trim();
    if (text) {
      blocks.push({ type: "markdown", markdown: text });
      textParts.push(text);
    }
  } else {
    const rawText = (el.textContent ?? "").trim();
    if (rawText) {
      blocks.push({ type: "markdown", markdown: rawText });
      textParts.push(rawText);
    }
    for (const codeEl of codeNodes) {
      const code = (codeEl.textContent ?? "").trim();
      if (!code) continue;
      const langClass = Array.from(codeEl.classList).find((c) => c.startsWith("language-"));
      const language = langClass ? langClass.replace("language-", "") : null;
      blocks.push({ type: "code", language, code });
    }
  }

  return {
    blocks: blocks.length > 0 ? blocks : [{ type: "text", text: "" }],
    plainText: textParts.join("\n\n").trim(),
  };
}

/**
 * Reusable base browser provider adapter with fallback selector resolution,
 * loop suppression, streaming stability detection, and non-submitting context preparation.
 */
export class BrowserProviderAdapter {
  readonly config: BrowserAdapterConfig;
  readonly capabilities: ProviderCapabilities = { ...DEFAULT_BROWSER_CAPABILITIES };
  private seenFingerprints = new Map<string, string>();
  private suppressedPreparedHashes = new Set<string>();
  private sequence = 0;

  constructor(config: BrowserAdapterConfig) {
    this.config = config;
  }

  matchesUrl(url: string): boolean {
    return this.config.hostPatterns.some((re) => re.test(url));
  }

  getConversationId(url: string, doc: Document): string | null {
    return this.config.extractConversationId(url, doc);
  }

  diagnose(doc: Document): AdapterHealth {
    const container = queryFirst(doc, this.config.selectors.conversationContainer);
    const prompt = queryFirst(doc, this.config.selectors.promptInput);
    return {
      providerId: this.config.providerId,
      matchedContainerSelector: container.selector,
      matchedPromptSelector: prompt.selector,
      capturedCount: this.seenFingerprints.size,
      lastError: container.el ? null : "Conversation container selector not matched on current page",
      healthy: Boolean(container.el || prompt.el),
    };
  }

  scanVisibleMessages(doc: Document): CapturedMessage[] {
    const containerRes = queryFirst(doc, this.config.selectors.conversationContainer);
    const root: ParentNode = containerRes.el ?? doc;
    const nodes = queryAllFallback(root, this.config.selectors.messageNodes);
    const results: CapturedMessage[] = [];

    nodes.forEach((node, idx) => {
      // Never capture SessionMesh's own injected overlay
      if (node.closest("[data-sessionmesh-overlay='true']")) return;

      const role = this.detectRole(node);
      if (!role) return;

      const textRoot = queryFirst(node, this.config.selectors.messageTextContainer).el ?? node;
      const { blocks, plainText } = extractBlocksFromElement(textRoot);
      if (!plainText) return;

      const streaming = this.config.selectors.streamingIndicator.some((sel) => {
        try {
          return Boolean(node.querySelector(sel) || node.matches(sel));
        } catch {
          return false;
        }
      });

      const nativeId =
        node.getAttribute("data-message-id") ||
        node.getAttribute("data-testid") ||
        node.id ||
        `dom-${idx}-${stableTextFingerprint(`${role}:${plainText.slice(0, 64)}`)}`;

      results.push({
        nativeMessageId: nativeId,
        role,
        blocks,
        plainText,
        streaming,
      });
    });

    return results;
  }

  /**
   * Collects only new or finalized messages and emits USP v1.0.0 EventEnvelopes,
   * automatically suppressing duplicates and prepared-context echo loops.
   */
  collectNewEvents(
    doc: Document,
    url: string,
    sessionId: string,
    branchId: string,
    originId: string,
    logicalClockStart: number,
  ): EventEnvelope[] {
    const convId = this.getConversationId(url, doc) ?? "unknown-conversation";
    const captured = this.scanVisibleMessages(doc);
    const events: EventEnvelope[] = [];
    let clock = logicalClockStart;

    for (const msg of captured) {
      if (msg.streaming) continue; // Wait until streaming settles before emitting completed event
      const fp = stableTextFingerprint(`${msg.role}:${msg.plainText}`);
      if (this.suppressedPreparedHashes.has(fp)) {
        continue; // Loop prevention: skip context we prepared into the prompt box
      }
      const prev = this.seenFingerprints.get(msg.nativeMessageId);
      if (prev === fp) continue;

      const isUpdate = prev !== undefined;
      this.seenFingerprints.set(msg.nativeMessageId, fp);
      this.sequence += 1;
      clock += 1;

      const eventType = isUpdate
        ? "message.updated"
        : msg.role === "assistant"
          ? "message.completed"
          : "message.created";

      events.push({
        protocol_version: USP_PROTOCOL_VERSION,
        event_id: crypto.randomUUID(),
        session_id: sessionId,
        branch_id: branchId,
        origin_id: originId,
        provider_id: this.config.providerId,
        native_conversation_id: convId,
        native_message_id: msg.nativeMessageId,
        event_type: eventType,
        logical_clock: clock,
        sequence: this.sequence,
        parent_event_ids: [],
        correlation_id: null,
        idempotency_key: `${this.config.providerId}:${convId}:${msg.nativeMessageId}:${fp}`,
        timestamp: new Date().toISOString(),
        payload: {
          role: msg.role,
          blocks: msg.blocks,
          text: msg.plainText,
          excluded_from_sync: false,
        },
        content_hash: "", // Computed canonically by local runtime on ingest
        schema_version: USP_SCHEMA_VERSION,
      });
    }
    return events;
  }

  /**
   * Prepares user-authorized compiled context into the destination provider's editor
   * WITHOUT clicking Submit or triggering paid/unintended model calls.
   */
  prepareContextInEditor(doc: Document, formattedPrompt: string): { ok: boolean; reason?: string } {
    const found = queryFirst(doc, this.config.selectors.promptInput);
    if (!found.el) {
      return { ok: false, reason: "Prompt input element not found; copy manually from preview." };
    }

    const fp = stableTextFingerprint(`user:${formattedPrompt.trim()}`);
    this.suppressedPreparedHashes.add(fp);

    const el = found.el as HTMLElement;
    if (el instanceof HTMLTextAreaElement || el instanceof HTMLInputElement) {
      const existing = el.value ? `${el.value}\n\n` : "";
      el.value = `${existing}${formattedPrompt}`;
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
      el.focus();
      return { ok: true };
    }

    if (el.getAttribute("contenteditable") === "true" || el.isContentEditable) {
      const existing = (el.textContent ?? "").trim();
      el.textContent = existing ? `${existing}\n\n${formattedPrompt}` : formattedPrompt;
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.focus();
      return { ok: true };
    }

    return { ok: false, reason: "Matched editor element is not editable." };
  }

  private detectRole(node: Element): MessageRole | null {
    const attrRole =
      node.getAttribute("data-message-author-role") ||
      node.getAttribute("data-role") ||
      node.getAttribute("data-author");
    if (attrRole === "user" || attrRole === "human") return "user";
    if (attrRole === "assistant" || attrRole === "model" || attrRole === "ai") return "assistant";

    for (const sel of this.config.selectors.userMessageMatch) {
      try {
        if (node.matches(sel) || node.querySelector(sel)) return "user";
      } catch {
        // ignore
      }
    }
    for (const sel of this.config.selectors.assistantMessageMatch) {
      try {
        if (node.matches(sel) || node.querySelector(sel)) return "assistant";
      } catch {
        // ignore
      }
    }
    return null;
  }
}
