export type ImplementationStatus =
  | "implemented"
  | "experimental"
  | "in_progress"
  | "planned"
  | "not_supported";

export type ProviderId = "claude" | "gemini" | "chatgpt" | "copilot";

export interface ProviderMeta {
  id: ProviderId;
  name: string;
  surfaceLabel: string;
  adapterId: string;
  roleStyle: string;
}

export interface PreviewMessage {
  id: string;
  sessionId: string;
  branchId: string;
  role: "user" | "assistant";
  providerId: ProviderId;
  content: string;
  excludedFromSync: boolean;
  logicalClock: number;
  timestamp: string;
  simulated: boolean;
}

export interface PreviewEvent {
  eventId: string;
  eventType:
    | "session.created"
    | "message.created"
    | "message.completed"
    | "context.compiled"
    | "context.applied"
    | "branch.created"
    | "sync.paused"
    | "sync.resumed";
  sourceProvider: ProviderId | "sessionmesh";
  destination: string;
  status: "acknowledged" | "queued_offline" | "cancelled";
  sequence: number;
  logicalClock: number;
  durationMs: number;
  timestamp: string;
  summary: string;
}

export interface PreviewContextPackage {
  snapshotId: string;
  sourceProvider: ProviderId | "sessionmesh";
  targetProvider: ProviderId;
  includedCount: number;
  excludedCount: number;
  estimatedTokens: number;
  revisionHash: string;
  formattedPrompt: string;
  createdAt: string;
}

export interface PreviewBranch {
  branchId: string;
  name: string;
  parentBranchId: string | null;
  forkMessageId: string | null;
  createdAt: string;
}

export interface PreviewSession {
  sessionId: string;
  title: string;
  sharedInstructions: string;
  activeBranchId: string;
  createdAt: string;
  branches: PreviewBranch[];
}

export interface CompatibilityRow {
  target: string;
  category: "Browser Adapter" | "Official / Local API" | "CLI & Agent MCP";
  status: ImplementationStatus;
  capture: string;
  contextHandoff: string;
  notes: string;
}

export interface ArchitectureNode {
  id: string;
  index: string;
  label: string;
  layer: "Presentation" | "Adapters" | "Harness Core" | "Persistence";
  crateOrPackage: string;
  summary: string;
  guarantees: string[];
}

export interface CapabilityRow {
  index: string;
  title: string;
  group: string;
  status: ImplementationStatus;
  description: string;
  detail: string;
}

export interface RoadmapItem {
  index: string;
  milestone: string;
  status: "completed" | "experimental" | "in_progress" | "planned";
  summary: string;
  evidence: string;
}
