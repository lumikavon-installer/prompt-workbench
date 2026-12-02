// Private final UI regression RPC supplement; synthetic in-memory only.
(() => {
 const original = window.__TAURI_INTERNALS__.invoke;
 const q = window.__FINAL_QA__ = {fail:'',calls:[],running:true};
 const p = window.__UI_FIXTURE__.prompts[0];
 const versions=Array.from({length:51},(_,i)=>({id:'final-v'+(51-i),revision:51-i,created_at:'2026-10-17T00:00:00Z'}));
 const runs=Array.from({length:51},(_,i)=>({id:'final-r'+i,mode:'local',prompt_revision:1,created_at:'2026-10-17T00:00:00Z'}));
 window.__TAURI_INTERNALS__.invoke=async(command,args={})=>{
  if(command==='rpc') {
   const m=args.method, a=args.params||{}; q.calls.push({method:m,params:a});
   if(q.fail===m) throw new Error('FINAL_UI_ONLY_'+m+'_FAILED');
   if(m==='versions.list'||m==='debug.list'){const rows=m==='versions.list'?versions:runs; return {items:rows.slice(a.offset||0,(a.offset||0)+50),total:51};}
   if(m==='versions.get') return {...versions.find(v=>v.id===a.version_id),snapshot:{...p,body:'最终回归历史正文'}};
   if(m==='debug.get') return {...runs.find(r=>r.id===a.id),rendered:'最终回归调试正文'};
   if(m==='socket.start'||m==='socket.stop'){await new Promise(r=>setTimeout(r,160));q.running=m==='socket.start';return {running:q.running};}
   if(m==='socket.status') return {running:q.running,path:'fixture-only/final.sock'};
   if(m==='system.info') return {version:'final-UI-only',dataDirectory:'fixture-only/final',socket:'fixture-only/final.sock'};
  }
  return original(command,args);
 };
 return {installed:true};
})();
