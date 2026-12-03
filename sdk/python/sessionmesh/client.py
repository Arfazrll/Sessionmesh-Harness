from __future__ import annotations

import json
import urllib.error
import urllib.parse
import urllib.request
from typing import Any, Dict, List, Optional


class SessionMeshError(RuntimeError):
    """Raised when the local SessionMesh API returns an error status."""

    def __init__(self, status: int, message: str) -> None:
        super().__init__(f"SessionMesh API {status}: {message}")
        self.status = status
        self.message = message


class SessionMeshClient:
    """Zero-dependency Python client for the SessionMesh /api/v1 REST API (USP v1.0.0)."""

    def __init__(self, token: str, base_url: str = "http://127.0.0.1:4180", timeout: float = 30.0) -> None:
        self.base_url = base_url.rstrip("/")
        self.token = token
        self.timeout = timeout

    def _request(self, method: str, path: str, body: Optional[Dict[str, Any]] = None) -> Any:
        url = f"{self.base_url}/api/v1{path}"
        headers = {"Accept": "application/json"}
        if self.token:
            headers["Authorization"] = f"Bearer {self.token}"
        data: Optional[bytes] = None
        if body is not None:
            data = json.dumps(body).encode("utf-8")
            headers["Content-Type"] = "application/json"

        req = urllib.request.Request(url, data=data, headers=headers, method=method)
        parsed = urllib.parse.urlparse(url)
        is_loopback = parsed.hostname in ("127.0.0.1", "localhost", "::1")
        opener = (
            urllib.request.build_opener(urllib.request.ProxyHandler({}))
            if is_loopback
            else urllib.request.build_opener()
        )
        try:
            with opener.open(req, timeout=self.timeout) as resp:
                if resp.status == 204:
                    return None
                raw = resp.read().decode("utf-8")
                return json.loads(raw) if raw else None
        except urllib.error.HTTPError as err:
            detail = err.read().decode("utf-8", errors="replace")
            raise SessionMeshError(err.code, detail) from err

    def health(self) -> Dict[str, Any]:
        return self._request("GET", "/health")

    def list_sessions(self, query: Optional[str] = None) -> List[Dict[str, Any]]:
        qs = f"?q={urllib.parse.quote(query)}" if query else ""
        return self._request("GET", f"/sessions{qs}")["sessions"]

    def create_session(
        self,
        title: str,
        description: str = "",
        shared_instructions: str = "",
        tags: Optional[List[str]] = None,
    ) -> Dict[str, Any]:
        return self._request(
            "POST",
            "/sessions",
            {
                "title": title,
                "description": description,
                "shared_instructions": shared_instructions,
                "tags": tags or [],
            },
        )

    def list_messages(self, session_id: str, branch_id: Optional[str] = None) -> List[Dict[str, Any]]:
        qs = f"?branch_id={urllib.parse.quote(branch_id)}" if branch_id else ""
        return self._request("GET", f"/sessions/{session_id}/messages{qs}")["messages"]

    def ingest_event(self, event: Dict[str, Any]) -> Dict[str, Any]:
        return self._request("POST", "/events", event)

    def compile_context(
        self,
        session_id: str,
        target_provider: str = "generic",
        policy: str = "full",
        token_budget: int = 8192,
    ) -> Dict[str, Any]:
        return self._request(
            "POST",
            f"/sessions/{session_id}/context/compile",
            {
                "target_provider": target_provider,
                "policy": policy,
                "token_budget": token_budget,
            },
        )

    def workspace_send(
        self,
        session_id: str,
        provider_id: str,
        prompt: str,
        model: Optional[str] = None,
    ) -> Dict[str, Any]:
        payload: Dict[str, Any] = {"provider_id": provider_id, "prompt": prompt}
        if model:
            payload["model"] = model
        return self._request("POST", f"/sessions/{session_id}/workspace/send", payload)

    def list_providers(self) -> List[Dict[str, Any]]:
        return self._request("GET", "/providers")["providers"]

    def export_session(self, session_id: str) -> Dict[str, Any]:
        return self._request("GET", f"/sessions/{session_id}/export")

    def import_session(self, archive: Dict[str, Any]) -> Dict[str, Any]:
        return self._request("POST", "/sessions/import", archive)
