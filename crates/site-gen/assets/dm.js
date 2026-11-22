/* The DM board: every character, live, and you can set it on them. */
import { initAuth, isGm, getAll, enqueue, onServerState, onSyncStatus, poll, pendingCount } from '/js/livetable.js';

const CONDITIONS = ['Blinded','Charmed','Frightened','Grappled','Incapacitated','Invisible','Paralyzed','Poisoned','Prone','Restrained','Stunned','Unconscious'];
const grid = document.getElementById('grid');
const pip = document.getElementById('sync');
const local = {}; // slug -> latest state (optimistic + reconciled)
const glance = {}; // slug -> static reference json (AC, PP, speed)
fetch('/sheet-content/index.json').then(r=>r.json()).then(slugs=>
  slugs.forEach(sl=>fetch('/sheet-content/'+sl+'.json').then(r=>r.json()).then(g=>{glance[sl]=g;}).catch(()=>{}))
).catch(()=>{});
let feed = [];    // merged recent actions, newest first (server truth)

function actText(a){
  switch(a.kind){
    case 'damage': return 'took '+a.value+' damage';
    case 'heal': return 'healed '+a.value;
    case 'add_temp': return 'gained '+a.value+' temp HP';
    case 'toggle_slot': return 'toggled a spell slot';
    case 'short_rest': return 'took a short rest';
    case 'long_rest': return 'took a long rest';
    case 'death_success': return 'death save \u2713';
    case 'death_failure': return 'death save \u2717';
    case 'add_condition': return 'is now '+a.value;
    case 'remove_condition': return 'shed a condition';
    case 'set_concentration': return a.value ? 'is concentrating on '+a.value : 'dropped concentration';
    case 'revive': return 'was revived';
    case 'set_away': return a.value ? 'was set aside' : 'is back at the table';
    case 'roll': return 'rolled '+a.value.total+' ('+a.value.name+', '+a.value.detail+')';
    case 'toggle_slot_level': return 'toggled a level-'+a.value.level+' slot';
    case 'toggle_pact_slot': return 'toggled a pact slot';
    case 'spend_counter': return 'spent '+a.value.name+(a.value.n>1?' x'+a.value.n:'');
    case 'restore_counter': return 'regained '+a.value.name+(a.value.n>1?' x'+a.value.n:'');
    case 'set_slots': return 'redefined spell slots';
    case 'set_counters': return 'redefined counters';
    case 'set_vitals': return 'leveled up (max hp '+a.value.max_hp+')';
    case 'set_name': return 'is now called '+a.value;
    default: return a.kind;
  }
}
function ago(at){
  const s=Math.max(0,Math.floor(Date.now()/1000-at));
  return s<60?s+'s ago':s<3600?Math.floor(s/60)+'m ago':Math.floor(s/3600)+'h ago';
}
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
    ${glance[s.slug]?`<div class="gref">AC ${glance[s.slug].ac??'—'} · PP ${glance[s.slug].passive_perception??'—'} · ${glance[s.slug].speed??'—'}ft</div>`:''}
    <div class="hp-row"><span class="hp-num">${s.hp}</span><span class="hp-sep">/</span><span class="hp-max">${s.max_hp}</span>${s.temp_hp>0?'<span class="hp-temp">+'+s.temp_hp+'</span>':''}</div>
    <div class="bar"><div class="bar__fill" style="width:${f*100}%;background:${hpColor(f)}"></div></div>
    <div class="btn-row">
      <button class="btn btn--dmg" data-slug="${esc(s.slug)}" data-act="damage" data-v="5">−5</button>
      <button class="btn btn--dmg" data-slug="${esc(s.slug)}" data-act="damage" data-v="1">−1</button>
      <button class="btn btn--heal" data-slug="${esc(s.slug)}" data-act="heal" data-v="1">+1</button>
      <button class="btn btn--heal" data-slug="${esc(s.slug)}" data-act="heal" data-v="5">+5</button>
    </div>
    ${s.hp===0 && s.death_failures<3 && s.death_successes<3 ? `<div class="btn-row">
      <button class="btn btn--sm btn--heal" data-slug="${esc(s.slug)}" data-act="death_success">save \u2713</button>
      <button class="btn btn--sm btn--dmg" data-slug="${esc(s.slug)}" data-act="death_failure">save \u2717</button>
    </div>` : ''}
    <div class="chips">${conds}</div>
    <div class="btn-row btn-row--wrap">
      <select class="filter dm-cond" data-slug="${esc(s.slug)}"><option value="">+ condition…</option>${CONDITIONS.map(c=>'<option>'+c+'</option>').join('')}</select>
      <button class="btn btn--sm" data-slug="${esc(s.slug)}" data-act="long_rest">Long rest</button>
      <button class="btn btn--sm btn--heal" data-slug="${esc(s.slug)}" data-act="revive">Revive</button>
      <button class="btn btn--sm btn--quiet" data-slug="${esc(s.slug)}" data-act="set_away" data-v="1" title="Set aside: off the board and the screen until brought back">Set aside</button>
    </div>
  </div>`;
}

// Members set aside: a line, not a card, with the way back.
function asideLine(s){
  return `<span class="aside__who">${esc(s.name)} <button class="btn btn--sm btn--quiet" data-slug="${esc(s.slug)}" data-act="set_away" data-v="0">bring back</button></span>`;
}

function render(){
  const slugs = Object.keys(local).sort((a,b)=>local[a].name.localeCompare(local[b].name));
  const here = slugs.filter(s=>!local[s].away), aside = slugs.filter(s=>local[s].away);
  grid.innerHTML = (here.map(s=>card(local[s])).join('') || '<p class="note">No characters seeded yet.</p>')
    + (aside.length ? '<p class="aside">\u{1f3ee} Set aside: ' + aside.map(s=>asideLine(local[s])).join(' \u00b7 ') + '</p>' : '');
  const f = document.getElementById('feed');
  if(f) f.innerHTML = feed.length ? feed.map(e=>
    '<li class="feed__item"><strong>'+esc(e.name)+'</strong> '+esc(actText(e.action))
    +' <span class="feed__meta">'+(e.gm?'DM':esc((e.who||'').split('@')[0]))+' \u00b7 '+ago(e.at)+'</span></li>'
  ).join('') : '<li class="feed__item feed__item--empty">Quiet so far. It will not stay that way.</li>';
}

// Optimistic: apply a coarse local echo so the UI moves instantly; the server
// reconcile (onServerState) replaces it with the authoritative value.
function optimistic(slug, act, v){
  const s = local[slug]; if(!s) return;
  if(act==='damage') s.hp=Math.max(0,s.hp-(Math.max(0,v-s.temp_hp))), s.temp_hp=Math.max(0,s.temp_hp-v);
  else if(act==='heal') s.hp=Math.min(s.max_hp,s.hp+v);
  else if(act==='long_rest'){ s.hp=s.max_hp; s.temp_hp=0; s.conditions=[]; }
  else if(act==='revive') s.hp=Math.max(1,s.hp);
  else if(act==='set_away') s.away=!!v;
  else if(act==='death_success') s.death_successes=Math.min(3,s.death_successes+1);
  else if(act==='death_failure') s.death_failures=Math.min(3,s.death_failures+1);
  render();
}

function actionFor(act, v){
  if(act==='damage') return {kind:'damage',value:v};
  if(act==='heal') return {kind:'heal',value:v};
  if(act==='long_rest') return {kind:'long_rest'};
  if(act==='revive') return {kind:'revive'};
  if(act==='set_away') return {kind:'set_away',value:!!v};
  if(act==='death_success') return {kind:'death_success'};
  if(act==='death_failure') return {kind:'death_failure'};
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
  if(!isGm()){ document.querySelector('.page').innerHTML='<p class="note">The board is the DM’s chair. <a href="/table">Back to the table →</a></p>'; return; }
  const load=async()=>{
    const all=await getAll(); // [{state, log}]
    feed = all.flatMap(e=>e.log.map(l=>({...l, slug:e.state.slug, name:e.state.name})))
      .sort((a,b)=>b.at-a.at).slice(0,12);
    // Skip clobbering optimistic state while our own actions are still in flight.
    if(pendingCount()>0) return all;
    all.forEach(e=>{ local[e.state.slug]=e.state; });
    return all;
  };
  await load(); render();
  poll(load, ()=>render(), 2500, ()=>{ pip.textContent='○ reconnecting…'; pip.className='sync sync--offline'; });
})();
