"""Optional real-browser smoke. Build website first; needs Python Playwright and installed Chrome.
No signed-in profile, third-party URLs, credentials, or user data is used.
Run: python scripts/check-browser.py
"""
import subprocess, os, time, urllib.request, pathlib, json, sys
from playwright.sync_api import sync_playwright
root=pathlib.Path(__file__).resolve().parent.parent
exe=root/"target/debug"/("vilok-web.exe" if os.name=="nt" else "vilok-web")
env=dict(os.environ,PORT="4187")
srv=subprocess.Popen([str(exe),"website-serve"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT)
base="http://127.0.0.1:4187"
try:
 for _ in range(50):
  try:urllib.request.urlopen(base,timeout=1).close();break
  except Exception:time.sleep(.1)
 else:raise RuntimeError("server not ready")
 with sync_playwright() as p:
  browser=p.chromium.launch(channel=os.environ.get("VILOK_BROWSER_CHANNEL","chrome"),headless=True)
  ctx=browser.new_context(permissions=["clipboard-read","clipboard-write"],accept_downloads=True)
  page=ctx.new_page()
  errors=[]; external=[]; findings=[]
  page.on("pageerror",lambda e:errors.append(str(e)))
  ctx.on("request",lambda r:external.append(r.url) if not r.url.startswith(base) and not r.url.startswith("blob:") else None)
  page.on("console",lambda m: print("console",m.type,m.text) if m.type=="error" else None)
  page.on("dialog",lambda d:d.accept())
  page.goto(base);page.wait_for_load_state("networkidle")
  page.locator("#themeToggle").click();assert page.locator("html").get_attribute("data-theme")=="light" or page.locator("html").get_attribute("data-theme")=="dark"
  page.locator("#searchToggle").click();page.locator("#searchInput").fill("security");page.locator("#searchResults .search-item").first.wait_for()
  assert "Security" in page.locator("#searchResults").inner_text();page.keyboard.press("Escape");assert not page.locator("#searchBackdrop").is_visible()
  findings.append("site theme and local search")
  page.goto(base+"/examples/");page.wait_for_load_state("networkidle");page.locator("#exampleSearch").fill("discount")
  assert page.locator("[data-example-card]:visible").count()>=1
  assert page.locator("[data-example-card]:visible").count()<page.locator("[data-example-card]").count()
  with page.expect_download() as download:page.locator("[data-download-code]:visible").first.click()
  assert download.value.suggested_filename.endswith(".vilok")
  findings.append("gallery search and download")
  page.goto(base+"/playground/?example=quiz");page.wait_for_load_state("networkidle")
  fr=page.frame_locator(".playground-frame")
  fr.locator("#engineStatus").get_by_text("Rust/WASM ready").wait_for(timeout=15000)
  ed=fr.locator("#codeEditor")
  assert "8 + 7" in ed.input_value()
  fr.locator("#inputLines").fill("15");fr.locator("#checkBtn").click()
  fr.locator("#terminal").get_by_text("Check passed. No steps ran.").wait_for()
  assert "Correct!" not in fr.locator("#terminal").inner_text()
  fr.locator("#runBtn").click();fr.locator("#terminal").get_by_text("Program finished.").wait_for()
  assert "Correct!" in fr.locator("#terminal").inner_text()
  findings.append("deep link, separate Check and Run, Rust worker")
  ed.fill("show \"<script>alert(1)</script>\"\nshow missing")
  fr.locator("#checkBtn").click();fr.locator("#terminal").get_by_text("Jump to line 2").wait_for();fr.locator("button.term-jump").click()
  assert ed.evaluate("(e)=>e.selectionStart")>0
  ed.fill('show "<script>alert(1)</script>"');fr.locator("#runBtn").click();fr.locator("#terminal").get_by_text("Program finished.").wait_for()
  assert "<script>alert(1)</script>" in fr.locator("#terminal").inner_text()
  assert fr.locator("#terminal script").count()==0
  findings.append("line error jump and escaped output")
  ed.fill("if 1 is 1");ed.press("End");ed.press("Enter")
  assert ed.input_value().endswith("\n    ")
  ed.press("Tab");assert ed.input_value().endswith("\n        ")
  ed.press("Shift+Tab");assert ed.input_value().endswith("\n    ")
  ed.fill('show "Ω😀 hello"');fr.locator("#findBtn").click();fr.locator("#findInput").fill("hello");fr.locator("#findNextBtn").click()
  assert ed.evaluate("(e)=>e.value.slice(e.selectionStart,e.selectionEnd)")=="hello"
  findings.append("editor indentation and Unicode search")
  fr.locator("#settingsBtn").click();fr.locator("#fontSizeRange").fill("20");assert "20px" in fr.locator("#fontSizeValue").inner_text()
  fr.locator("#tabLearn").click();fr.locator("[data-toggle-lesson]").first.click();assert fr.locator(".badge-done").count()==1
  fr.locator("#tabAi").click();fr.locator("[data-copy-prompt]").click();fr.locator("[data-copy-prompt]").get_by_text("Copied!").wait_for()
  findings.append("settings, progress, AI clipboard")
  # Check ignores answer batch; Run rejects oversized inputs before encoding.
  ed.fill('show 42')
  fr.locator("#inputLines").evaluate("(el)=>el.value='x'.repeat(65537)")
  fr.locator("#checkBtn").click();fr.locator("#terminal").get_by_text("Check passed. No steps ran.").wait_for()
  fr.locator("#runBtn").click();fr.locator("#terminal").get_by_text("An answer is larger than 64 KiB.",exact=False).wait_for()
  fr.locator("#inputLines").evaluate("(el)=>el.value='x'.repeat(1048577)")
  fr.locator("#runBtn").click();fr.locator("#terminal").get_by_text("Answers are larger than 1 MiB",exact=False).wait_for()
  fr.locator("#inputLines").fill("")
  ed.evaluate("(el)=>el.value='x'.repeat(1048577)")
  fr.locator("#checkBtn").click();fr.locator("#terminal").get_by_text("This program is larger than 1 MiB",exact=False).wait_for()
  findings.append("host source/input budgets and Check ignores answer batch")
  ed.fill('repeat 1000000 times\nshow "x"\nend repeat')
  fr.locator("#runBtn").evaluate("(b)=>{b.click();document.getElementById('stopBtn').click();}")
  fr.locator("#terminal").get_by_text("Execution stopped. Worker restarted cleanly.").wait_for()
  fr.locator("#engineStatus").get_by_text("Rust/WASM ready").wait_for()
  ed.fill("show 42");fr.locator("#runBtn").click();fr.locator("#terminal").get_by_text("Program finished.").wait_for();assert "42" in fr.locator("#terminal").inner_text()
  findings.append("Stop terminates and restarts worker; later run works")
  print("Verified browser interactions:",findings)
  assert not errors,errors
  assert not external,external
  print(json.dumps({"passed":findings,"page_errors":errors,"external_requests":external},ensure_ascii=False))
  browser.close()
finally:
 srv.terminate();srv.wait(timeout=5)
