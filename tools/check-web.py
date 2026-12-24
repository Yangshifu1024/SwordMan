"""Smoke-test the built site and training socket with a fresh Chromium profile."""
import argparse
import os
from playwright.sync_api import sync_playwright


def training(page, url):
    requests = []
    page.on("request", lambda request: requests.append(request.url))
    page.goto(url + "online.html")
    page.wait_for_function("document.querySelector('#latency').textContent.includes('ms')")
    status = page.locator("#status")
    actor = page.locator("#actor")
    first = status.inner_text()
    assert "已连接" in first
    page.keyboard.down("d")
    page.wait_for_function("parseFloat(document.querySelector('#actor').style.left) > 54")
    page.keyboard.up("d")
    page.wait_for_timeout(450)
    stopped = actor.evaluate("el => el.style.left")
    page.wait_for_timeout(350)
    assert actor.evaluate("el => el.style.left") == stopped
    page.get_by_role("button", name="断开").click()
    page.get_by_role("button", name="重新连接").click()
    page.wait_for_function("document.querySelector('#latency').textContent.includes('ms')")
    actor.wait_for(state="visible")
    assert status.inner_text() != first
    assert actor.evaluate("el => el.style.left") == "50%"
    assert not any(path.endswith(".pack") for path in requests)
    assert page.evaluate("localStorage.length") == 0
    print("WebSocket movement, stop, reconnect and isolation passed")


def offline(page, url):
    sockets = []
    page.on("websocket", lambda socket: sockets.append(socket.url))
    page.goto(url+"?solo")
    for phase in ("cold", "warm", "offline"):
        if phase == "offline":
            page.context.set_offline(True)
        if phase != "cold":
            page.reload()
        page.locator("#cover").wait_for(state="detached", timeout=120000)
        page.wait_for_function("() => !!navigator.serviceWorker.controller", polling=250, timeout=60000)
        result = page.evaluate("""() => {
            const pack = performance.getEntriesByType('resource').filter(r => r.name.endsWith('.pack'));
            return [pack.length, pack.reduce((sum,r)=>sum+r.transferSize,0), performance.getEntriesByName('swordman-start')[0].startTime];
        }""")
        count, transferred, start = result
        assert count >= 1 and (transferred > 0 if phase == "cold" else transferred == 0), result
        print(f"{phase}: {transferred:,} bytes transferred, startup {start:.0f} ms")
    assert not sockets


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("url", nargs="?", default="http://127.0.0.1:8080/")
args = parser.parse_args()
with sync_playwright() as playwright:
    browser = playwright.chromium.launch(
        executable_path=os.environ.get("CHROMIUM"),
        args=["--enable-unsafe-swiftshader", "--use-gl=angle", "--use-angle=swiftshader", "--mute-audio", "--disable-dev-shm-usage"],
    )
    errors = []
    for check in (training, offline):
        page = browser.new_page(viewport={"width": 1152, "height": 648})
        page.on("console", lambda msg: print(msg.text[:350]) if msg.type in ("warning", "error") else None)
        page.on("pageerror", lambda error: errors.append(str(error)))
        check(page, args.url.rstrip("/") + "/")
        page.context.close()
    browser.close()
    assert not errors, errors
