"""Guided-maintenance Chromium gate: all IPC is fixture-only, never an OS action."""
import os
from playwright.sync_api import sync_playwright, expect
from ui_edd import detect_chrome_executable, find_free_port, start_preview_server, STUB_JS

port = find_free_port()
server = start_preview_server(port)
opts = {"headless": True, "args": ["--no-sandbox"]}
if exe := detect_chrome_executable():
    opts["executable_path"] = exe
try:
    with sync_playwright() as pw:
        b = pw.chromium.launch(**opts)
        page = b.new_page(viewport={"width":1080,"height":900},reduced_motion="reduce")
        # Orphans belong to 5A; exercise the 6B hand-off contract without inventing 5A's UI.
        page.add_init_script(STUB_JS + """
const before = window.__TAURI__.core.invoke;
window.__guideIpc = [];
window.__TAURI__.core.invoke = (cmd,args) => {
  window.__guideIpc.push(cmd);
  if (cmd === 'scan_orphan_leftovers') return Promise.resolve({stateId:777,appName:'Örnek',items:[{index:0,path:'~/Library/Caches/fake-app',category:'Önbellek',sizeBytes:2048}],issues:[],totalBytes:2048});
  return before(cmd,args);
};""")
        page.goto(f"http://127.0.0.1:{port}/ui/index.html")
        expect(page.locator('#guidedStart')).to_be_visible()
        cmds = ['start_quick_scan','scan_browser','pick_folder','scan_dev_projects','scan_orphan_leftovers']
        def calls():
            return page.evaluate('window.__guideIpc')
        assert not any(c in calls() for c in cmds)
        page.evaluate("window.__MC_STUB__.options.pickedFolder='/Users/demo/Projeler'; window.__MC_STUB__.setScanMs(110)")
        page.locator('#guidedStart').click()
        expect(page.locator('#guidedStatus')).to_contain_text("Tur bitti")
        assert [c for c in calls() if c in cmds] == cmds
        expect(page.locator('#guidedRows button:visible')).to_have_count(4)
        if destination := os.getenv('MACCARE_6B_SCREENSHOT'):
            page.locator('#guidedMaintenance').screenshot(path=destination)
        page.locator('[data-stage=quick] button').click()
        expect(page.locator('#view-hizli-temizlik [data-scan-results]')).to_be_visible()
        expect(page.locator('#qcCleanBtn')).to_be_disabled()
        page.evaluate("window.MacCare.switchView('genel-bakis',{immediate:true})")
        page.locator('[data-stage=browser] button').click()
        expect(page.locator('#view-tarayici-temizligi [data-scan-results]')).to_be_visible()
        assert page.locator('input[data-browser][data-category]:checked').count() == 0
        page.evaluate("window.MacCare.switchView('genel-bakis',{immediate:true})")
        page.locator('[data-stage=dev] button').click()
        expect(page.locator('#devProjectsSummary')).to_contain_text('Projeler')
        expect(page.locator('#devProjectsCleanBtn')).to_be_disabled()
        page.evaluate("window.MacCare.switchView('genel-bakis',{immediate:true})")
        orphan_button = page.locator('[data-stage=orphans] button')
        integrated = page.locator('#lifecycleReview').count() == 1
        if not integrated:
            orphan_button.click()
            expect(page.locator('#guidedStatus')).to_contain_text('Sonucunuz korunuyor')
            expect(orphan_button).to_be_visible()
            page.evaluate("""window.addEventListener('maccare:show-orphan-review',e=>e.preventDefault(),{once:true})""")
        page.evaluate("""window.addEventListener('maccare:show-orphan-review',e=>{window.__orphanHandoff=e.detail;},{once:true})""")
        orphan_button.click()
        assert page.evaluate('window.__orphanHandoff.stateId') == 777
        if integrated:
            expect(page.locator('#lifecycleReview')).to_be_visible()
            expect(page.locator('#lifecycleItems')).to_contain_text('fake-app')
            expect(page.locator('#lifecycleConfirm')).to_be_disabled()
        print('Orphan handoff:', 'real integrated 5A review' if integrated else 'absent receiver + synthetic receiver contract')
        assert [c for c in calls() if c in cmds] == cmds, "Review may not start any rescan"
        assert not any(c.startswith(('clean_','perform_')) for c in calls())
        page.evaluate("window.MacCare.switchView('genel-bakis',{immediate:true});window.__guideIpc=[];window.__MC_STUB__.setScanMs(900)")
        page.locator('#guidedStart').click()
        page.locator('#guidedStop').click()
        expect(page.locator('#guidedStatus')).to_contain_text('Tur durduruldu')
        assert [c for c in calls() if c in cmds] == ['start_quick_scan']
        assert 'stop_guided_scan' in calls()
        assert 'cancel_scan' not in calls(), "Guide must never cancel somebody else's scan"
        # Cross-phase exclusion changes invalidate guided snapshots, both completed and in flight.
        page.evaluate("window.__MC_STUB__.setScanMs(80)")
        page.locator('#guidedStart').click()
        expect(page.locator('#guidedStatus')).to_contain_text('Tur bitti')
        expect(page.locator('#guidedRows button:visible')).to_have_count(4)
        page.evaluate("window.dispatchEvent(new CustomEvent('maccare:excluded-paths-changed'))")
        expect(page.locator('#guidedRows button:visible')).to_have_count(0, timeout=1500)
        expect(page.locator('#guidedStatus')).to_contain_text('yeniden başlatın')
        page.evaluate("window.__guideIpc=[];window.__MC_STUB__.setScanMs(600)")
        page.locator('#guidedStart').click()
        page.wait_for_function("window.__guideIpc.includes('start_quick_scan')")
        page.evaluate("window.dispatchEvent(new CustomEvent('maccare:excluded-paths-changed'))")
        expect(page.locator('#guidedStart')).to_be_enabled()
        expect(page.locator('#guidedRows button:visible')).to_have_count(0)
        expect(page.locator('#guidedStatus')).to_contain_text('yeniden başlatın')
        assert not any(c in calls() for c in ('cancel_scan','scan_browser','scan_orphan_leftovers','scan_dev_projects'))
        assert 'stop_guided_scan' in calls()
        page.locator('#guidedMaintenance summary').click()
        page.locator('#quickLookMaintenance').click()
        expect(page.locator('#fixedTaskStatus')).to_contain_text('Vazgeçildi')
        page.evaluate("window.MacCare.switchView('ayarlar',{immediate:true})")
        expect(page.locator('#prefTrayEnabled')).not_to_be_checked()
        page.locator('#prefTrayEnabled').check()
        assert 'apply_tray_preference' not in calls()
        save = page.locator('#saveSettingsBtn')
        if not save.count():
            save = page.get_by_role('button',name='Ayarları Kaydet')
        save.click()
        page.wait_for_function("window.__guideIpc.includes('apply_tray_preference')")
        assert page.evaluate("window.__MC_STUB__.calls.filter(x=>x.command==='save_preferences').at(-1).args.preferences.trayEnabled")
        assert not any(c.startswith(('clean_','perform_')) for c in calls())
        print("PASS: idle; ordered real-UI/fixture-IPC survey; four snapshot handoffs; no preselection; no rescan; cancellation boundary; native action refusal; opt-in saved tray; zero cleanup IPC.")
        b.close()
finally:
    server.terminate()
    server.wait(timeout=5)
