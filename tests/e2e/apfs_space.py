"""Phase 5B: actual local preview UI with a synthetic IPC; no OS disk is queried."""
import json
import os
from pathlib import Path
from playwright.sync_api import sync_playwright, expect
from ui_edd import STUB_JS, find_free_port, start_preview_server, detect_chrome_executable, open_app, navigate_to

PANE = 'view-disk-haritasi'
def measure(page, spec):
    value = page.locator(spec).evaluate("(e) => {const r=e.getBoundingClientRect(); return {width:r.width,height:r.height,right:r.right,viewport:innerWidth}}")
    assert value['width'] >= 32 and value['height'] >= 32 and value['right'] <= value['viewport'] + 2, (spec,value)
    return value

def exercise(page, base_url, dark):
    errors = open_app(page, base_url, 800, 600, dark)
    # Module-test override only, after mock preview script loads. No source or real storage access.
    page.evaluate("""() => {
      const core=window.__TAURI__.core, base=core.invoke;
      window.phase5Calls=[]; window.phase5Mode='real-fixture';
      core.invoke=async function(cmd,args) {
        window.phase5Calls.push([cmd,args?.volume || null]);
        if(cmd==='list_disk_volumes' && window.phase5Mode==='unplugged') return [];
        if(cmd==='get_disk_volume_space' && window.phase5Mode==='fail') throw new Error('Synthetic read failure');
        if(cmd==='get_disk_volume_space' && ['unknown','empty','other'].includes(window.phase5Mode)) {
           const r=await base(cmd,args); r.snapshots=window.phase5Mode==='empty'?[]:null;
           r.purgeableEstimate=null; r.apfs=window.phase5Mode!=='other'; return r;
        }
        return base(cmd,args);
      };
    }""")
    navigate_to(page, PANE, 'Disk Haritası')
    page.evaluate("document.documentElement.style.zoom='150%'")
    calls=lambda:page.evaluate("window.phase5Calls.filter(([c])=>['start_disk_map_scan','get_disk_volume_space','list_disk_volumes'].includes(c))")
    assert calls()==[], calls()
    vols=page.locator('#dmVolumesBtn'); vols.click()
    chip=page.locator('#dmExternalVolumes button'); expect(chip).to_have_count(1)
    expect(chip).to_contain_text('Sentetik Test USB'); expect(chip).to_contain_text('Yalnız analiz')
    chip.focus(); chip.press('Enter'); expect(chip).to_have_attribute('aria-pressed','true')
    expect(page.locator('#dmScopeLabel')).to_have_text('/Volumes/Sentetik Test USB')
    assert [x[0] for x in calls()] == ['list_disk_volumes']
    metrics={'volumes':measure(page,'#dmVolumesBtn'),'chip':measure(page,'#dmExternalVolumes button')}
    # Unplug and replug cannot silently retain a now-stale token.
    page.evaluate("window.phase5Mode='unplugged'"); vols.click(); expect(chip).to_have_count(0)
    expect(page.locator('#dmScopeLabel')).to_contain_text('bağlantı değişti')
    expect(page.locator('#dmScanBtn')).to_be_disabled()
    page.evaluate("window.phase5Mode='real-fixture'"); vols.click(); chip.click()
    page.locator('#dmScanBtn').click()
    button=page.locator('#dmSpaceBtn'); expect(button).to_be_visible(timeout=10000)
    page.wait_for_function("!document.getElementById('dmRescanBtn').disabled")
    assert calls()[-1]==['start_disk_map_scan',{'device':'77','inode':'2'}], calls()
    assert not any(m[0]=='get_disk_volume_space' for m in calls())
    button.click(); expect(page.locator('#dmSpaceDetails')).to_be_visible()
    expect(page.locator('#dmSpaceMetrics dt')).to_have_count(5)
    summary=page.locator('#dmSnapshotDetails summary'); expect(summary).to_contain_text('(2)'); summary.focus(); summary.press('Enter')
    expect(page.locator('#dmSnapshotDetails li')).to_have_count(2)
    expect(page.locator('#dmSnapshotDetails li').first).to_have_text('2026-10-03 01:02:03')
    metrics['space']=measure(page,'#dmSpaceBtn');metrics['snapshots']=measure(page,'#dmSnapshotDetails summary')
    screenshot=os.environ.get('MACCARE_SCREEN_DIR')
    if screenshot:
        p=Path(screenshot);p.mkdir(parents=True,exist_ok=True)
        page.locator('#dmSpacePanel').screenshot(path=str(p/f"space-{'dark' if dark else 'light'}-800x600-150.png"))
    for mode,expected in [('empty','yok (0)'),('unknown','okunamadı'),('other','APFS değil')]:
        page.evaluate("m=>window.phase5Mode=m",mode); button.click()
        expect(page.locator('#dmSnapshotDetails')).to_contain_text(expected)
        expect(page.locator('#dmSpaceMetrics dd').last).to_have_text('Ölçülemedi')
    page.evaluate("window.phase5Mode='fail'");button.click()
    expect(page.locator('#dmSpaceStatus')).to_contain_text('okunamadı')
    expect(page.locator('#dmSpaceDetails')).to_be_hidden()
    # Any logs from intentionally failed synthetic IPC are benign; page JS errors never are.
    assert not [e for e in errors if e.startswith('pageerror')], errors
    assert not any('trash' in c[0] or 'clean_' in c[0] for c in page.evaluate('window.phase5Calls')), 'destructive IPC'
    print(json.dumps({'dark':dark,'viewport':[800,600],'zoom':1.5,'measurements':metrics,'traffic':calls()},ensure_ascii=False))

if __name__=='__main__':
    port=find_free_port();proc=start_preview_server(port)
    try:
        with sync_playwright() as p:
            browser=p.chromium.launch(executable_path=detect_chrome_executable(),args=['--no-sandbox'])
            for dark in (False,True):
                page=browser.new_page();page.add_init_script(STUB_JS)
                try: exercise(page,f'http://127.0.0.1:{port}',dark)
                finally: page.close()
            browser.close()
    finally:
        proc.terminate();proc.wait(timeout=5)
