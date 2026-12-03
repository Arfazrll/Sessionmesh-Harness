import { BrowserProviderAdapter, type BrowserAdapterConfig } from "@sessionmesh/provider-adapter-sdk";

export const geminiAdapterConfig: BrowserAdapterConfig = {
  providerId: "gemini-web",
  displayName: "Google Gemini Web",
  hostPatterns: [
    /^https:\/\/gemini\.google\.com\//,
    /^http:\/\/(127\.0\.0\.1|localhost):\d+\/fixtures\/gemini/,
  ],
  selectors: {
    conversationContainer: [
      "infinite-scroller.chat-history",
      "[data-provider='gemini-web'] [data-role='conversation']",
      "main",
    ],
    messageNodes: [
      "user-query, model-response",
      "[data-sm-message]",
    ],
    userMessageMatch: [
      "user-query",
      "[data-role='user']",
    ],
    assistantMessageMatch: [
      "model-response",
      "[data-role='assistant']",
    ],
    messageTextContainer: [
      ".query-text",
      ".model-response-text",
      ".markdown",
      "[data-sm-message-body]",
    ],
    streamingIndicator: [
      ".loading-indicator",
      "[data-streaming='true']",
    ],
    promptInput: [
      ".ql-editor[contenteditable='true']",
      "rich-textarea [contenteditable='true']",
      "[data-sm-prompt-input]",
      "textarea",
    ],
  },
  extractConversationId(url: string, doc: Document): string | null {
    const match = url.match(/\/app\/([a-zA-Z0-9_-]+)/);
    if (match) return match[1];
    const attr = doc.body?.getAttribute("data-native-conversation-id");
    return attr || "gemini-active";
  },
};

export function createGeminiAdapter(): BrowserProviderAdapter {
  return new BrowserProviderAdapter(geminiAdapterConfig);
}
