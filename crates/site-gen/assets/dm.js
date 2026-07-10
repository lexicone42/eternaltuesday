/* The DM board: every character, live, and you can set it on them. */
import { initAuth, isGm, getAll, enqueue, onServerState, onSyncStatus, poll, pendingCount } from '/js/livetable.js';

const CONDITIONS = ['Blinded','Charmed','Frightened','Grappled','Incapacitated','Invisible','Paralyzed','Poisoned','Prone','Restrained','Stunned','Unconscious'];
const grid = document.getElementById('grid');
const pip = document.getElementById('sync');
const local = {}; // slug -> latest state (optimistic + reconciled)

function esc(s){return String(s==null?'':s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));}
function hpColor(f){return f<=0.25?'var(--color-error)':f<=0.5?'var(--color-warning)':'var(--color-success)';}

function statusTag(s){
  if(s.death_failures>=3) return '<span class="rtag rtag--r">DEAD</span>';
  if(s.hp===0 && s.death_successes>=3) return '<span class="rtag">stable</span>';
  if(s.hp===0) return '<span class="rtag rtag--r">down '+s.death_successes+'✓/'+s.death_failures+'✗</span>';
  return '';
}

function card(s){
  const f = s.max_hp>0 ? Math.max(0,Math.min(1,s.hp/s.max_hp)) : 0;
  const conds = (s.conditions||[]).map((c,i)=>
    '<span class="chip">'+esc(c)+'<button class="chip__x" data-slug="'+esc(s.slug)+'" data-rm="'+i+'">×</button></span>').join('');
  return `<div class="dmcard" data-slug="${esc(s.slug)}">
    <div class="dmcard__head">
      <a class="dmcard__name" href="/characters/${esc(s.slug)}">${esc(s.name)}</a>
      <span class="dmcard__class">${esc(s.class_line)}</span>
      ${statusTag(s)}
    </div>
    <div class="hp-row"><span class="hp-num">${s.hp}</span><span class="hp-sep">/</span><span class="hp-max">${s.max_hp}</span>${s.temp_hp>0?'<span class="hp-temp">+'+s.temp_hp+'</span>':''}</div>
    <div class="bar"><div class="bar__fill" style="width:${f*100}%;background:${hpColor(f)}"></div></div>
    <div class="btn-row">
      <button class="btn btn--dmg" data-slug="${esc(s.slug)}" data-act="damage" data-v="5">−5</button>
      <button class="btn btn--dmg" data-slug="${esc(s.slug)}" data-act="damage" data-v="1">−1</button>
      <button class="btn btn--heal" data-slug="${esc(s.slug)}" data-act="heal" data-v="1">+1</button>
      <button class="btn btn--heal" data-slug="${esc(s.slug)}" data-act="heal" data-v="5">+5</button>
    </div>
    <div class="chips">${conds}</div>
    <div class="btn-row btn-row--wrap">
      <select class="filter dm-cond" data-slug="${esc(s.slug)}"><option value="">+ condition…</option>${CONDITIONS.map(c=>'<option>'+c+'</option>').join('')}</select>
      <button class="btn btn--sm" data-slug="${esc(s.slug)}" data-act="long_rest">Long rest</button>
      <button class="btn btn--sm btn--heal" data-slug="${esc(s.slug)}" data-act="revive">Revive</button>
    </div>
  </div>`;
}

function render(){
  const slugs = Object.keys(local).sort((a,b)=>local[a].name.localeCompare(local[b].name));
  grid.innerHTML = slugs.map(s=>card(local[s])).join('') || '<p class="note">No characters seeded yet.</p>';
}

// Optimistic: apply a coarse local echo so the UI moves instantly; the server
// reconcile (onServerState) replaces it with the authoritative value.
function optimistic(slug, act, v){
  const s = local[slug]; if(!s) return;
  if(act==='damage') s.hp=Math.max(0,s.hp-(Math.max(0,v-s.temp_hp))), s.temp_hp=Math.max(0,s.temp_hp-v);
  else if(act==='heal') s.hp=Math.min(s.max_hp,s.hp+v);
  else if(act==='long_rest'){ s.hp=s.max_hp; s.temp_hp=0; s.conditions=[]; }
  else if(act==='revive') s.hp=Math.max(1,s.hp);
  render();
}

function actionFor(act, v){
  if(act==='damage') return {kind:'damage',value:v};
  if(act==='heal') return {kind:'heal',value:v};
  if(act==='long_rest') return {kind:'long_rest'};
  if(act==='revive') return {kind:'revive'};
  return null;
}

grid.addEventListener('click', (e)=>{
  const b = e.target.closest('button'); if(!b) return;
  const slug = b.dataset.slug;
  if(b.dataset.rm!=null){ enqueue(slug,{kind:'remove_condition',value:+b.dataset.rm}); const s=local[slug]; s.conditions.splice(+b.dataset.rm,1); render(); return; }
  const act=b.dataset.act; if(!act) return;
  const v=b.dataset.v?+b.dataset.v:0;
  const a=actionFor(act,v); if(!a) return;
  enqueue(slug,a); optimistic(slug,act,v);
});
grid.addEventListener('change',(e)=>{
  const sel=e.target.closest('.dm-cond'); if(!sel||!sel.value) return;
  const slug=sel.dataset.slug, c=sel.value; sel.value='';
  enqueue(slug,{kind:'add_condition',value:c});
  const s=local[slug]; if(s && !s.conditions.some(x=>x.toLowerCase()===c.toLowerCase())){ s.conditions.push(c); render(); }
});

onServerState((slug,resp)=>{ local[slug]=resp.state; render(); });
onSyncStatus((st)=>{ pip.textContent = st==='online'?'● live':st==='syncing'?'○ syncing…':'○ offline (queued)'; pip.className='sync sync--'+st; });

(async ()=>{
  await initAuth();
  if(!isGm()){ document.querySelector('.page').innerHTML='<p class="note">The board is the DM\\'s chair. <a href="/table">Back to the table →</a></p>'; return; }
  const load=async()=>{
    const all=await getAll();
    // Skip clobbering optimistic state while our own actions are still in flight.
    if(pendingCount()>0) return all;
    all.forEach(s=>{ local[s.slug]=s; });
    return all;
  };
  await load(); render();
  poll(load, ()=>render(), 2500, ()=>{ pip.textContent='○ reconnecting…'; pip.className='sync sync--offline'; });
})();
