import json
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer

from sessionmesh import SessionMeshClient, SessionMeshError


class _MockHandler(BaseHTTPRequestHandler):
    def log_message(self, format, *args):  # noqa: A002
        return

    def do_GET(self):  # noqa: N802
        if self.path == "/api/v1/health":
            self._send_json(200, {"status": "healthy", "protocol_version": "1.0.0"})
            return
        if self.headers.get("Authorization") != "Bearer test-token":
            self._send_json(401, {"error": "unauthorized"})
            return
        if self.path == "/api/v1/sessions":
            self._send_json(200, {"sessions": [{"session_id": "s1", "title": "Demo"}]})
            return
        self._send_json(404, {"error": "not found"})

    def _send_json(self, code: int, data: dict) -> None:
        raw = json.dumps(data).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)


class TestSessionMeshClient(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.server = HTTPServer(("127.0.0.1", 0), _MockHandler)
        cls.port = cls.server.server_address[1]
        cls.thread = threading.Thread(target=cls.server.serve_forever, daemon=True)
        cls.thread.start()

    @classmethod
    def tearDownClass(cls) -> None:
        cls.server.shutdown()
        cls.server.server_close()

    def test_health_and_authenticated_sessions(self) -> None:
        client = SessionMeshClient(token="test-token", base_url=f"http://127.0.0.1:{self.port}")
        self.assertEqual(client.health()["status"], "healthy")
        sessions = client.list_sessions()
        self.assertEqual(len(sessions), 1)
        self.assertEqual(sessions[0]["title"], "Demo")

    def test_unauthorized_raises_error(self) -> None:
        bad = SessionMeshClient(token="wrong", base_url=f"http://127.0.0.1:{self.port}")
        with self.assertRaises(SessionMeshError) as ctx:
            bad.list_sessions()
        self.assertEqual(ctx.exception.status, 401)


if __name__ == "__main__":
    unittest.main()
