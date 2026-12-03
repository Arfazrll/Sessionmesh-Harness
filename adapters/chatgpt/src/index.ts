import { BrowserProviderAdapter, type BrowserAdapterConfig } from "@sessionmesh/provider-adapter-sdk";

export const chatgptAdapterConfig: BrowserAdapterConfig = {
  providerId: "chatgpt-web",
  displayName: "ChatGPT Web",
  hostPatterns: [
    /^https:\/\/(chatgpt\.com|chat\.openai\.com)\//,
    /^http:\/\/(127\.0\.0\.1|localhost):\d+\/fixtures\/chatgpt/,
  ],
  selectors: {
    conversationContainer: [
      "main [data-testid='conversation-turn-list']",
      "main .flex.flex-col",
      "[data-provider='chatgpt-web'] [data-role='conversation']",
      "main",
    ],
    messageNodes: [
      "article[data-testid^='conversation-turn']",
      "[data-message-author-role]",
      "[data-sm-message]",
    ],
    userMessageMatch: [
      "[data-message-author-role='user']",
      "[data-role='user']",
      ".user-message",
    ],
    assistantMessageMatch: [
      "[data-message-author-role='assistant']",
      "[data-role='assistant']",
      ".assistant-message",
    ],
    messageTextContainer: [
      ".markdown",
      ".whitespace-pre-wrap",
      "[data-sm-message-body]",
    ],
    streamingIndicator: [
      ".result-streaming",
      "[data-streaming='true']",
    ],
    promptInput: [
      "#prompt-textarea",
      "textarea[data-id='root']",
      "[contenteditable='true'][id='prompt-textarea']",
      "[data-sm-prompt-input]",
    ],
  },
  extractConversationId(url: string, doc: Document): string | null {
    const match = url.match(/\/c\/([a-zA-Z0-9_-]+)/);
    if (match) return match[1];
    const attr = doc.body?.getAttribute("data-native-conversation-id");
    return attr || "chatgpt-active";
  },
};

export function createChatGptAdapter(): BrowserProviderAdapter {
  return new BrowserProviderAdapter(chatgptAdapterConfig);
}
