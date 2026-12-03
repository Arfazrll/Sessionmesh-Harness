import { writable } from "svelte/store";
import type {
  ArtifactRecord,
  CheckpointRecord,
  CompiledContext,
  MemoryEntry,
  Message,
  ProviderDescriptor,
  Session,
  SessionBranch,
} from "@sessionmesh/protocol-types";

export type NavPage =
  | "overview"
  | "workspace"
  | "sessions"
  | "timeline"
  | "providers"
  | "context"
  | "memory"
  | "artifacts"
  | "branches"
  | "sync"
  | "devtools"
  | "security"
  | "settings"
  | "onboarding"
  | "docs";

export interface RuntimeHealth {
  status: string;
  version: string;
  protocol_version: string;
  data_dir: string;
  db_integrity_ok: boolean;
  active_sessions: number;
  total_events: number;
  total_messages: number;
  total_artifacts: number;
  artifact_store_bytes: number;
  dead_letter_count: number;
  sync_globally_paused: boolean;
}

export interface SyncEventRow {
  seq_pk: number;
  delivery_status: string;
  latency_ms: number | null;
  event: {
    event_id: string;
    session_id: string;
    event_type: string;
    provider_id: string;
    origin_id: string;
    logical_clock: number;
    timestamp: string;
    payload: Record<string, unknown>;
  };
}

export interface AuditLogRow {
  audit_id: string;
  actor: string;
  action: string;
  resource_type: string;
  resource_id: string | null;
  outcome: string;
  details: Record<string, unknown>;
  created_at: string;
}

export interface ContextTransferRow {
  transfer_id: string;
  snapshot_id: string;
  session_id: string;
  source_provider: string;
  destination_provider: string;
  mode: string;
  status: string;
  authorized_by_user: boolean;
  created_at: string;
}

export interface DashboardState {
  runtimeUrl: string;
  authToken: string;
  darkMode: boolean;
  activePage: NavPage;
  connected: boolean;
  wsLive: boolean;
  error: string | null;
  health: RuntimeHealth | null;
  sessions: Session[];
  activeSessionId: string | null;
  branches: SessionBranch[];
  activeBranchId: string | null;
  messages: Message[];
  providers: ProviderDescriptor[];
  memory: MemoryEntry[];
  artifacts: ArtifactRecord[];
  artifactDiskBytes: number;
  checkpoints: CheckpointRecord[];
  recentEvents: SyncEventRow[];
  syncStatus: Record<string, unknown> | null;
  transfers: ContextTransferRow[];
  auditLogs: AuditLogRow[];
  compiledContext: CompiledContext | null;
  settings: Record<string, unknown>;
  streamingText: string;
}

const savedUrl =
  typeof localStorage !== "undefined"
    ? localStorage.getItem("sm_runtime_url") || "http://127.0.0.1:4180"
    : "http://127.0.0.1:4180";
const savedTok =
  typeof localStorage !== "undefined" ? localStorage.getItem("sm_auth_token") || "" : "";

export const store = writable<DashboardState>({
  runtimeUrl: savedUrl,
  authToken: savedTok,
  darkMode: true,
  activePage: "overview",
  connected: false,
  wsLive: false,
  error: null,
  health: null,
  sessions: [],
  activeSessionId: null,
  branches: [],
  activeBranchId: null,
  messages: [],
  providers: [],
  memory: [],
  artifacts: [],
  artifactDiskBytes: 0,
  checkpoints: [],
  recentEvents: [],
  syncStatus: null,
  transfers: [],
  auditLogs: [],
  compiledContext: null,
  settings: {},
  streamingText: "",
});

export async function apiFetch<T>(
  runtimeUrl: string,
  authToken: string,
  path: string,
  init: RequestInit = {},
): Promise<T> {
  const headers = new Headers(init.headers);
  if (init.body && !headers.has("Content-Type")) {
    headers.set("Content-Type", "application/json");
  }
  if (authToken) {
    headers.set("Authorization", `Bearer ${authToken}`);
  }
  const resp = await fetch(`${runtimeUrl.replace(/\/$/, "")}/api/v1${path}`, {
    ...init,
    headers,
  });
  if (!resp.ok) {
    const body = await resp.text();
    throw new Error(`${resp.status}: ${body}`);
  }
  if (resp.status === 204) return undefined as T;
  return (await resp.json()) as T;
}
