// UI-only browser fixture. Never imported by the application or used for native acceptance.
// All data and model-test responses are synthetic; no network or disk persistence.
(() => {
  let sequence = 100;
  const callbacks = new Map();
  const listeners = new Map();
  const calls = [];
  const preferences = {locale:'zh-CN',globalShortcut:'Alt+Shift+P',autoStart:false,silentStart:false,imageModel:'fixture-image',timeoutMs:60000,maxRetries:1,trayAvailable:true,effectiveShortcut:'shift+alt+KeyP',autoStartEnabled:false};
  const provider = {baseUrl:'https://fixture.example/v1',model:'fixture-text',imageModel:'fixture-image',timeoutMs:60000,maxRetries:1,configured:true,hasApiKey:true};
  const categories = ['写作', '产品'];
  const prompts = [
    {id:'fixture-one',title:'产品评审提示词',body:'请评审 {{主题}}',description:'仅供界面自动化验证的样例',category:'产品',scene:'text',tags:['评审'],favorite:false,archived:false,revision:1,created_at:'2026-10-17T00:00:00Z',updated_at:'2026-10-17T00:00:00Z'},
    {id:'fixture-two',title:'写作提纲',body:'为 {{主题}} 生成写作提纲',description:'右键操作应作用于这一项',category:'写作',scene:'text',tags:['写作'],favorite:true,archived:false,revision:1,created_at:'2026-10-17T00:00:00Z',updated_at:'2026-10-17T00:00:00Z'},
  ];
  function emit(event, payload) {
    for (const listener of listeners.values()) if (listener.event === event) callbacks.get(listener.handler)?.({event,payload,id:listener.id});
  }
  async function rpc(method, p = {}) {
    calls.push({method,params:{...p,...(p.apiKey ? {apiKey:'[FIXTURE KEY REDACTED]'} : {})}});
    if (method === 'settings.get' || method === 'desktop.get') return {...preferences};
    if (method === 'desktop.set') { Object.assign(preferences,p); emit('preferences-changed',{...preferences}); return {...preferences}; }
    if (method === 'provider.get') return {...provider};
    if (method === 'provider.set') { Object.assign(provider,p); delete provider.apiKey; return {...provider}; }
    if (method === 'provider.test') { if(p.consent !== true) throw new Error('CONSENT_REQUIRED'); return {ok:true,model:p.model,elapsedMs:12}; }
    if (method === 'categories.list') return {items:[...categories]};
    if (method === 'categories.create') { categories.push(p.name); return {name:p.name}; }
    if (method === 'categories.rename') { const i=categories.indexOf(p.name); if(i>=0) categories[i]=p.new_name; for(const item of prompts) if(item.category===p.name) {item.category=p.new_name;item.revision++;} return {name:p.new_name}; }
    if (method === 'categories.delete') { const i=categories.indexOf(p.name);if(i>=0)categories.splice(i,1);for(const item of prompts)if(item.category===p.name){item.category='';item.revision++;}return {deleted:true}; }
    if (method === 'prompts.list') {
      const items=prompts.filter(x => x.archived === !!p.archived && (!p.category || x.category===p.category) && (!p.favorite || x.favorite) && (!p.scene || x.scene===p.scene) && (!p.query || (x.title+x.body).includes(p.query)));
      return {items:items.slice(p.offset||0,(p.offset||0)+(p.limit||50)).map(x=>({...x})),total:items.length};
    }
    if (method === 'prompts.create') {const item={...prompts[0],...p,id:'fixture-'+(++sequence),revision:1};prompts.push(item);return {...item};}
    if (method.startsWith('prompts.')) {
      const i=prompts.findIndex(x=>x.id===p.id); if(i<0)throw new Error('NOT_FOUND'); const item=prompts[i];
      if(method==='prompts.get'||method==='prompts.touch')return {...item};
      if(method==='prompts.duplicate'){const copy={...item,id:'fixture-'+(++sequence),title:item.title+' (copy)',revision:1};prompts.push(copy);return {...copy};}
      if(p.revision!==item.revision)throw new Error('CONFLICT');
      if(method==='prompts.delete'){prompts.splice(i,1);return {deleted:true};}
      if(method==='prompts.update')Object.assign(item,p);
      if(method==='prompts.archive')item.archived=true;
      if(method==='prompts.restore')item.archived=false;
      item.revision++;return {...item};
    }
    if(method==='versions.list'||method==='debug.list')return {items:[],total:0};
    if(method==='socket.status')return {running:true,path:'fixture-only/prompt.sock'};
    if(method==='system.info')return {version:1,dataDirectory:'fixture-only',socket:'fixture-only/prompt.sock'};
    return {};
  }
  window.__TAURI_INTERNALS__ = {
    metadata:{currentWindow:{label:'main'},currentWebview:{label:'main'}},
    transformCallback(callback,once=false){const id=++sequence;callbacks.set(id,once?(data)=>{callbacks.delete(id);callback(data);}:callback);return id;},
    unregisterCallback(id){callbacks.delete(id);},
    invoke:async (command,args={})=>{
      if(command==='rpc')return rpc(args.method,args.params);
      if(command==='plugin:event|listen'){const id=++sequence;listeners.set(id,{id,event:args.event,handler:args.handler});return id;}
      if(command==='plugin:event|unlisten'){listeners.delete(args.eventId);return;}
      if(command==='plugin:window|is_maximized')return false;
      return undefined;
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener(_event,id){listeners.delete(id);}};
  window.__UI_FIXTURE__={calls,prompts,categories,preferences,provider};
})();

// Category QA only: mirror current core validation/normalization and duplicate semantics.
(() => { const original = window.__TAURI_INTERNALS__.invoke; window.__TAURI_INTERNALS__.invoke = async (command, args = {}) => { if(command !== "rpc" || !["categories.create","categories.rename"].includes(args.method)) return original(command,args); const p = args.params || {}; const key = args.method === "categories.create" ? "name" : "new_name"; const name = p[key]; if(typeof name !== "string" || !name.trim()) { window.__UI_FIXTURE__.calls.push({method:args.method,params:p,fixtureError:"validation"}); throw new Error("validation: " + key + " cannot be empty"); } if(new TextEncoder().encode(name.trim()).length > 200) {window.__UI_FIXTURE__.calls.push({method:args.method,params:p,fixtureError:"validation"}); throw new Error("validation: Category too long");} const result = await original(command,{...args,params:{...p,[key]:name.trim()}}); const cats = window.__UI_FIXTURE__.categories; cats.splice(0,cats.length,...new Set(cats)); return result; }; })();
