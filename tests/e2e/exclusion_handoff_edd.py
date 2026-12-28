"""Read-only desktop UI check; uses only the project's built-in synthetic preview IPC."""
import sys,json,os
from pathlib import Path
repo=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(repo/'tests/e2e'))
from ui_edd import find_free_port,start_preview_server,detect_chrome_executable,open_app,STUB_JS
from playwright.sync_api import sync_playwright,expect
port=find_free_port(); srv=start_preview_server(port)
rows=[]
try:
 with sync_playwright() as w:
  browser=w.chromium.launch(headless=True,executable_path=detect_chrome_executable())
  for stage,boxes,container,button in [('orphans','#lifecycleItems input','#lifecycleReview','#lifecycleConfirm'),('browser','#view-tarayici-temizligi input[data-browser][data-category]','#view-tarayici-temizligi [data-scan-results]','#browserCleanBtn'),('dev','#devProjectsList input[data-dev-idx]','#devProjectsList','#devProjectsCleanBtn')]:
   p=browser.new_page();p.add_init_script(STUB_JS + """
const before = window.__TAURI__.core.invoke;
window.__TAURI__.core.invoke = (cmd,args) => cmd === 'scan_orphan_leftovers'
? Promise.resolve({stateId:777,appName:'Örnek',items:[{index:0,path:'~/Library/Caches/fake-app',category:'Önbellek',sizeBytes:2048}],issues:[],totalBytes:2048})
: before(cmd,args);""");p.set_default_timeout(4500)
   open_app(p,f'http://127.0.0.1:{port}',1080,800,False)
   p.evaluate("window.__MC_STUB__.options.pickedFolder='/Users/demo/Projeler';window.__MC_STUB__.setScanMs(80)")
   p.locator('#guidedStart').click();expect(p.locator('#guidedStatus')).to_contain_text('Tur bitti');p.locator(f'[data-stage={stage}] button').click()
   box=p.locator(boxes+':visible:enabled').first;box.check()
   pre=p.locator(button).is_enabled()
   p.evaluate("window.dispatchEvent(new CustomEvent('maccare:excluded-paths-changed',{detail:{excludedPaths:['/']}}))")
   visible=p.locator(container).is_visible(); check=p.locator(boxes+':checked:visible').count(); enabled=p.locator(button).is_enabled() and p.locator(button).is_visible()
   rows.append(dict(stage=stage,before_enabled=pre,after_visible=visible,after_checked=check,after_actionable=enabled))
   print(rows[-1],flush=True);p.close()
  for view,trigger,cmd,container,action in [
   ('tarayici-temizligi','browserScanBtn','scan_browser','#view-tarayici-temizligi [data-scan-results]','#browserCleanBtn'),
   ('hizli-temizlik','devProjectsScanBtn','scan_dev_projects','#devProjectsResults','#devProjectsCleanBtn'),
   ('hizli-temizlik','qcScanBtn','start_quick_scan','#view-hizli-temizlik [data-scan-results]','#qcCleanBtn'),
   ('genel-bakis','quickScanBtn','start_quick_scan','#view-genel-bakis [data-scan-results]','#cleanBtn')]:
   p=browser.new_page();p.add_init_script(STUB_JS);p.set_default_timeout(6000)
   open_app(p,f'http://127.0.0.1:{port}',1080,800,False)
   p.evaluate("""([view,cmd])=>{
     window.MacCare.switchView(view,{immediate:true});
     window.__MC_STUB__.setScanMs(80);window.__MC_STUB__.options.pickedFolder='/Users/demo/Projeler';
     const before=window.__TAURI__.core.invoke;window.__writes=[];
     window.__TAURI__.core.invoke=(n,args)=>{
       if (/^(clean_|perform_|trash_lifecycle)/.test(n)) window.__writes.push(n);
       return n===cmd ? new Promise(resolve=>{window.__release=()=>before(n,args).then(resolve)}) : before(n,args);
     };
   }""",[view,cmd])
   button=p.locator('#'+trigger);button.click()
   p.wait_for_function("typeof window.__release==='function'")
   p.evaluate("window.dispatchEvent(new CustomEvent('maccare:excluded-paths-changed'));window.__release()")
   expect(button).to_be_enabled(timeout=12000)
   expect(p.locator(container)).to_be_hidden()
   assert not p.locator(action).is_visible() or not p.locator(action).is_enabled()
   assert not p.evaluate('window.__writes'), 'Stale review wrote to synthetic backend'
   print('Previous-policy response discarded:',cmd,trigger,flush=True);p.close()
  browser.close()
finally: srv.terminate();srv.wait(timeout=5)
print(json.dumps(rows));sys.exit(int(any(r['after_actionable'] or r['after_visible'] or r['after_checked'] for r in rows)))
