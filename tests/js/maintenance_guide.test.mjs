import test from 'node:test';
import assert from 'node:assert/strict';
import guide from '../../ui/maintenance-logic.js';
const seq=['quick','browser','dev','orphans'];
const payload = {
  quick: {stateId:1,totalItems:0,categories:[],items:[]}, browser:{entries:[]},
  dev:{stateId:2,rootPath:'/fake',items:[]}, orphans:{stateId:3,items:[]}
};
test('read-only stages run serially and preserve the exact native snapshot',async()=>{
  const calls=[];let active=0;
  const res=await guide.survey({scan:async k=>{assert.equal(active++,0);calls.push(k);await Promise.resolve();active--;return {ok:true,data:payload[k]};}});
  assert.deepEqual(calls,seq);for(const [i,row] of res.entries()){assert.equal(row.key,seq[i]);assert.equal(row.state,'done');assert.equal(row.data,payload[row.key]);}
});
test('cancel between stages preserves previous snapshots and prohibits new work',async()=>{
  let n=0; const r=await guide.survey({scan:async k=>{n++;return {ok:true,data:payload[k]};},stopped:()=>n>0});
  assert.equal(n,1); assert.deepEqual(r.map(x=>x.state),['done','stopped','stopped','stopped']);
});
test('a declined project folder is skipped, an error is not mistaken for an empty result',async()=>{
  const r=await guide.survey({scan:async k=> k==='dev'?{skipped:true}: k==='browser'?{ok:false,error:'okunamadı'}:{ok:true,data:payload[k]}});
  assert.deepEqual(r.map(x=>x.state),['done','failed','skipped','done']);
  assert.equal(r[1].error,'okunamadı');
});
test('native cancellation is reported as stopped, not a failed or completed scan',async()=>{
  let cancel=false;
  const r=await guide.survey({stopped:()=>cancel,scan:async()=>{cancel=true;return {stopped:true};}});
  assert.deepEqual(r.map(x=>x.state),['stopped','stopped','stopped','stopped']);
});
test('missing state or unknown IPC success is not an empty scan',async()=>{
  const r=await guide.survey({scan:async()=>({ok:true,data:{ok:true}})});
  assert.deepEqual(r.map(x=>x.state),['failed','failed','failed','failed']);
});
