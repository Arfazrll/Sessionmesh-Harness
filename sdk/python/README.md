# SessionMesh Python SDK

Zero-dependency Python client for the local-first SessionMesh `/api/v1` REST API (USP v1.0.0).

## Usage

```python
from sessionmesh import SessionMeshClient

client = SessionMeshClient(token="sm_admin_...")
print(client.health())
sessions = client.list_sessions()
```

## Testing

```bash
PYTHONPATH=sdk/python python -m unittest discover -s sdk/python/tests -v
```
