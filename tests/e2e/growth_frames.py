"""Run real MacCare UI JS/HTML in Chromium, with a deterministic data-only IPC fixture.
No personal folders, native picker, or privileged operations. One PNG per asserted action.
Usage: python3 tests/e2e/growth_frames.py --output /tmp/growth-frames
"""
import argparse
import html
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import time
from playwright.sync_api import sync_playwright, expect
from ui_edd import STUB_JS, detect_chrome_executable, find_free_port, navigate_to, open_app, start_preview_server

FIXTURE = """
const base=window.__TAURI__.core.invoke;
window.__growthTest={mode:'ok',messages:[],index:0};
const key='fixture-only-growth';
window.__TAURI__.core.invoke=async(cmd,args={})=>{
 const t=window.__growthTest;
 if(cmd==='pick_folder'||/growth/.test(cmd)||cmd==='cancel_scan')t.messages.push(cmd);
 if(cmd==='pick_folder')return '/Users/demo/Projeler';
 const old=JSON.parse(sessionStorage.getItem(key)||'null');
 if(cmd==='growth_baseline_status')return {canPersist:true,measuredAt:old?.measuredAt??null};
 if(cmd==='forget_growth_baseline'){sessionStorage.removeItem(key);return null;}
 if(cmd==='cancel_scan' && t.rejectPending){t.rejectPending(Error('Tarama iptal edildi'));t.rejectPending=null;return null;}
 if(cmd==='measure_folder_growth'){
  t.index++;
  if(t.mode==='wait')await new Promise((resolve,reject)=>{t.rejectPending=reject;});
  if(t.mode==='denied')throw Error('Klasör için okuma izni yok; ilk ölçüm korunuyor.');
  if(t.mode==='changed')throw Error('Seçilen klasörün kimliği ilk ölçümle eşleşmiyor; karşılaştırma yapılmadı.');
  const a=args.saveBaseline, M=1048576, row=(name,id,bytes)=>({name,identity:'1:'+id,bytes:bytes==null?null:String(bytes*M)});
  const current={version:1,root:'1:6',scopeHash:'f',measuredAt:a?1798495200:1798581600,
   rows:[row('Video',11,a?10:810),row('Arşiv',12,a?300:100),row('Belgeler',13,7),row('Kapalı',14,a?83:null)]};
  if(a)sessionStorage.setItem(key,JSON.stringify(current));
  return {current,stored:a,missing:0,previous:a?null:old};
 }
 if(/^(clean_|erase_|perform_|trash_)/.test(cmd))throw Error('Unexpected mutation');
 return base(cmd,args);
};"""

def control_contrast(page):
    """Read the actual CSS cascade, including inheritance and disabled states."""
    return page.evaluate(r"""() => {
        const rgba = value => {
            const match = /^rgba?\(([^)]+)\)$/.exec(value);
            if (!match) throw Error('Unsupported computed color: ' + value);
            const channels = match[1].split(/[,\s/]+/).map(Number);
            if (channels.length === 3) channels.push(1);
            if (channels.length !== 4 || !channels.every(Number.isFinite)) throw Error(value);
            return channels;
        };
        const over = (front, back) => front.slice(0, 3).map((v, i) => v * front[3] + back[i] * (1-front[3]));
        const luminance = rgb => rgb.map(v => {
            const c = v/255;
            return c <= 0.04045 ? c/12.92 : ((c+0.055)/1.055)**2.4;
        }).reduce((sum, c, i) => sum + c*[0.2126, 0.7152, 0.0722][i], 0);
        return [...document.querySelectorAll('#growthPanel summary, #growthPanel button')]
            .filter(el => el.getClientRects().length && getComputedStyle(el).visibility === 'visible')
            .map(el => {
                const chain = [];
                for (let parent = el; parent; parent = parent.parentElement) chain.unshift(getComputedStyle(parent));
                let bg = [255, 255, 255], opacity = 1;
                for (const style of chain) {
                    if (style.backgroundImage !== 'none') throw Error('Unsupported background image at ' + el.id);
                    bg = over(rgba(style.backgroundColor), bg);
                    opacity *= Number(style.opacity);
                }
                const fg = over(rgba(getComputedStyle(el).color), bg);
                const lums = [luminance(fg), luminance(bg)];
                return {id:el.id, label:el.textContent.trim(), disabled:!!el.disabled,
                    foreground:fg, background:bg, opacity,
                    // Do not round before checking the minimum contrast.
                    ratio:(Math.max(...lums)+0.05)/(Math.min(...lums)+0.05)};
            });
    }""")


