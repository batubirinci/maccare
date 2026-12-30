/* No work starts on navigation, opening the card, or choosing a folder. */
(function () {
  'use strict';
  const $=id=>document.getElementById('growth'+id);
  const invoke=(cmd,args)=>window.MacCareUI.invokeTauriDetailed(cmd,args);
  const L=window.MacCareGrowth;
  const time=v=>new Date(v*1000).toLocaleString('tr-TR');
  let folder=null, reference=null, date=null, persist=true, busy=false, confirming=false, damaged=false, revision=0;
  function say(s){$('Status').textContent=s;}
  function sync(){
    $('Choose').disabled=busy;
    $('Measure').disabled=!folder||busy||confirming||damaged;
    $('Measure').textContent=date===null?'İlk ölçümü al':'Tekrar ölç ve karşılaştır';
    $('Forget').hidden=(date===null&&!damaged)||busy;
    $('Forget').textContent=confirming?'Evet, yalnızca kaydı unut':'İlk ölçümü unut';
    $('Cancel').hidden=!busy&&!confirming;
    $('Cancel').textContent=confirming?'Vazgeç':'Ölçümü iptal et';
  }
  function details(s){$('Info').textContent=s;}
  function saved(){return persist?'Klasör adları yerine özetleri ve ölçüler bu Mac’te saklanır.':'Yerel kayıt kapalı; ilk ölçüm yalnız bu oturumda tutulur.';}
  function render(v){
    const list=$('Rows');list.replaceChildren();
    const fragment=document.createDocumentFragment();
    for (const r of v.rows) {
      const li=document.createElement('li'), name=document.createElement('span'), value=document.createElement('strong');
      li.className='flex flex-wrap justify-between items-center gap-2 bg-surface-container-low rounded-xl px-3 py-2';
      name.textContent=r.name;name.style.overflowWrap='anywhere';
      value.textContent=r.delta===null?r.reason:L.formatDelta(r.delta);
      if(r.delta!==null) value.title=BigInt(r.delta).toLocaleString('tr-TR')+' bayt';
      li.append(name,value);fragment.append(li);
    }
    list.append(fragment);
  }
  const error=r=>r.reason==='no-ipc'?'Bu işlem yalnız MacCare uygulamasında kullanılabilir.':String(r.error?.message || r.error || 'Ölçüm tamamlanamadı.');
  $('Choose').addEventListener('click',async()=>{
    if(busy)return;
    const token=++revision;
    const res=await invoke('pick_folder');
    if(token!==revision)return;
    if(!res.ok){say(error(res));return;}
    if(typeof res.data!=='string'||!res.data){say('Klasör seçilmedi; ölçüm başlatılmadı.');return;}
    const status=await invoke('growth_baseline_status');
    if(token!==revision)return;
    $('Rows').replaceChildren();confirming=false;
    if(!status.ok){folder=null;$('Folder').textContent='Klasör seçilmedi';date=null;say(error(status));sync();return;}
    folder=res.data;$('Folder').textContent=folder;
    persist=status.data.canPersist;damaged=status.data.unreadable===true;
    if(persist) reference=null;
    date=persist?status.data.measuredAt:reference?.measuredAt??null;
    details(saved()+' Dosya içerikleri okunmaz.');
    say(damaged?'Önceki ölçüm okunamadı. Yalnız kaydı unutup yeni bir ölçüm alabilirsiniz.':date===null?'Hazır. İlk ölçüm henüz alınmadı.':'İlk ölçüm: '+time(date)+'. Aynı klasörü seçtiğinizde karşılaştırabilirsiniz.');
    sync();
  });
  $('Measure').addEventListener('click',async()=>{
    if(!folder||busy||confirming||damaged)return;
    const first=date===null, token=revision;
    busy=true;sync();$('Rows').replaceChildren();say('Seçilen klasör ölçülüyor…');
    try{
      const res=await invoke('measure_folder_growth',{folder,saveBaseline:first,expectedRoot:reference?.root??null});
      if(token!==revision)return;
      if(!res.ok){say(error(res));return;}
      const response=res.data, current=L.parseBaseline(JSON.stringify(response.current));
      if(!current){say('Ölçüm doğrulanamadı.');return;}
      if(first){
        reference=response.stored?null:current;persist=response.stored;date=current.measuredAt;
        details(saved());
        const unknown=current.rows.filter(r=>r.bytes===null).length;
        say('İlk ölçüm '+(persist?'kaydedildi':'bu oturuma alındı')+': '+time(date)+'. '+current.rows.length+' alt öğe; '+unknown+' ölçülemedi. Karşılaştırmak için tekrar ölçün.');
        return;
      }
      const before=response.previous?L.parseBaseline(JSON.stringify(response.previous)):reference;
      if(!before){say('İlk ölçüm artık mevcut değil. Klasörü yeniden seçin.');return;}
      const result=L.compare(before,current);
      if(result.kind!=='compared'){say(result.kind==='changed-root'?'Klasör kimliği değişti; karşılaştırma yapılmadı.':'Koruma kapsamı değişti; yeni bir ilk ölçüm alın.');return;}
      render(result);
      const known=result.rows.filter(r=>r.delta!==null).length;
      const missing=result.missing+(response.missing||0);
      say(time(before.measuredAt)+' → '+time(current.measuredAt)+': '+known+' karşılaştırıldı, '+(result.rows.length-known)+' karşılaştırılamadı.'+(missing?' Önceki '+missing+' öğe artık görünmüyor; silinmiş sayılmadı.':''));
    }finally{busy=false;sync();}
  });
  $('Forget').addEventListener('click',async()=>{
    if(busy)return;
    if(!confirming){confirming=true;say('Yalnız ilk ölçüm kaydı unutulsun mu? Klasörleriniz değişmez.');sync();return;}
    confirming=false;const res=persist?await invoke('forget_growth_baseline'):{ok:true};
    if(!res.ok){say(error(res));sync();return;}
    reference=null;date=null;damaged=false;$('Rows').replaceChildren();say('İlk ölçüm unutuldu; klasörleriniz değişmedi.');sync();
  });
  $('Cancel').addEventListener('click',async()=>{
    if(confirming){confirming=false;say('İlk ölçüm korundu.');sync();return;}
    if(busy){say('İptal bekleniyor…');const r=await invoke('cancel_scan');if(!r.ok&&busy)say(error(r));}
  });
  window.addEventListener('maccare:excluded-paths-changed',()=>{
    revision++;folder=null;reference=null;date=null;confirming=false;damaged=false;$('Folder').textContent='Klasör seçilmedi';
    $('Rows').replaceChildren();say('Koruma ayarları değişti. Klasörü yeniden seçin.');sync();
  });
  sync();
})();
