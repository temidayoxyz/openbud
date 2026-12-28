"""Exercise question, permission and cancellation against installed OpenCode and Chromium."""

import http.server
import json
import os
import tempfile
import threading
import urllib.error
import uuid
from pathlib import Path

import runtime_smoke as r
from playwright.sync_api import sync_playwright

r.BINARY = Path(os.getenv("OPENBUD_TEST_BINARY", r.BINARY)).resolve()
results = []
questions = [
    dict(
        header="Time",
        question="When should I send it?",
        options=[
            dict(label="Morning", description="Before noon"),
            dict(label="Evening", description="After 6 PM"),
        ],
    ),
    dict(
        header="Days",
        question="Which days?",
        multiple=True,
        options=[
            dict(label="Monday", description=""),
            dict(label="Friday", description=""),
        ],
    ),
]


class Model(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        if body["messages"][-1]["role"] == "tool":
            results.append(str(body["messages"][-1]))
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        ask = body["messages"][-1]["role"] == "user"
        shell = "Check command" in str(body["messages"][-1])
        tool = "bash" if shell else "question"
        args = (
            dict(command="printf openbud-ok", description="Check local output")
            if shell
            else dict(questions=questions)
        )
        delta = (
            dict(
                tool_calls=[
                    dict(
                        index=0,
                        id="call_" + uuid.uuid4().hex,
                        type="function",
                        function=dict(name=tool, arguments=json.dumps(args)),
                    )
                ]
            )
            if ask
            else dict(content="Answer recorded.")
        )
        for part in (delta, None):
            chunk = dict(
                id="chatcmpl-test",
                model="smoke",
                created=10,
                object="chat.completion.chunk",
                choices=[
                    dict(
                        index=0,
                        delta=part or {},
                        finish_reason=None
                        if part
                        else ("tool_calls" if ask else "stop"),
                    )
                ],
            )
            self.wfile.write(("data: " + json.dumps(chunk) + "\n\n").encode())
        self.wfile.write(b"data: [DONE]\n\n")


with (
    tempfile.TemporaryDirectory() as temp,
    http.server.ThreadingHTTPServer(("127.0.0.1", 0), Model) as model,
):
    threading.Thread(target=model.serve_forever, daemon=True).start()
    home = Path(temp)
    config = home / ".config/opencode"
    config.mkdir(parents=True)
    (config / "opencode.json").write_text(
        json.dumps(
            {
                "model": "fixture/smoke",
                "permission": {"bash": "ask"},
                "provider": {
                    "fixture": {
                        "npm": "@ai-sdk/openai-compatible",
                        "name": "Loopback test",
                        "options": {
                            "baseURL": f"http://127.0.0.1:{model.server_port}/v1",
                            "apiKey": "local-test-only",
                        },
                        "models": {"smoke": {"name": "Smoke"}},
                    }
                },
            }
        )
    )
    address = r.port()
    with r.server(home, address) as api:
        bud = api(
            "agents",
            dict(
                name="June",
                role="QA",
                model="fixture/smoke",
                avatarEmoji="bud:Miso",
                avatarColor="#64d5b1",
            ),
        )["id"]

        def pending(text):
            api(f"agents/{bud}/messages", dict(content=text))
            return r.until(
                lambda: next(
                    (x for x in api("approvals") if x["status"] == "pending"), None
                ),
                45,
            )

        def done(status):
            run = r.until(
                lambda: next(
                    (
                        x
                        for x in api("runs")[:1]
                        if x["status"] not in ["queued", "running", "waiting_approval"]
                    ),
                    None,
                )
            )
            assert run["status"] == status, run
            assert run["opencodeSessionId"] == session
            print(status, run["title"])
            return api("runs/" + run["id"] + "/events")

        def refused(path, body):
            try:
                api(path, body)
            except urllib.error.HTTPError as error:
                assert 400 <= error.code < 500, error
            else:
                raise AssertionError("Invalid response accepted")

        with sync_playwright() as driver:
            browser = driver.chromium.launch(executable_path=os.getenv("CHROMIUM"))
            page = browser.new_page(viewport={"width": 1280, "height": 900})
            page.set_default_timeout(10000)
            page.goto(f"http://127.0.0.1:{address}")
            q = pending("Ask about my schedule")
            assert q["actionKind"] == "question"
            session = q["payload"]["session_id"]
            path = "questions/" + q["id"]
            refused("approvals/" + q["id"] + "/resolve", dict(approved=True))
            refused(path, dict(answers=[["Missing field"]]))
            form = page.locator("form.question-card")
            form.wait_for()
            page.reload()
            form.wait_for()
            form.get_by_role("radio").first.check()
            form.get_by_role("textbox").first.fill("Noon")
            assert not form.get_by_role("radio").first.is_checked()
            for choice in form.get_by_role("checkbox").all():
                choice.check()
            if "SCREENSHOTS" in os.environ:
                page.screenshot(path=Path(os.environ["SCREENSHOTS"]) / "question.png")
            if "AXE_JS" in os.environ:
                page.add_script_tag(path=os.environ["AXE_JS"])
                violations = page.evaluate(
                    """async () => (await axe.run(document, {runOnly:{type:'tag',values:['wcag2a','wcag2aa','wcag21a','wcag21aa']}})).violations.map(v=>[v.id,v.nodes[0].target])"""
                )
                assert not violations, violations
            form.get_by_text("Send answers").click()
            done("succeeded")
            assert "Noon" in results[-1] and "Monday, Friday" in results[-1]
            refused(path, dict(reject=True))
            pending("Ask about my schedule again")
            form.get_by_text("Dismiss", exact=False).click()
            done("cancelled")
            p = pending("Check command")
            assert p["actionKind"] == "shell"
            refused("questions/" + p["id"], dict(reject=True))
            page.get_by_role("button", name="Allow once").click()
            events = done("succeeded")
            assert "openbud-ok" in results[-1]
            assert any(
                e["kind"] == "session.tool.success"
                and e["payload"]["callID"]
                and e["payload"]["tool"] == "bash"
                and e["payload"]["structured"]["exit"] == 0
                for e in events
            )
            pending("Check command again")
            page.get_by_role("button", name="Deny").click()
            done("cancelled")
            assert len(results) == 2
            pending("Ask again")
            api("runs/" + api("runs")[0]["id"] + "/cancel", {})
            done("cancelled")
            assert not any(a["status"] == "pending" for a in api("approvals"))
            browser.close()
            stale = pending("Ask before restart")
    with r.server(home, address) as api:
        assert api("runs")[0]["status"] == "interrupted"
        assert api("approvals")[0]["status"] == "expired"
        refused("questions/" + stale["id"], dict(answers=[["Noon"], ["Friday"]]))
        assert len(results) == 2
        print("Restart expired the pending form without replay")
