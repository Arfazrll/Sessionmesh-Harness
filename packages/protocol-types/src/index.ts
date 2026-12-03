export const USP_PROTOCOL_VERSION = "1.0.0" as const;
export const USP_SCHEMA_VERSION = 1 as const;

export type EventType =
  | "session.created"
  | "session.updated"
  | "session.archived"
  | "session.deleted"
  | "session.joined"
  | "session.detached"
  | "message.created"
  | "message.delta"
  | "message.completed"
  | "message.updated"
  | "message.deleted"
  | "message.regenerated"
  | "context.compiled"
  | "context.applied"
  | "artifact.created"
  | "artifact.updated"
  | "memory.created"
  | "memory.updated"
  | "branch.created"
  | "branch.merged"
  | "checkpoint.created"
  | "provider.connected"
  | "provider.disconnected"
  | "sync.started"
  | "sync.completed"
  | "sync.failed"
  | "sync.conflict"
  | "sync.acknowledged";

export type MessageRole =
  | "user"
  | "assistant"
  | "system_instruction"
  | "tool_call"
  | "tool_result";

export type ContentBlock =
  | { type: "text"; text: string }
  | { type: "markdown"; markdown: string }
  | { type: "code"; language?: string | null; code: string }
  | { type: "structured_data"; mime_type: string; data: unknown }
  | { type: "tool_call"; call_id: string; name: string; arguments: unknown }
  | { type: "tool_result"; call_id: string; name?: string | null; output: unknown; is_error: boolean }
  | { type: "file_ref"; filename: string; mime_type: string; artifact_id?: string | null; size_bytes?: number | null }
  | { type: "image_ref"; alt?: string | null; mime_type: string; artifact_id?: string | null; url?: string | null }
  | { type: "audio_ref"; mime_type: string; artifact_id?: string | null; duration_ms?: number | null }
  | { type: "artifact_ref"; artifact_id: string; filename: string; content_hash: string };

export interface EventEnvelope {
  protocol_version: string;
  event_id: string;
  session_id: string;
  branch_id: string;
  origin_id: string;
  provider_id: string;
  native_conversation_id?: string | null;
  native_message_id?: string | null;
  event_type: EventType;
  logical_clock: number;
  sequence: number;
  parent_event_ids: string[];
  correlation_id?: string | null;
  idempotency_key: string;
  timestamp: string;
  payload: Record<string, unknown>;
  content_hash: string;
  schema_version: number;
}

export interface SessionPrivacySettings {
  sync_paused: boolean;
  allow_memory_sharing: boolean;
  allow_artifact_transfer: boolean;
  allowed_providers: string[];
}

export interface Session {
  session_id: string;
  title: string;
  description: string;
  active_branch_id: string;
  status: "active" | "archived" | "deleted";
  shared_instructions: string;
  tags: string[];
  metadata: Record<string, unknown>;
  privacy: SessionPrivacySettings;
  version: number;
  logical_clock: number;
  created_at: string;
  updated_at: string;
}

export interface SessionBranch {
  branch_id: string;
  session_id: string;
  name: string;
  parent_branch_id?: string | null;
  fork_message_id?: string | null;
  head_message_id?: string | null;
  status: string;
  created_at: string;
  updated_at: string;
}

export interface Message {
  message_id: string;
  session_id: string;
  branch_id: string;
  parent_message_id?: string | null;
  role: MessageRole;
  provider_id: string;
  model_id?: string | null;
  origin_id: string;
  native_conversation_id?: string | null;
  native_message_id?: string | null;
  blocks: ContentBlock[];
  plain_text: string;
  content_hash: string;
  logical_clock: number;
  sequence: number;
  excluded_from_sync: boolean;
  deleted: boolean;
  version: number;
  actual_input_tokens?: number | null;
  actual_output_tokens?: number | null;
  metadata: Record<string, unknown>;
  created_at: string;
  updated_at: string;
}

export interface ProviderCapabilities {
  transcript_capture: boolean;
  user_message_capture: boolean;
  assistant_message_capture: boolean;
  streaming_capture: boolean;
  native_conversation_identification: boolean;
  native_message_identification: boolean;
  context_preparation: boolean;
  context_submission: boolean;
  conversation_history_retrieval: boolean;
  attachment_access: boolean;
  artifact_transfer: boolean;
  native_history_import: boolean;
  native_history_mutation: boolean;
  official_api_support: boolean;
  offline_support: boolean;
}

export interface ProviderDescriptor {
  provider_id: string;
  display_name: string;
  kind: "browser" | "official_api" | "local_api" | "fixture";
  enabled: boolean;
  configured: boolean;
  base_url?: string | null;
  default_model?: string | null;
  models: string[];
  capabilities: ProviderCapabilities;
  notes: string;
}

export type ContextPolicy =
  | "full"
  | "incremental"
  | "recent_messages"
  | "selective"
  | "relevant"
  | "summarized"
  | "custom";

export interface CompiledMessage {
  message_id: string;
  role: MessageRole;
  provider_id: string;
  model_id?: string | null;
  content: string;
  estimated_tokens: number;
  timestamp: string;
}

export interface CompiledContext {
  snapshot_id: string;
  session_id: string;
  branch_id: string;
  target_provider: string;
  policy: ContextPolicy;
  revision_hash: string;
  shared_instructions: string;
  memory_snippets: string[];
  artifact_references: string[];
  included_messages: CompiledMessage[];
  excluded_message_ids: string[];
  exclusion_reasons: Record<string, string>;
  summary_text?: string | null;
  estimated_tokens: number;
  actual_tokens?: number | null;
  token_budget: number;
  truncated: boolean;
  formatted_prompt: string;
  provider_payload: Record<string, unknown>;
  created_at: string;
}

export interface MemoryEntry {
  memory_id: string;
  session_id?: string | null;
  project_key?: string | null;
  scope: "session" | "project" | "user" | "working";
  category: "preference" | "requirement" | "decision" | "constraint" | "specification" | "fact";
  title: string;
  content: string;
  source: string;
  privacy_level: "shared" | "local_only" | "restricted";
  enabled: boolean;
  version: number;
  expires_at?: string | null;
  created_at: string;
  updated_at: string;
}

export interface ArtifactRecord {
  artifact_id: string;
  filename: string;
  mime_type: string;
  content_hash: string;
  size_bytes: number;
  compressed: boolean;
  source_provider: string;
  version: number;
  access_policy: Record<string, unknown>;
  created_at: string;
}

export interface CheckpointRecord {
  checkpoint_id: string;
  session_id: string;
  branch_id: string;
  label: string;
  description: string;
  event_seq_pk: number;
  logical_clock: number;
  head_message_id?: string | null;
  snapshot: Record<string, unknown>;
  created_at: string;
}

export function validateEventEnvelope(env: EventEnvelope): string[] {
  const errors: string[] = [];
  if (!env.protocol_version?.startsWith("1.")) {
    errors.push("protocol_version must start with 1.");
  }
  if (!env.event_id) errors.push("event_id required");
  if (!env.session_id) errors.push("session_id required");
  if (!env.branch_id) errors.push("branch_id required");
  if (!env.origin_id) errors.push("origin_id required");
  if (!env.provider_id) errors.push("provider_id required");
  if (!env.idempotency_key) errors.push("idempotency_key required");
  if (!env.payload || typeof env.payload !== "object") errors.push("payload object required");
  return errors;
}
