import type {
  ArtifactRecord,
  CheckpointRecord,
  CompiledContext,
  ContextPolicy,
  EventEnvelope,
  MemoryEntry,
  Message,
  ProviderDescriptor,
  Session,
  SessionBranch,
} from "@sessionmesh/protocol-types";

export interface SessionMeshClientOptions {
  baseUrl?: string;
  token: string;
}

export class SessionMeshClient {
  readonly baseUrl: string;
  private token: string;

  constructor(options: SessionMeshClientOptions) {
    this.baseUrl = (options.baseUrl ?? "http://127.0.0.1:4180").replace(/\/$/, "");
    this.token = options.token;
  }

  setToken(token: string): void {
    this.token = token;
  }

  private async request<T>(path: string, init: RequestInit = {}): Promise<T> {
    const headers = new Headers(init.headers);
    if (!headers.has("Content-Type") && init.body) {
      headers.set("Content-Type", "application/json");
    }
    if (this.token) {
      headers.set("Authorization", `Bearer ${this.token}`);
    }
    const resp = await fetch(`${this.baseUrl}/api/v1${path}`, {
      ...init,
      headers,
    });
    if (!resp.ok) {
      const txt = await resp.text();
      throw new Error(`SessionMesh API ${resp.status}: ${txt}`);
    }
    if (resp.status === 204) return undefined as T;
    return (await resp.json()) as T;
  }

  health(): Promise<Record<string, unknown>> {
    return this.request("/health");
  }

  async listSessions(query?: string): Promise<Session[]> {
    const qs = query ? `?q=${encodeURIComponent(query)}` : "";
    const res = await this.request<{ sessions: Session[] }>(`/sessions${qs}`);
    return res.sessions;
  }

  createSession(input: {
    title: string;
    description?: string;
    shared_instructions?: string;
    tags?: string[];
  }): Promise<{ session: Session; branch: SessionBranch }> {
    return this.request("/sessions", {
      method: "POST",
      body: JSON.stringify(input),
    });
  }

  async listMessages(sessionId: string, branchId?: string): Promise<Message[]> {
    const qs = branchId ? `?branch_id=${encodeURIComponent(branchId)}` : "";
    const res = await this.request<{ messages: Message[] }>(`/sessions/${sessionId}/messages${qs}`);
    return res.messages;
  }

  ingestEvent(event: EventEnvelope): Promise<{ event_id: string; seq_pk: number; duplicate: boolean }> {
    return this.request("/events", {
      method: "POST",
      body: JSON.stringify(event),
    });
  }

  compileContext(
    sessionId: string,
    opts: {
      target_provider: string;
      policy?: ContextPolicy;
      token_budget?: number;
      branch_id?: string;
      relevance_query?: string;
    },
  ): Promise<CompiledContext> {
    return this.request(`/sessions/${sessionId}/context/compile`, {
      method: "POST",
      body: JSON.stringify({
        policy: "full",
        token_budget: 8192,
        ...opts,
      }),
    });
  }

  workspaceSend(
    sessionId: string,
    input: { provider_id: string; model?: string; prompt: string; branch_id?: string },
  ): Promise<{ user_message: Message; assistant_message: Message }> {
    return this.request(`/sessions/${sessionId}/workspace/send`, {
      method: "POST",
      body: JSON.stringify(input),
    });
  }

  async listProviders(): Promise<ProviderDescriptor[]> {
    const res = await this.request<{ providers: ProviderDescriptor[] }>("/providers");
    return res.providers;
  }

  async listMemory(sessionId?: string): Promise<MemoryEntry[]> {
    const qs = sessionId ? `?session_id=${encodeURIComponent(sessionId)}` : "";
    const res = await this.request<{ memory: MemoryEntry[] }>(`/memory${qs}`);
    return res.memory;
  }

  async listArtifacts(sessionId?: string): Promise<ArtifactRecord[]> {
    const qs = sessionId ? `?session_id=${encodeURIComponent(sessionId)}` : "";
    const res = await this.request<{ artifacts: ArtifactRecord[] }>(`/artifacts${qs}`);
    return res.artifacts;
  }

  async listCheckpoints(sessionId: string): Promise<CheckpointRecord[]> {
    const res = await this.request<{ checkpoints: CheckpointRecord[] }>(
      `/sessions/${sessionId}/checkpoints`,
    );
    return res.checkpoints;
  }

  connectWebSocket(
    sessionId?: string,
    afterSeqPk?: number,
    onFrame?: (frame: Record<string, unknown>) => void,
  ): WebSocket {
    const wsBase = this.baseUrl.replace(/^http/, "ws");
    const params = new URLSearchParams({ token: this.token });
    if (sessionId) params.set("session_id", sessionId);
    if (afterSeqPk !== undefined) params.set("after_seq_pk", String(afterSeqPk));
    const ws = new WebSocket(`${wsBase}/api/v1/ws?${params.toString()}`);
    if (onFrame) {
      ws.addEventListener("message", (ev) => {
        try {
          onFrame(JSON.parse(String(ev.data)) as Record<string, unknown>);
        } catch {
          // ignore non-json
        }
      });
    }
    return ws;
  }
}
