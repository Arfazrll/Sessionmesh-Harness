# Provider Adapter SDK Guide

Contributors can add new browser or API AI providers without modifying SessionMesh Core.

## Browser Provider Adapters (`@sessionmesh/provider-adapter-sdk`)

```ts
import { BrowserProviderAdapter, type BrowserAdapterConfig } from "@sessionmesh/provider-adapter-sdk";

export const myProviderConfig: BrowserAdapterConfig = {
  providerId: "perplexity-web",
  displayName: "Perplexity Web",
  hostPatterns: [/^https:\/\/www\.perplexity\.ai\//],
  selectors: {
    conversationContainer: ["main"],
    messageNodes: ["[data-testid='message']"],
    userMessageMatch: ["[data-role='user']"],
    assistantMessageMatch: ["[data-role='assistant']"],
    messageTextContainer: [".prose"],
    streamingIndicator: ["[data-streaming='true']"],
    promptInput: ["textarea"],
  },
  extractConversationId(url) {
    return url.split("/search/")[1] ?? "perplexity-active";
  },
};

export const adapter = new BrowserProviderAdapter(myProviderConfig);
```

### Mandatory Safety Rules for Community Adapters
1. Never read cookies, `localStorage` auth tokens, or hidden provider endpoints.
2. Always exclude `[data-sessionmesh-overlay='true']` from DOM scans.
3. Never auto-click submit buttons during `prepareContextInEditor`.
4. Declare honest `ProviderCapabilities` flags.

## Rust API Provider Adapters (`sessionmesh-adapters`)
Implement `#[async_trait] pub trait ProviderAdapter: Send + Sync` in `crates/adapters` and register it with `ProviderRegistry::register`.
