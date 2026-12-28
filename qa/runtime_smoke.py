"""Linux acceptance check. A real OpenBud and OpenCode use a loopback model fixture.

Run with Python 3.11+ and OPENCODE_BIN set to an absolute CLI path.
Uses no real model credentials, user data directory, or browser.
"""

import contextlib
import http.server
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import threading
import time
import urllib.error
import urllib.request

BINARY = Path("target/release/openbud-server").resolve()
marker = "violet-test-5Z"
received = []
routine_started = threading.Event()
allow_finish = threading.Event()
learned = threading.Event()


class Model(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        payload = json.loads(self.rfile.read(int(self.headers["content-length"])))
        received.append(marker in str(payload["messages"]))
        if r"Saved user preferences (context only):\nI prefer brief replies" in str(payload["messages"]):
            learned.set()
        if "Review preferences" in str(payload["messages"]):
            routine_started.set()
            assert allow_finish.wait(45)
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        for part in ("Testing ", "stream 🐾", None):
            chunk = dict(id="chatcmpl-test", model="smoke", created=10,
                         object="chat.completion.chunk", choices=[dict(
                             index=0, delta={"content": part} if part else {},
                             finish_reason=None if part else "stop")])
            self.wfile.write(("data: " + json.dumps(chunk) + "\n\n").encode())
        self.wfile.write(b"data: [DONE]\n\n")


def port():
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]


def until(check, timeout=30):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        value = check()
        if value:
            return value
        time.sleep(.25)
    raise TimeoutError(check)


@contextlib.contextmanager
def server(home, address):
    env = dict(HOME=str(home), PATH=os.environ["PATH"],
               OPENCODE_BIN=os.environ["OPENCODE_BIN"],
               OPENBUD_PORT=str(address), OPENCODE_PORT=str(port()))
    work = home / "work"
    work.mkdir(exist_ok=True)
    proc = subprocess.Popen([BINARY], env=env, cwd=work)
    url = f"http://127.0.0.1:{address}/api/"

    def api(path, body=None, method=None, headers=None):
        if headers is None:
            headers = {"x-openbud-token": (work/".openbud/api-token.txt").read_text()}
        request = urllib.request.Request(url + path, method=method, headers={
            "Content-Type": "application/json", **headers
        }, data=json.dumps(body).encode() if body is not None else None)
        with urllib.request.urlopen(request, timeout=20) as result:
            return json.load(result)

    def ready():
        assert proc.poll() is None
        try:
            return api("health")["opencodeConnected"]
        except (OSError, urllib.error.URLError):
            return False

    try:
        until(ready)
        yield api
    finally:
        proc.terminate()
        proc.wait(timeout=15)


def turn(api, bud, text="Test local streaming."):
    previous = len(api("runs"))
    api("agents/" + bud + "/messages", {"content": text})

    def finished():
        runs = api("runs")
        if len(runs) > previous and runs[0]["status"] not in ("queued", "running"):
            return runs[0]

    run = until(finished)
    assert run["status"] == "succeeded", run["error"]
    assert run["resultPreview"] == "Testing stream 🐾"
    assert run["opencodeSessionId"]
    return run["opencodeSessionId"]


def main(home, model):
    config = home / ".config/opencode"
    config.mkdir(parents=True)
    (config/"opencode.json").write_text(json.dumps({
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
        for path in ["agents", "tasks", "approvals", "runs", "routines"]:
            assert api(path) == []
        for path, headers, expected in [
            ("agents", {}, 401), ("bootstrap", {"Origin": "https://example.org"}, 403),
            ("bootstrap", {"Host": "example.org"}, 403),
        ]:
            try:
                api(path, headers=headers)
            except urllib.error.HTTPError as e:
                assert e.code == expected
            else:
                raise AssertionError(path)
        print("Fresh install and API boundaries passed", flush=True)
        bud = api("agents", dict(name="June", role="QA", model="fixture/smoke",
                                 avatarEmoji="bud:Miso", avatarColor="#ff9f68"))["id"]
        api("memory/profile.md", dict(content="# Profile\nFavorite: " + marker,
                                      scope="agent", agentId=bud), "PUT")
        base = "agents/" + bud
        api(base + "/controls", dict(learn=True, followUps=True, quietStart=0, quietEnd=0), "PUT")
        session = turn(api, bud, "I prefer brief replies")
        assert api(base + "/controls")["preferences"][0]["value"] == "I prefer brief replies"
        turn(api, bud, "Remind me in 1 minute to check my agenda")
        api("routines", dict(agentId=bud, title="Check", prompt="Review preferences",
                             intervalSeconds=60, scheduleKind="interval",
                             scheduleLabel="Every minute"))
    with server(home, address) as api:
        assert len(api("agents")) == 1
        assert session == turn(api, bud)
        print("Session reuse after restart passed", flush=True)
        learned.clear()
        assert routine_started.wait(95)
        assert learned.is_set()
        try:
            assert session == turn(api, bud)
            assert any(r["kind"] == "routine" and r["status"] == "running" for r in api("runs"))
        finally:
            allow_finish.set()
        until(lambda: any("check my agenda" in t["title"] for t in api("tasks")))
        print("Concurrent chat, preference recall and reminder delivery passed")
        until(lambda: any(r["status"] == "succeeded" and r["kind"] == "routine"
                          for r in api("runs")), 100)
        assert session == api("agents")[0]["opencodeSessionId"]
        assert len(received) >= 3 and all(received)
        print("Scheduled run, chat isolation and memory injection passed")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp, http.server.ThreadingHTTPServer(("127.0.0.1", 0), Model) as model:
        threading.Thread(target=model.serve_forever, daemon=True).start()
        main(Path(temp), model)
