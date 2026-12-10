"""Opens the page in a headless Chrome, lets the world run, paints into it and saves pictures.

Use: python tools/see_it_run.py            (needs: pip install playwright, and Chrome installed)
The pictures go to shots/. The script serves web/ itself and stops the server when it ends.
"""
import functools
import http.server
import json
import pathlib
import threading

from playwright.sync_api import sync_playwright

ROOT = pathlib.Path(__file__).resolve().parent.parent
SHOTS = ROOT / "shots"
SHOTS.mkdir(exist_ok=True)


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


Quiet.extensions_map[".wasm"] = "application/wasm"
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=str(ROOT / "web")))
threading.Thread(target=server.serve_forever, daemon=True).start()
url = f"http://127.0.0.1:{server.server_address[1]}/"

COUNTS = "(() => { const s = window.arena.sim; const names = {1:'sand',2:'water',3:'salt',4:'stone',5:'fire',6:'plant',7:'oil',8:'steam',9:'lava',10:'brine'}; const o = {}; for (const k in names) o[names[k]] = s.count(Number(k)); return o; })()"

try:
    with sync_playwright() as p:
        browser = p.chromium.launch(channel="chrome", headless=True)
        page = browser.new_page(viewport={"width": 1100, "height": 1000})
        errors = []
        page.on("console", lambda m: errors.append(m.text) if m.type == "error" else None)
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.goto(url)
        page.wait_for_function("window.arena !== undefined", timeout=15000)
        print("start   ", json.dumps(page.evaluate(COUNTS)))
        page.wait_for_timeout(2500)
        page.screenshot(path=str(SHOTS / "1_salt_lake.png"))

        # Paint with the real pointer: salt into the air above the lake, then fire on the reeds.
        box = page.locator("#view").bounding_box()
        page.locator("#materials button[data-id=\"3\"]").click()
        page.mouse.move(box["x"] + box["width"] * 0.35, box["y"] + box["height"] * 0.25)
        page.mouse.down()
        page.mouse.move(box["x"] + box["width"] * 0.65, box["y"] + box["height"] * 0.25, steps=25)
        page.mouse.up()
        page.wait_for_timeout(300)
        print("painted ", json.dumps(page.evaluate(COUNTS)))
        page.wait_for_timeout(4000)
        page.screenshot(path=str(SHOTS / "2_salt_falls.png"))

        page.get_by_role("button", name="Scene: volcano").click()
        page.wait_for_timeout(600)
        page.locator("#materials button[data-id=\"5\"]").click()
        page.mouse.move(box["x"] + box["width"] * 0.35, box["y"] + box["height"] * 0.155)
        page.mouse.down()
        page.mouse.move(box["x"] + box["width"] * 0.65, box["y"] + box["height"] * 0.155, steps=25)
        page.mouse.up()
        page.wait_for_timeout(5000)
        print("volcano ", json.dumps(page.evaluate(COUNTS)))
        page.screenshot(path=str(SHOTS / "3_volcano.png"))
        print("stats   ", page.locator("#stats").inner_text())
        print("errors  ", errors)
        browser.close()
finally:
    server.shutdown()
