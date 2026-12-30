import test from 'node:test';
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
const require = createRequire(import.meta.url);
const {compare, parseBaseline, formatDelta} = require('../../ui/growth-logic.js');
const M = 1048576n;
const item=(name,id,m)=>({name,identity:id,bytes:m===null?null:String(BigInt(m)*M)});
const snap=(rows,root='1:5',time=123456)=>({version:1,root,measuredAt:time,rows});
test('exact +800/-200/0 MiB across matched direct folders',()=>{
 const a=snap([item('Video','1:7',100),item('Eski','1:8',250),item('Sabit','1:9',7)]);
 const b=snap([item('Sabit','1:9',7),item('Eski','1:8',50),item('Video','1:7',900)]);
 const result=compare(a,b);
 assert.deepEqual(result.rows.map(r=>[r.name,r.delta]),[['Video',String(800n*M)],['Eski',String(-200n*M)],['Sabit','0']]);
 assert.equal(formatDelta(result.rows[0].delta),'+800 MiB');assert.equal(formatDelta(result.rows[1].delta),'−200 MiB');assert.equal(formatDelta('0'),'0 B');
});
test('unknown never becomes loss; vanished name not re-exposed',()=>{
 const a=snap([item('A','1:1',100),item('B','1:2',100),item('Hidden','1:3',100)]);
 const b=snap([item('A','1:1',null),item('B','1:4',1),item('C','1:6',10)]);
 const v=compare(a,b);assert.equal(v.missing,1);assert.deepEqual(v.rows.map(r=>r.delta),[null,null,null]);
 assert.equal(JSON.stringify(v).includes('Hidden'),false);assert.equal(compare(a,snap(b.rows,'2:5')).kind,'changed-root');
});
test('rows retain exact byte precision beyond Number safe integers',()=>{
 const row={name:'dosyalar',identity:'2:7',bytes:'9007199254740992'};
 assert.equal(compare(snap([row]),snap([{...row,bytes:'9007199254740993'}])).rows[0].delta,'1');
});
test('invalid or duplicate identities by name must not produce a baseline',()=>{
 assert.equal(parseBaseline('not-json'),null);
 assert.equal(parseBaseline(JSON.stringify(snap([item('A','1:1',1),item('A','1:2',1)]))),null);
 assert.equal(parseBaseline(JSON.stringify(snap([{name:'A',identity:'1:2',bytes:-1}]))),null);
 assert.equal(parseBaseline(JSON.stringify(snap([])))?.version,1);
});

test('directory generation and exclusion revision must agree across time',()=>{
 const old=snap([{name:'A',identity:'1:2:34',bytes:'15'}],'1:5:999');
 const current=snap([{name:'A',identity:'1:2:45',bytes:'1'}],'1:5:999');
 assert.ok(parseBaseline(JSON.stringify(old)));
 assert.equal(compare(old,current).rows[0].delta,null);
 assert.equal(compare({...old,scopeHash:'old'},{...current,scopeHash:'new'}).kind,'changed-scope');
});
