/* The Table Screen — a TV/laptop at the physical table. Read-only, big type.
 * Darkness banner + party HP + treasury strip + activity ticker, polling. */
import { initAuth, getAll, getDarkness, getTreasury, poll } from '/js/livetable.js';

const $ = (id) => document.getElementById(id);
const glance = {};
fetch('/sheet-content/index.json').then(r=>r.json()).then(slugs=>
  slugs.forEach(sl=>fetch('/sheet-content/'+sl+'.json').then(r=>r.json()).then(g=>{glance[sl]=g;}).catch(()=>{}))
).catch(()=>{});
function esc(s){return String(s==null?'':s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));}
function hpColor(f){return f<=0.25?'var(--color-error)':f<=0.5?'var(--color-warning)':'var(--color-success)';}
function fmtMin(m){return Math.floor(m/60)+'h '+String(m%60).padStart(2,'0')+'m';}
function ago(at){const s=Math.max(0,Math.floor(Date.now()/1000-at));return s<60?s+'s':s<3600?Math.floor(s/60)+'m':Math.floor(s/3600)+'h';}
function actText(a){
  switch(a.kind){
    case 'damage': return 'took '+a.value+' damage';
    case 'heal': return 'healed '+a.value;
    case 'add_temp': return 'gained '+a.value+' temp HP';
    case 'short_rest': return 'took a short rest';
    case 'long_rest': return 'took a long rest';
    case 'death_success': return 'death save ✓';
    case 'death_failure': return 'death save ✗';
    case 'add_condition': return 'is now '+a.value;
    case 'remove_condition': return 'shed a condition';
    case 'set_concentration': return a.value?'concentrates on '+a.value:'dropped concentration';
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
    default: return a.kind.replace(/_/g,' ');
  }
}

function renderDarkness(d){
  const s = d.state;
  const burning = s.burning||[];
  const level = burning.length;
  const mood = level===0?'dark':level===1?'dim':'lit';
  const names = burning.map(b=>b.kind==='DancingLights'?'✨ Dancing Lights':b.kind==='Lamp'?'\u{1f3ee} the lamp':'\u{1f525} a torch');
  const runway = s.torches*60 + s.oil*360 + burning.filter(b=>b.kind!=='DancingLights').reduce((a,b)=>a+b.remaining,0);
  $('darkness').dataset.mood = mood;
  // The TV's embers thin as the party's light runs out.
  window.__ambienceDensity = level === 0 ? 0.12 : level === 1 ? 0.5 : 1.0;
  $('dark-word').textContent = mood==='dark'?'DARKNESS':mood==='dim'?'DIM LIGHT':'LIT';
  $('dark-detail').textContent = level===0
    ? 'Nothing burns. Doom, Gloomy, and Rhylfryn can see. The other three cannot.'
    : names.join(' · ')+'  —  '+fmtMin(runway)+' of mundane light in reserve';
}

function renderParty(entries){
  $('party').innerHTML = entries.filter(e=>!e.state.away).map(e=>{
    const s=e.state;
    const f=s.max_hp>0?Math.max(0,Math.min(1,s.hp/s.max_hp)):0;
    const dead=s.death_failures>=3, down=s.hp===0;
    return `<div class="scard${down?' scard--down':''}">
      <div class="scard__name">${esc(s.name)}${glance[s.slug]?` <span class="scard__ref">AC ${glance[s.slug].ac??'—'} · PP ${glance[s.slug].passive_perception??'—'}</span>`:''}</div>
      <div class="scard__hp" style="color:${hpColor(f)}">${s.hp}<span class="scard__max">/${s.max_hp}</span>${s.temp_hp>0?`<span class="scard__temp">+${s.temp_hp}</span>`:''}</div>
      <div class="bar bar--big"><div class="bar__fill" style="width:${f*100}%;background:${hpColor(f)}"></div></div>
      <div class="scard__tags">${dead?'<span class="rtag rtag--r">DEAD</span>':down?`<span class="rtag rtag--r">DOWN ${s.death_successes}✓/${s.death_failures}✗</span>`:''}
        ${(s.conditions||[]).map(c=>'<span class="chip">'+esc(c)+'</span>').join('')}
        ${s.concentration?'<span class="chip chip--conc">◎ '+esc(s.concentration)+'</span>':''}</div>
    </div>`;
  }).join('');
}

function renderTreasury(t){
  const s=t.state;
  const coins=[['pp',s.pp],['gp',s.gp],['sp',s.sp],['cp',s.cp]].filter(([,v])=>v>0)
    .map(([k,v])=>`<strong>${v}</strong>${k}`).join(' ');
  const items=(s.items||[]).slice(-6).map(i=>esc(i.name)+(i.qty>1?' ×'+i.qty:'')).join(' · ');
  $('treasury').innerHTML = `\u{1fa99} ${coins||'<em>empty purse</em>'}${items?'&ensp;\u{1f9f3} '+items:''}`;
}

function renderFeed(entries){
  const feed = entries.flatMap(e=>(e.log||[]).map(l=>({...l,name:e.state.name})))
    .sort((a,b)=>b.at-a.at).slice(0,5);
  $('ticker').innerHTML = feed.map(l=>`<span class="tick"><strong>${esc(l.name)}</strong> ${esc(actText(l.action))} <em>${ago(l.at)}</em></span>`).join('');
}

(async()=>{
  await initAuth();
  const load = async()=>{
    const [entries, dark, treas] = await Promise.all([getAll(), getDarkness(), getTreasury()]);
    renderParty(entries); renderDarkness(dark); renderTreasury(treas); renderFeed(entries);
    return true;
  };
  await load();
  poll(load, ()=>{}, 3000, ()=>{ $('ticker').innerHTML='<span class="tick"><em>○ reconnecting…</em></span>'; });
})();
