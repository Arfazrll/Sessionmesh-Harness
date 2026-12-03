import { BrowserProviderAdapter, type BrowserAdapterConfig } from "@sessionmesh/provider-adapter-sdk";

export const copilotAdapterConfig: BrowserAdapterConfig = {
  providerId: "copilot-web",
  displayName: "Microsoft Copilot Web",
  hostPatterns: [
    /^https:\/\/copilot\.microsoft\.com\//,
    /^https:\/\/github\.com\/copilot(\/|$)/,
    /^http:\/\/(127\.0\.0\.1|localhost):\d+\/fixtures\/copilot/,
  ],
  selectors: {
    conversationContainer: [
      "[data-content='conversation']",
      "[data-testid='copilot-chat-messages']",
      "[data-provider='copilot-web'] [data-role='conversation']",
      "main",
    ],
    messageNodes: [
      "[data-content='user-message'], [data-content='ai-message']",
      "[data-testid='user-message'], [data-testid='assistant-message']",
      "[data-sm-message]",
    ],
    userMessageMatch: [
      "[data-content='user-message']",
      "[data-testid='user-message']",
      "[data-role='user']",
    ],
    assistantMessageMatch: [
      "[data-content='ai-message']",
      "[data-testid='assistant-message']",
      "[data-role='assistant']",
    ],
    messageTextContainer: [
      ".markdown-body",
      ".prose",
      "[data-sm-message-body]",
    ],
    streamingIndicator: [
      "[data-testid='stop-generating-button']",
      "[data-streaming='true']",
    ],
    promptInput: [
      "#userInput",
      "textarea[name='searchbox']",
      "textarea[aria-label*='Copilot' i]",
      "[contenteditable='true'][role='textbox']",
      "[data-sm-prompt-input]",
      "textarea",
    ],
  },
  extractConversationId(url: string, doc: Document): string | null {
    const msMatch = url.match(/\/chats\/([a-zA-Z0-9_-]+)/);
    if (msMatch) return msMatch[1];
    const ghMatch = url.match(/\/copilot\/c\/([a-zA-Z0-9_-]+)/);
    if (ghMatch) return ghMatch[1];
    const attr = doc.body?.getAttribute("data-native-conversation-id");
    return attr || "copilot-active";
  },
};

export function createCopilotAdapter(): BrowserProviderAdapter {
  return new BrowserProviderAdapter(copilotAdapterConfig);
}
