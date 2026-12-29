"""Phase 5A: real browser, synthetic IPC (no user files / no real Trash)."""
from playwright.sync_api import sync_playwright
import os
from pathlib import Path
from ui_edd import find_free_port, start_preview_server, detect_chrome_executable, open_app, navigate_to, STUB_JS

def run(browser, url):
    p=browser.new_page();p.add_init_script(STUB_JS)
    errors=open_app(p,url,1080,800,False)
    navigate_to(p,"view-uygulamalar","Uygulamalar")
    p.evaluate("""() => {
      window.__lifeOps = [];
      const invoke = window.__TAURI__.core.invoke;
      window.__TAURI__.core.invoke = async (name,args) => {
        if (name==='scan_orphan_leftovers'||name==='preview_app_reset') {
           window.__lifeOps.push([name,args]);return {stateId:41,appName:'Örnek',issues:[],totalBytes:21,
             items:[{index:0,path:'~/Library/Caches/io.example.tool',category:'Önbellekler',sizeBytes:21},
                    {index:1,path:'~/Library/Preferences/io.example.tool.plist',category:'Tercihler',sizeBytes:0}]};
        }
        if (name==='trash_lifecycle_selection') { window.__lifeOps.push([name,args]);return {movedCount:1,failedCount:0,notes:[],issues:[]}; }
        return invoke(name,args)
      }
    }""")
    scan=p.locator("#orphanScanBtn");scan.wait_for(timeout=2500)
    assert p.evaluate("window.__lifeOps.length")==0
    scan.click();checks=p.locator("#lifecycleItems input[type=checkbox]");checks.first.wait_for()
    if out:=os.environ.get("LIFECYCLE_EDD_SCREENSHOTS"):
        Path(out).mkdir(parents=True,exist_ok=True);p.locator("#lifecycleReview").screenshot(path=str(Path(out)/"2026-12-28-orphan-review.png"))
    assert checks.count()==2 and not checks.first.is_checked() and not checks.last.is_checked()
    act=p.locator("#lifecycleConfirm");assert act.is_disabled()
    checks.last.check();act.click();p.locator("#modalCancelBtn").click()
    assert p.evaluate("window.__lifeOps.map(([n])=>n)")==["scan_orphan_leftovers"]
    act.click();p.locator("#modalConfirmBtn").click();p.wait_for_function("window.__lifeOps.length===2")
    assert p.evaluate("window.__lifeOps[1][1]")=={"stateId":41,"indexes":[1],"confirmed":True,"flow":"orphans"}
    # A guided preview reuses its snapshot without rescanning or preselecting.
    assert not p.evaluate("""window.dispatchEvent(new CustomEvent('maccare:show-orphan-review',{cancelable:true,detail:{stateId:81,appName:'Aday',issues:[],items:[{index:0,path:'~/Library/Caches/x.y.z',category:'Önbellekler',sizeBytes:3}]}}))""")
    assert checks.count()==1 and not checks.first.is_checked()
    p.locator("#appsScanBtn").click()
    reset=p.locator("[data-app-reset]").first;reset.wait_for();reset.click()
    checks.first.wait_for();assert not checks.first.is_checked()
    checks.first.check();act.click();assert not p.locator("#modalDisposalRow").is_visible()
    if out:=os.environ.get("LIFECYCLE_EDD_SCREENSHOTS"):
        p.locator("#modalCard").screenshot(path=str(Path(out)/"2026-12-28-reset-confirmation.png"))
    assert "sıfırla" in p.locator("#modalTitle").inner_text().lower()
    p.locator("#modalConfirmBtn").click();p.wait_for_function("window.__lifeOps.length===4")
    assert p.evaluate("window.__lifeOps[3][1].flow")=="reset"
    # Changed settings revoke a result after hand-off, during confirmation and during a scan.
    scan.click(); checks.first.wait_for(); checks.first.check(); act.click()
    p.evaluate("window.dispatchEvent(new CustomEvent('maccare:excluded-paths-changed'))")
    assert p.locator("#lifecycleReview").is_hidden(), "stale lifecycle review is still visible"
    assert act.is_disabled() and checks.count()==0
    # No write even if the web dialog was already open when the user changed exclusions.
    assert not p.locator("#modalConfirmBtn").is_visible(), "stale confirmation still shown"
    assert p.evaluate("window.__lifeOps.filter(([n])=>n==='trash_lifecycle_selection').length")==2
    p.evaluate("""() => {
      const original=window.__TAURI__.core.invoke;
      window.__TAURI__.core.invoke=(n,a)=>n==='scan_orphan_leftovers'
        ?new Promise(resolve=>{window.__release=()=>original(n,a).then(resolve);}) : original(n,a);
    }""")
    scan.click();p.wait_for_function("typeof window.__release==='function'")
    p.evaluate("window.dispatchEvent(new CustomEvent('maccare:excluded-paths-changed'));window.__release()")
    p.wait_for_function("!document.getElementById('orphanScanBtn').disabled")
    assert p.locator("#lifecycleReview").is_hidden() and checks.count()==0
    # A failed or malformed legacy preview cannot offer package-only removal.
    p.evaluate("""() => {
      window.__bundleCalls=[]; window.__previewKind='blocked';
      const prior=window.__TAURI__.core.invoke;
      window.__TAURI__.core.invoke=async (name,args)=>{
        if(name==='scan_app_leftovers'){
          window.__bundleCalls.push(name);
          if(window.__previewKind==='blocked') throw new Error('Bu uygulama hariç tutuluyor.');
          if(window.__previewKind==='invalid') return {};
          if(window.__previewKind==='badItem') return {stateId:21,items:[null],totalBytes:0,issues:[]};
          return {stateId:21,items:[],totalBytes:0,issues:[]};
        }
        if(name==='uninstall_apps'||name==='clean_app_leftovers'){
          window.__bundleCalls.push(name); throw new Error('unexpected disposal');
        }
        return prior(name,args);
      };
    }""")
    remove = p.locator(".app-uninstall-btn").first
    remove.click()
    p.get_by_text("Bu uygulama hariç tutuluyor.", exact=True).first.wait_for(timeout=4000)
    assert not p.locator("#appLeftoverModal").is_visible()
    p.evaluate("window.__previewKind='invalid'")
    remove.click()
    p.get_by_text("Kaldırma önizlemesi doğrulanamadı. Yeniden tarayın.", exact=True).first.wait_for(timeout=4000)
    assert not p.locator("#appLeftoverModal").is_visible()
    p.evaluate("window.__previewKind='badItem'"); remove.click()
    p.wait_for_function("window.__bundleCalls.length === 3")
    assert not p.locator("#appLeftoverModal").is_visible()
    p.evaluate("window.__previewKind='valid'"); remove.click()
    p.locator("#appLeftoverCancel").click()
    assert p.evaluate("window.__bundleCalls")==["scan_app_leftovers"]*4
    assert not errors,errors
    p.close(); print("PASS: no auto-scan; orphan and reset unchecked; selection-only; cancel no write; Trash-only; guided snapshot no rescan")

if __name__=="__main__":
    port=find_free_port();server=start_preview_server(port)
    try:
        with sync_playwright() as pw:
            b=pw.chromium.launch(headless=True,executable_path=detect_chrome_executable())
            run(b,f"http://127.0.0.1:{port}"); b.close()
    finally:server.terminate();server.wait(timeout=5)
