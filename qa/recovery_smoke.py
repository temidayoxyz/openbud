"""Restart OpenBud with a dispatched chat and a queued chat. Run like runtime_smoke.py."""
import http.server
import json
from pathlib import Path
import tempfile
import threading

from runtime_smoke import Model, port, server, until

blocked = threading.Event()
release = threading.Event()
calls = []


class BlockFirst(Model):
    def do_POST(self):
        # Only the first request reaches the provider before shutdown.
        if not calls:
            payload = json.loads(self.rfile.read(int(self.headers["content-length"])))
            assert "First dispatch" in str(payload["messages"])
            calls.append("first")
            blocked.set()
            release.wait(60)
            return
        calls.append("later")
        super().do_POST()


def test_restart(home, model):
    config = home / ".config/opencode"
    config.mkdir(parents=True)
    (config / "opencode.json").write_text(json.dumps({
        "model": "fixture/smoke",
        "provider": {"fixture": {
            "npm": "@ai-sdk/openai-compatible", "name": "Loopback test",
            "options": {"baseURL": f"http://127.0.0.1:{model.server_port}/v1",
                        "apiKey": "local-test-only"},
            "models": {"smoke": {"name": "Smoke"}}
        }}
    }))
    address = port()
    with server(home, address) as api:
        bud = api("agents", dict(name="June", role="QA", model="fixture/smoke"))["id"]
        path = f"agents/{bud}/messages"
        api(path, dict(content="First dispatch"))
        assert blocked.wait(30)
        first = api("runs")[0]
        assert first["status"] == "running"
        api(path, dict(content="Still queued"))
        second = api("runs")[0]
        assert second["status"] == "queued"
    release.set()
    with server(home, address) as api:
        until(lambda: any(r["id"] == second["id"] and r["status"] == "succeeded"
                          for r in api("runs")))
        assert any(r["id"] == first["id"] and r["status"] == "interrupted" for r in api("runs")), [(r["status"],r["error"]) for r in api("runs")]
        assert api(f"runs/{first['id']}/checkpoint")["request"] == "First dispatch"
        assert len(api("runs")) == 2
        assert calls == ["first", "later"]
        print("Queued chat recovered once. Dispatched chat held for review.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp, http.server.ThreadingHTTPServer(("127.0.0.1", 0), BlockFirst) as model:
        threading.Thread(target=model.serve_forever, daemon=True).start()
        test_restart(Path(temp), model)
