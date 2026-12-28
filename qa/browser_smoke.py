"""Run with Playwright Chromium, OPENCODE_BIN and optional SCREENSHOTS and AXE_JS paths."""
import http.server
import json
import os
from pathlib import Path
import tempfile
import threading

from playwright.sync_api import sync_playwright
import runtime_smoke as runtime


def exercise(page, api, url):
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.set_default_timeout(15000)
    page.goto(url)

    def click(name):
        page.get_by_role("button", name=name, exact=True).click()

    def capture(name):
        page.evaluate("document.fonts.ready")
        page.wait_for_timeout(350)
        if "SCREENSHOTS" in os.environ:
            directory = Path(os.environ["SCREENSHOTS"])
            directory.mkdir(parents=True, exist_ok=True)
            page.screenshot(path=directory / (name + ".png"), animations="disabled", full_page=True)
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), name
        if "AXE_JS" in os.environ:
            if not page.evaluate("!!window.axe"):
                page.add_script_tag(path=os.environ["AXE_JS"])
            report = page.evaluate("""async () => (await axe.run(document, {
            runOnly: {type: 'tag', values:['wcag2a','wcag2aa','wcag21a','wcag21aa']}
            })).violations.map(v=>[v.id, v.nodes.length, v.nodes[0].target[0]])""")
            if report:
                errors.append((name, report))
            print(name, report, flush=True)

    desktop = {"width": 1380, "height": 880}
    phone = {"width": 375, "height": 812}
    page.get_by_text("Choose a workspace").wait_for()
    capture("welcome")
    assert page.locator('link[rel=icon]').get_attribute("href") == "/openbud.webp"
    assert page.locator(".wordmark img").get_attribute("src") == "/openbud.webp"
    assert not api("agents")
    page.set_viewport_size(phone)
    capture("phone-welcome")
    page.set_viewport_size(desktop)
    click("Continue")
    page.get_by_text("models listed", exact=False).first.wait_for()
    capture("connect")
    click("Choose model, Server default")
    page.get_by_label("Filter models").fill("fixture")
    capture("choose-model")
    page.get_by_title("fixture/smoke", exact=True).click()
    click("Set up my Bud")
    page.locator('[name=name]').fill('Juniper')
    page.locator('[name=role]').fill('Help me plan my week')
    click("Choose avatar")
    click("Miso")
    click("Mint")
    capture("avatars")
    page.set_viewport_size(phone)
    capture("phone-avatars")
    assert api("agents") == []
    click("Done")
    click("Create Bud")
    page.get_by_text("What’s on your mind?").wait_for()
    capture("phone-chat")
    page.set_viewport_size(desktop)
    capture("chat")
    click("Choose model, fixture/smoke")
    page.locator(".model-list button").nth(2).wait_for()
    capture("models")
    page.locator(".model-list button").first.click()
    runtime.until(lambda: not api("agents")[0]["model"])
    click("Choose model, Server default")
    page.get_by_label("Filter models").fill("fixture")
    page.locator(".model-list button").first.click()
    runtime.until(lambda: api("agents")[0]["model"] == "fixture/smoke")
    click("Use light mode")
    capture("light")
    click("Show inspector")
    click("Memory, alerts & files")
    page.get_by_label("Learn preferences from chat").check()
    base = "agents/" + api("agents")[0]["id"]
    runtime.until(lambda: api(base + "/controls")["controls"]["learn"])
    click("Close personal settings")
    click("Hide inspector")
    page.locator('input[type=file]').set_input_files(
        dict(name="note.txt", mimeType="text/plain", buffer=b"Take a walk"))
    box = page.get_by_label("Message Juniper", exact=True)
    runtime.until(lambda: "Take a walk" in box.input_value())
    box.fill("Help me plan my day.")
    click("Send message")
    page.locator(".md-body").get_by_text("Testing stream 🐾").wait_for(timeout=30000)
    capture("messages")
    page.keyboard.press("Control+k")
    search = page.get_by_label("Search messages", exact=True)
    search.fill("plan my day")
    page.get_by_text("1 match", exact=True).wait_for()
    with page.expect_download() as download:
        click("Export chat as text")
    assert "Testing stream" in download.value.path().read_text()
    click("Clear search")
    capture("history")
    page.locator(".past-item").last.click()
    page.wait_for_function("document.activeElement.id.startsWith('message-')")
    click("Overview")
    capture("overview")
    page.set_viewport_size(phone)
    capture("phone-details")
    click("Close Bud details")
    click("Search chat history")
    capture("phone-history")
    page.locator(".past-item").first.click()
    page.get_by_label("Search messages", exact=True).wait_for(state="hidden")
    page.wait_for_function("document.activeElement.id.startsWith('message-')")
    page.set_viewport_size(desktop)
    click("Use dark mode")
    click("Search chat history")
    capture("dark-history")
    page.keyboard.press("Escape")
    for name in ["Tasks", "Memory", "Runs", "Audit", "Settings"]:
        click(name)
        capture(name.lower())
    assert not errors, errors


if __name__ == "__main__":
    if os.getenv("OPENBUD_TEST_BINARY"):
        runtime.BINARY = Path(os.environ["OPENBUD_TEST_BINARY"]).resolve()
    with tempfile.TemporaryDirectory() as temp, http.server.ThreadingHTTPServer(
        ("127.0.0.1", 0), runtime.Model
    ) as model, sync_playwright() as driver:
        threading.Thread(target=model.serve_forever, daemon=True).start()
        home = Path(temp)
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
        address = runtime.port()
        with runtime.server(home, address) as api:
            browser = driver.chromium.launch(executable_path=os.getenv("CHROMIUM"))
            page = browser.new_page(viewport={"width": 1380, "height": 880})
            exercise(page, api, f"http://127.0.0.1:{address}")
            browser.close()