def run(out):
    out.mkdir(parents=True, exist_ok=False)
    manifest = {"schema":1,"source":"real ui/index.html in Chromium, synthetic read-only native IPC fixture", "frames":[]}
    began=time.monotonic()
    port=find_free_port()
    server=start_preview_server(port)
    try:
        with sync_playwright() as pw:
            browser=pw.chromium.launch(executable_path=detect_chrome_executable(), headless=True)
            for width,height,dark in [(1080,800,False),(800,600,True)]:
                label="dark-800" if dark else "light-1080"
                page=browser.new_page();page.set_default_timeout(5500)
                page.add_init_script(STUB_JS+"\n"+FIXTURE)
                base=f'http://127.0.0.1:{port}'
                errors=open_app(page,base,width,height,dark)
                def capture(action, assertion, observed):
                    no=len(manifest["frames"])+1
                    filename=f"{no:02d}-{label}.png"; path=out/filename
                    page.screenshot(path=str(path),animations='disabled')
                    contrast = control_contrast(page)
                    manifest["frames"].append({"frame":no,"filename":filename,"viewport":[width,height],"theme":label,
                        "control_contrast":contrast,
                        "utc":datetime.now(timezone.utc).isoformat(),"elapsed_ms":round((time.monotonic()-began)*1000),
                        "action":action,"assertion":assertion,"observed":observed,
                        "sha256":hashlib.sha256(path.read_bytes()).hexdigest()})
                    (out/"frames.json").write_text(json.dumps(manifest,ensure_ascii=False,indent=2))
                    # Also gate disabled labels; the app's standard disabled style preserves opacity.
                    assert {"growthSummary", "growthChoose", "growthMeasure"} <= {c["id"] for c in contrast}, contrast
                    for c in contrast:
                        assert c["opacity"] == 1 and c["ratio"] >= 4.5, (
                            f'{label} frame {no}, {c["id"]}: {c["ratio"]:.2f}:1, opacity={c["opacity"]}; expected 4.5:1 and full opacity')
                def messages(): return page.evaluate('window.__growthTest.messages')
                def start_card():
                    navigate_to(page,'view-disk-haritasi','Disk Haritası')
                    page.locator('#growthSummary').focus();page.keyboard.press('Enter')
                    expect(page.locator('#growthChoose')).to_be_visible()
                    page.locator('#growthPanel').scroll_into_view_if_needed()
                start_card()
                button=page.locator('#growthMeasure');status=page.locator('#growthStatus')
                expect(button).to_be_disabled();assert messages()==[]
                capture('Disk Haritası → Dün ne büyüdü? (Enter)','Açılış ölçüm başlatmaz.','Ölçüm=0; ölçüm düğmesi devre dışı.')
                page.locator('#growthChoose').click()
                expect(status).to_have_text('Hazır. İlk ölçüm henüz alınmadı.')
                assert messages()==['pick_folder','growth_baseline_status']
                capture('Klasör seç → Projeler','Seçmek ölçüm değildir.',status.inner_text())
                button.focus();page.keyboard.press('Enter')
                expect(status).to_contain_text('İlk ölçüm kaydedildi')
                assert messages().count('measure_folder_growth')==1
                capture('İlk ölçümü al (Enter)','Bir kullanıcı aksiyonu, tek referans.',status.inner_text())
                page.reload();open_app(page,base,width,height,dark);start_card()
                assert 'measure_folder_growth' not in messages()
                page.locator('#growthChoose').click();expect(button).to_have_text('Tekrar ölç ve karşılaştır')
                capture('Yeniden aç → klasörü seç','Önceki referans var; kendiliğinden ikinci ölçüm yok.',status.inner_text())
                button.click();expect(status).to_contain_text('3 karşılaştırıldı, 1 karşılaştırılamadı.')
                observed=page.locator('#growthRows li').all_text_contents()
                assert observed==['Video+800 MiB','Arşiv−200 MiB','Belgeler0 B','KapalıÖlçülemedi'],observed
                # Keep the actual results in view for a focused visual proof.
                page.locator('#growthRows').scroll_into_view_if_needed()
                capture('Tekrar ölç ve karşılaştır','+800, −200, 0 MiB; izinsiz satıra sıfır yazılmaz.',observed)
                page.evaluate("window.__growthTest.mode='wait'");button.click()
                expect(status).to_have_text('Seçilen klasör ölçülüyor…');expect(button).to_be_disabled()
                expect(page.locator('#growthCancel')).to_be_visible()
                capture('Tekrar ölç → işlem sürüyor','Beklerken yeniden ölçüm kapalı, iptal düğmesi erişilebilir.',status.inner_text())
                page.locator('#growthCancel').click();expect(status).to_contain_text('iptal edildi');expect(button).to_be_enabled()
                assert messages().count('cancel_scan')==1
                capture('Ölçümü iptal et','İptal edilen sonuç kullanılamaz; ilk ölçüm korunur.',status.inner_text())
                page.evaluate("window.__growthTest.mode='denied'");button.click()
                expect(status).to_contain_text('okuma izni yok');expect(page.locator('#growthRows li')).to_have_count(0)
                capture('Okuma izni olmayan klasörü tekrar ölç','Hata açıklanır, eski sonuç tablosu temizlenir.',status.inner_text())
                page.evaluate("window.__growthTest.mode='changed'");button.click()
                expect(status).to_contain_text('kimliği ilk ölçümle eşleşmiyor')
                capture('Aynı ad, farklı klasör kimliği','Yanlış dizinle sayısal karşılaştırma yapılmaz.',status.inner_text())
                page.locator('#growthForget').click();expect(status).to_contain_text('unutulsun mu')
                capture('İlk ölçümü unut → onay sorusu','Karar verilmeden kayıt unutulmaz.',status.inner_text())
                page.locator('#growthCancel').click();expect(status).to_contain_text('korundu');assert 'forget_growth_baseline' not in messages()
                capture('İlk ölçümü unut → vazgeç','Vazgeçmek kayıt silmez.',status.inner_text())
                page.locator('#growthForget').click();expect(status).to_contain_text('unutulsun mu')
                assert 'forget_growth_baseline' not in messages()
                capture('İlk ölçümü unut → ikinci onay sorusu','Vazgeçilen önceki onay geçerli değildir.',status.inner_text())
                page.locator('#growthForget').click()
                expect(status).to_contain_text('İlk ölçüm unutuldu');assert messages().count('forget_growth_baseline')==1
                capture('Yalnız ölçüm kaydını unut → onay','Kaynak klasörlere dokunulmaz.',status.inner_text())
                assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
                assert not any('pageerror:' in e for e in errors),errors
                page.close()
            browser.close()
    finally:
        server.terminate();server.wait(timeout=5)
    # Contact sheet is built from the actual asserted PNGs, never mock illustrations.
    cards = []
    for f in manifest["frames"]:
        filename = html.escape(f["filename"], quote=True)
        cards.append(f'<figure><a href="{filename}"><img src="{filename}" alt="{html.escape(f["action"])}"></a>'
                     f'<figcaption><b>{f["frame"]:02d}. {html.escape(f["action"])}</b><br>'
                     f'{html.escape(f["assertion"])}<br><small>{html.escape(f["utc"])} · {html.escape(f["theme"])}</small></figcaption></figure>')
    (out/"index.html").write_text('<!doctype html><html lang="tr"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">'
        '<title>MacCare M01 · Görsel kabul</title><style>body{font:16px system-ui;background:#f4f1ea;color:#24353c;margin:2rem}main{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,21rem),1fr));gap:1rem}figure{margin:0;background:white;border-radius:12px;overflow:hidden;box-shadow:0 2px 6px #0002}img{width:100%;display:block}figcaption{padding:1rem}small{color:#475569}</style>'
        '<h1>Dün ne büyüdü?</h1><p>MacCare arayüzünde doğrulanmış eylem kareleri. Yerel arka uç yanıtları test verisiyle temsil edildi. Tam boyut için bir kareye tıklayın.</p><main>'
        +''.join(cards)+'</main></html>',encoding="utf-8")
    return len(manifest['frames'])

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--output',required=True,type=Path)
    args=parser.parse_args();print('Verified frames:',run(args.output),flush=True)
