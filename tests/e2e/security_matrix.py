"""Güvenlik ekranı: yalnız sahte uygulama köprüsü; gerçek komutlar başlatılmaz."""
from __future__ import annotations

import os
from pathlib import Path


def run_security_matrix(browser, base_url, stub_js):
    failures = []
    for w, h in ((800, 600), (1080, 800), (1440, 900)):
        for dark in (False, True):
            ctx = browser.new_context(viewport={"width":w,"height":h}, reduced_motion="reduce")
            ctx.add_init_script(stub_js)
            page = ctx.new_page()
            errors = []
            page.on("pageerror", lambda e:errors.append(str(e)))
            try:
                page.goto(base_url+"/ui/index.html#sistem-izleme",wait_until="domcontentloaded")
                page.locator("#securityInspect").wait_for()
                page.evaluate("(dark)=>document.documentElement.classList.toggle('dark',dark)",dark)
                assert page.evaluate("()=>window.__MC_STUB__.calls.every(x=>x.command!=='inspect_security')")
                page.locator("#securityInspect").click()
                page.locator("#securityResults").wait_for()
                assert page.evaluate("()=>window.__MC_STUB__.calls.filter(x=>x.command==='inspect_security').length") == 1
                assert page.locator("#securityCards").get_by_text("Doğrulanamadı",exact=True).is_visible()
                page.locator("#securityAuditPanel summary").all()[0].click()
                assert 'Kullanıcı cron görevleri: Doğrulanamadı' in page.locator("#securityHealth").inner_text()
                assert 'Kullanıcı at görevleri: 0' in page.locator("#securityHealth").inner_text()
                page.locator("#securityAuditPanel summary").all()[1].click()
                assert 'Yalnızca bu Mac' in page.locator("#securityListeners").inner_text()
                page.locator("#securityAuditPanel summary").all()[2].click()
                assert 'Örnek eklenti' in page.locator("#securityEntries").inner_text()
                page.locator("#securityFilter").select_option("attention")
                assert 'listelenecek öğe yok' in page.locator("#securityEntries").inner_text()
                page.locator("#securityFilter").select_option("all")
                for zoom in (1, 1.25, 1.5):
                    page.evaluate("(z)=>{document.documentElement.style.zoom=String(z)}",zoom)
                    geometry = page.evaluate("""() => {
                       const p = document.getElementById('securityAuditPanel'), box=p.getBoundingClientRect();
                       const els=[...p.querySelectorAll('button:not([hidden]),summary,select')].filter(e=>e.getClientRects().length);
                       const narrow=els.filter(e=>e.getBoundingClientRect().height < 23.5 || e.getBoundingClientRect().width < 23.5).length;
                       const outside=els.filter(e=>e.getBoundingClientRect().right>box.right+2).length;
                       function rgb(s){return (s.match(/[0-9.]+/g)||[]).slice(0,3).map(v=>Number(v)/255)}
                       function lum(s){return rgb(s).map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4).reduce((a,v,i)=>a+v*[.2126,.7152,.0722][i],0)}
                       function ratio(f,b){const x=lum(f),y=lum(b);return (Math.max(x,y)+.05)/(Math.min(x,y)+.05)}
                       const cs=getComputedStyle(p),bs=getComputedStyle(document.getElementById('securityInspect')),note=getComputedStyle(document.getElementById('securityStatus'));
                       return [outside,narrow,p.scrollWidth-p.clientWidth,ratio(cs.color,cs.backgroundColor),ratio(bs.color,bs.backgroundColor),ratio(note.color,cs.backgroundColor)]
                    }""")
                    assert geometry[0] == geometry[1] == 0 and geometry[2] <= 2 and min(geometry[3:]) >= 4.5, f"{zoom=} {geometry=}"
                    print(f"[Security] {w}×{h} {'dark' if dark else 'light'} @{int(zoom*100)}% nodes/contrast/pass {geometry}",flush=True)
                    img=os.environ.get("MACCARE_SECURITY_SCREENSHOTS")
                    if img and (w,zoom)==(1080,1):
                        folder=Path(img);folder.mkdir(parents=True,exist_ok=True)
                        page.evaluate("()=>{document.querySelectorAll('#securityAuditPanel details').forEach(el=>el.open=false);document.getElementById('securityAuditPanel').scrollIntoView({block:'center'})}")
                        page.locator("#securityAuditPanel").screenshot(path=str(folder/("6a-dark.png" if dark else "6a-light.png")))
                        page.evaluate("()=>document.querySelectorAll('#securityAuditPanel details').forEach(el=>el.open=true)")
                assert not errors,errors
                # No process queries are started merely by toggling filters or viewport.
                assert page.evaluate("()=>window.__MC_STUB__.calls.filter(x=>x.command==='inspect_security').length")==1
            except Exception as e:
                failures.append(f"[Security] {w}×{h} dark={dark}: {e}")
            finally:
                ctx.close()
    return failures


if __name__ == "__main__":
    from ui_edd import STUB_JS, detect_chrome_executable, find_free_port, start_preview_server
    from playwright.sync_api import sync_playwright
    port=find_free_port();server=start_preview_server(port)
    try:
        with sync_playwright() as p:
            kwargs={"executable_path":detect_chrome_executable()} if detect_chrome_executable() else {}
            browser=p.chromium.launch(headless=True,**kwargs)
            try: errors=run_security_matrix(browser,f"http://127.0.0.1:{port}",STUB_JS)
            finally: browser.close()
        print("security findings:",errors)
        raise SystemExit(bool(errors))
    finally:
        server.terminate();server.wait(timeout=5)
