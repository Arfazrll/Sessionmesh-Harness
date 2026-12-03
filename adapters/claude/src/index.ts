import { BrowserProviderAdapter, type BrowserAdapterConfig } from "@sessionmesh/provider-adapter-sdk";

export const claudeAdapterConfig: BrowserAdapterConfig = {
  providerId: "claude-web",
  displayName: "Claude Web",
  hostPatterns: [
    /^https:\/\/claude\.ai\//,
    /^http:\/\/(127\.0\.0\.1|localhost):\d+\/fixtures\/claude/,
  ],
  selectors: {
    conversationContainer: [
      "[data-testid='conversation-messages']",
      "[data-provider='claude-web'] [data-role='conversation']",
      "main",
    ],
    messageNodes: [
      "[data-testid='user-message'], [data-testid='assistant-message']",
      ".font-user-message, .font-claude-message",
      "[data-sm-message]",
    ],
    userMessageMatch: [
      "[data-testid='user-message']",
      "[data-role='user']",
      ".font-user-message",
    ],
    assistantMessageMatch: [
      "[data-testid='assistant-message']",
      "[data-role='assistant']",
      ".font-claude-message",
    ],
    messageTextContainer: [
      ".standard-markdown",
      ".prose",
      "[data-sm-message-body]",
    ],
    streamingIndicator: [
      "[data-is-streaming='true']",
      "[data-streaming='true']",
    ],
    promptInput: [
      "div.ProseMirror[contenteditable='true']",
      "fieldset [contenteditable='true']",
      "[data-sm-prompt-input]",
      "textarea",
    ],
  },
  extractConversationId(url: string, doc: Document): string | null {
    const match = url.match(/\/chat\/([a-zA-Z0-9_-]+)/);
    if (match) return match[1];
    const attr = doc.body?.getAttribute("data-native-conversation-id");
    return attr || "claude-active";
  },
};

export function createClaudeAdapter(): BrowserProviderAdapter {
  return new BrowserProviderAdapter(claudeAdapterConfig);
}
