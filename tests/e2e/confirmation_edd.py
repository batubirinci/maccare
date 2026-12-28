"""No host actions. An absent approval UI must never itself count as consent."""
from playwright.sync_api import sync_playwright
from ui_edd import detect_chrome_executable, find_free_port, start_preview_server, open_app, STUB_JS
pnum=find_free_port(); server=start_preview_server(pnum)
try:
 with sync_playwright() as pw:
  browser=pw.chromium.launch(headless=True,executable_path=detect_chrome_executable())
  for missing,disposal in [('confirmModal',False),('confirmModal',True),('modalCancelBtn',False),('modalConfirmBtn',True),('modalTitle',False),('modalDetails',True),('modalDisposal',True),('modalWarningBox',False)]:
   p=browser.new_page();p.add_init_script(STUB_JS)
   open_app(p,f'http://127.0.0.1:{pnum}',1080,800,False)
   result=p.evaluate("""async ([missing,disposal])=>{
     const element=document.getElementById(missing);
     if(!element) throw new Error('fixture incomplete: '+missing);
     element.remove();
     return await Promise.race([window.MacCareUI.showConfirmModal({
       title:'Fixture',description:'Review',details:['fixture'],warningText:'Fixture warning',disposal
     }), new Promise(r=>setTimeout(()=>r('pending'),400))]);
   }""",[missing,disposal])
   assert result is False,(missing,disposal,result)
   print(missing,disposal,'refused',flush=True);p.close()
  browser.close()
finally:server.terminate();server.wait(timeout=5)
