#!/usr/bin/env node
/**
 * import-ddb.mjs — pull a D&D Beyond character into an Afterdark character stub.
 *
 * D&D Beyond exposes a public JSON API for a character ONLY when its owner has
 * set sharing to Public (sheet → gear → Character Privacy → Public). Otherwise
 * the endpoint returns 403 and this script tells you so.
 *
 * Usage:
 *   node scripts/import-ddb.mjs <id-or-url>            # print markdown to stdout
 *   node scripts/import-ddb.mjs <id-or-url> --write    # write src/content/characters/<slug>.md
 *   node scripts/import-ddb.mjs <id-or-url> --slug bob # force the slug/filename
 *   node scripts/import-ddb.mjs --file resp.json       # map a saved API response (offline)
 *
 * Honest about derivations: HP uses the standard formula; AC is best-effort and
 * flagged "verify"; spell slots are left as a TODO (multiclass rules are fiddly).
 * Zero dependencies — Node 18+ (global fetch). No packages added to the repo.
 */

import { writeFile } from 'node:fs/promises';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const API = (id) => `https://character-service.dndbeyond.com/character/v5/character/${id}`;

const STAT = { 1: 'str', 2: 'dex', 3: 'con', 4: 'int', 5: 'wis', 6: 'cha' };
const STAT_FULL = { strength: 'str', dexterity: 'dex', constitution: 'con', intelligence: 'int', wisdom: 'wis', charisma: 'cha' };
const CASTER_ABILITY = { wizard: 'int', cleric: 'wis', druid: 'wis', ranger: 'wis', paladin: 'cha', warlock: 'cha', sorcerer: 'cha', bard: 'cha', artificer: 'int' };
const ALIGN = { 1: 'Lawful Good', 2: 'Neutral Good', 3: 'Chaotic Good', 4: 'Lawful Neutral', 5: 'True Neutral', 6: 'Chaotic Neutral', 7: 'Lawful Evil', 8: 'Neutral Evil', 9: 'Chaotic Evil' };
const SKILLS = {
  acrobatics: ['Acrobatics', 'dex'], 'animal-handling': ['Animal Handling', 'wis'], arcana: ['Arcana', 'int'],
  athletics: ['Athletics', 'str'], deception: ['Deception', 'cha'], history: ['History', 'int'],
  insight: ['Insight', 'wis'], intimidation: ['Intimidation', 'cha'], investigation: ['Investigation', 'int'],
  medicine: ['Medicine', 'wis'], nature: ['Nature', 'int'], perception: ['Perception', 'wis'],
  performance: ['Performance', 'cha'], persuasion: ['Persuasion', 'cha'], religion: ['Religion', 'int'],
  'sleight-of-hand': ['Sleight of Hand', 'dex'], stealth: ['Stealth', 'dex'], survival: ['Survival', 'wis'],
};

const mod = (score) => Math.floor((score - 10) / 2);
const slugify = (s) => String(s).toLowerCase().trim().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
const parseId = (arg) => {
  const m = String(arg).match(/(\d{4,})/);
  return m ? m[1] : null;
};

function allModifiers(d) {
  const m = d.modifiers || {};
  return ['race', 'class', 'background', 'item', 'feat', 'condition'].flatMap((k) => m[k] || []);
}

function abilityScores(d) {
  const base = {};
  for (const s of d.stats || []) base[STAT[s.id]] = s.value ?? 10;
  for (const s of d.overrideStats || []) if (s.value != null) base[STAT[s.id]] = s.value;
  const bonus = {};
  for (const s of d.bonusStats || []) if (s.value != null) bonus[STAT[s.id]] = (bonus[STAT[s.id]] || 0) + s.value;
  for (const m of allModifiers(d)) {
    if (m.type === 'bonus' && typeof m.subType === 'string' && m.subType.endsWith('-score')) {
      const key = STAT_FULL[m.subType.replace('-score', '')];
      if (key) bonus[key] = (bonus[key] || 0) + (m.value || 0);
    }
  }
  const out = {};
  for (const k of ['str', 'dex', 'con', 'int', 'wis', 'cha']) out[k] = (base[k] ?? 10) + (bonus[k] || 0);
  return out;
}

function savingThrows(d) {
  const saves = {};
  for (const m of allModifiers(d)) {
    if (m.type === 'proficiency' && typeof m.subType === 'string' && m.subType.endsWith('-saving-throws')) {
      const key = STAT_FULL[m.subType.replace('-saving-throws', '')];
      if (key) saves[key] = true;
    }
  }
  return saves;
}

function skills(d, scores, pb) {
  const found = {}; // slug -> { prof, expertise }
  for (const m of allModifiers(d)) {
    if (!SKILLS[m.subType]) continue;
    if (m.type === 'proficiency') found[m.subType] = { ...(found[m.subType] || {}), prof: true };
    if (m.type === 'expertise') found[m.subType] = { ...(found[m.subType] || {}), expertise: true };
  }
  return Object.entries(found).map(([slug, f]) => {
    const [name, ability] = SKILLS[slug];
    const bonus = mod(scores[ability]) + pb * (f.expertise ? 2 : 1);
    return { name, proficient: true, expertise: !!f.expertise, bonus };
  }).sort((a, b) => a.name.localeCompare(b.name));
}

function armorClass(d, scores) {
  const dex = mod(scores.dex);
  let base = 10 + dex;
  let shield = 0;
  for (const it of d.inventory || []) {
    if (!it.equipped) continue;
    const def = it.definition || {};
    if (def.filterType !== 'Armor' && !def.armorTypeId) continue;
    const ac = def.armorClass || 0;
    const t = def.armorTypeId; // 1 light, 2 medium, 3 heavy, 4 shield
    if (t === 4) { shield += ac || 2; continue; }
    if (t === 1) base = ac + dex;
    else if (t === 2) base = ac + Math.min(dex, 2);
    else if (t === 3) base = ac;
  }
  let ac = base + shield;
  for (const m of allModifiers(d)) if (m.type === 'bonus' && m.subType === 'armor-class') ac += (m.value || 0);
  return ac;
}

function spellEntries(d) {
  const out = [];
  for (const cs of d.classSpells || []) for (const s of cs.spells || []) out.push(s);
  const sp = d.spells || {};
  for (const k of ['race', 'class', 'background', 'item', 'feat']) for (const s of sp[k] || []) out.push(s);
  // Dedup by name, keeping the "most prepared" variant.
  const byName = new Map();
  for (const s of out) {
    const name = s.definition?.name;
    if (!name) continue;
    const prepared = !!(s.prepared || s.alwaysPrepared);
    const prev = byName.get(name);
    if (!prev || (prepared && !prev.prepared)) byName.set(name, { name, level: s.definition.level ?? 0, prepared });
  }
  return [...byName.values()];
}

function map(d) {
  const scores = abilityScores(d);
  const totalLevel = (d.classes || []).reduce((a, c) => a + (c.level || 0), 0) || 1;
  const pb = 2 + Math.floor((totalLevel - 1) / 4);
  const conMod = mod(scores.con);

  const classes = (d.classes || []).map((c) => ({
    name: c.definition?.name,
    subclass: c.subclassDefinition?.name,
    level: c.level,
    starting: !!c.isStartingClass,
  }));
  const primary = classes.find((c) => c.starting) || classes.slice().sort((a, b) => b.level - a.level)[0] || {};

  const maxHp = d.overrideHitPoints != null
    ? d.overrideHitPoints
    : (d.baseHitPoints || 0) + conMod * totalLevel + (d.bonusHitPoints || 0);

  const sk = skills(d, scores, pb);
  const perception = sk.find((s) => s.name === 'Perception');
  const passivePerception = 10 + (perception ? perception.bonus : mod(scores.wis));

  // Spellcasting ability from the first class DDB recognises as a caster.
  const casterClass = classes.map((c) => c.name?.toLowerCase()).find((n) => CASTER_ABILITY[n]);
  const spellAbility = casterClass ? CASTER_ABILITY[casterClass] : null;
  const spells = spellEntries(d);

  return {
    name: d.name || 'Unnamed',
    race: d.race?.fullName || d.race?.baseRaceName || d.race?.baseName || '',
    class: primary.name || '',
    subclass: primary.subclass || '',
    level: totalLevel,
    multiclass: classes.length > 1 ? classes.map((c) => `${c.name}${c.subclass ? ` (${c.subclass})` : ''} ${c.level}`).join(', ') : '',
    background: d.background?.definition?.name || (d.background?.hasCustomBackground ? d.background?.customBackground?.name : '') || '',
    alignment: ALIGN[d.alignmentId] || '',
    scores,
    combat: {
      ac: armorClass(d, scores),
      hp: maxHp,
      maxHp,
      speed: d.race?.weightSpeeds?.normal?.walk || 30,
      initiative: mod(scores.dex),
      proficiencyBonus: pb,
    },
    saves: savingThrows(d),
    skills: sk,
    passivePerception,
    spellAbility,
    spellSaveDC: spellAbility ? 8 + pb + mod(scores[spellAbility]) : null,
    spellAttackBonus: spellAbility ? pb + mod(scores[spellAbility]) : null,
    cantrips: spells.filter((s) => s.level === 0).map((s) => s.name).sort(),
    prepared: spells.filter((s) => s.level > 0 && s.prepared).map((s) => s.name).sort(),
    known: spells.filter((s) => s.level > 0 && !s.prepared).map((s) => s.name).sort(),
    currency: d.currencies || {},
    inventory: (d.inventory || []).map((it) => ({ name: it.definition?.name, quantity: it.quantity || 1 })).filter((i) => i.name),
    avatarUrl: d.decorations?.avatarUrl || '',
  };
}

// ---- YAML emit (targeted; no dependency) ----
const q = (s) => `"${String(s).replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`;
const yList = (key, arr, indent = '') => arr.length ? `${indent}${key}:\n${arr.map((v) => `${indent}  - ${q(v)}`).join('\n')}\n` : '';

function toMarkdown(c) {
  let f = '---\n';
  f += `name: ${q(c.name)}\n`;
  f += 'type: character\nsubtype: pc\nstatus: active\n';
  f += 'player: ""            # TODO: fill in\n';
  if (c.avatarUrl) f += `# portrait avatar on DDB: ${c.avatarUrl}\n#   download it into apps/afterdark/public/img/ and set:  portrait: /img/<file>\n`;
  if (c.race) f += `race: ${q(c.race)}\n`;
  if (c.class) f += `class: ${q(c.class)}\n`;
  if (c.subclass) f += `subclass: ${q(c.subclass)}\n`;
  f += `level: ${c.level}\n`;
  if (c.multiclass) f += `# multiclass: ${c.multiclass}\n`;
  if (c.background) f += `background: ${q(c.background)}\n`;
  if (c.alignment) f += `alignment: ${q(c.alignment)}\n`;

  f += '\nabilityScores:\n';
  for (const k of ['str', 'dex', 'con', 'int', 'wis', 'cha']) f += `  ${k}: ${c.scores[k]}\n`;

  f += '\ncombat:\n';
  f += `  ac: ${c.combat.ac}          # derived from DDB — VERIFY against the sheet\n`;
  f += `  hp: ${c.combat.hp}\n  maxHp: ${c.combat.maxHp}\n`;
  f += `  speed: ${c.combat.speed}\n  initiative: ${c.combat.initiative}\n  proficiencyBonus: ${c.combat.proficiencyBonus}\n`;

  const trueSaves = Object.keys(c.saves);
  if (trueSaves.length) {
    f += '\nsavingThrows:\n';
    for (const k of trueSaves) f += `  ${k}: true\n`;
  }

  if (c.skills.length) {
    f += '\nskills:\n';
    for (const s of c.skills) {
      f += `  - name: ${q(s.name)}\n    proficient: true\n`;
      if (s.expertise) f += '    expertise: true\n';
      f += `    bonus: ${s.bonus}\n`;
    }
  }

  f += `\nsenses:\n  passivePerception: ${c.passivePerception}\n`;

  if (c.spellAbility) {
    f += '\nspellcasting:\n';
    f += `  ability: ${c.spellAbility}\n`;
    f += `  spellSaveDC: ${c.spellSaveDC}\n  spellAttackBonus: ${c.spellAttackBonus}\n`;
    f += '  # spellSlots: TODO — add by hand (multiclass-aware; not derived)\n';
    f += yList('cantrips', c.cantrips, '  ');
    f += yList('preparedSpells', c.prepared, '  ');
    f += yList('knownSpells', c.known, '  ');
  }

  const cur = c.currency;
  const hasCur = ['pp', 'gp', 'ep', 'sp', 'cp'].some((k) => cur[k]);
  if (hasCur || c.inventory.length) {
    f += '\nequipment:\n';
    if (hasCur) {
      f += '  currency:\n';
      for (const k of ['pp', 'gp', 'ep', 'sp', 'cp']) if (cur[k]) f += `    ${k}: ${cur[k]}\n`;
    }
    if (c.inventory.length) {
      f += '  mundane:\n';
      for (const it of c.inventory) f += `    - name: ${q(it.name)}\n      quantity: ${it.quantity}\n`;
    }
  }

  f += '\ntags:\n  - party\n  - the-afterdark\n';
  f += '---\n\n';
  f += `${c.name} — imported from D&D Beyond. Verify the AC and add spell slots, then write their story here.\n\n`;
  f += '*Their tale will be told as the campaign unfolds.*\n';
  return f;
}

// ---- main ----
async function main() {
  const args = process.argv.slice(2);
  const flag = (name) => args.includes(name);
  const opt = (name) => { const i = args.indexOf(name); return i >= 0 ? args[i + 1] : null; };
  const write = flag('--write');
  const filePath = opt('--file');
  const forcedSlug = opt('--slug');
  const positional = args.find((a) => !a.startsWith('--') && a !== forcedSlug && a !== filePath);

  let data;
  if (filePath) {
    const raw = JSON.parse(await readFile(filePath, 'utf8'));
    data = raw.data || raw;
  } else {
    const id = parseId(positional);
    if (!id) {
      console.error('Usage: node scripts/import-ddb.mjs <id-or-url> [--write] [--slug s] | --file resp.json');
      process.exit(2);
    }
    const res = await fetch(API(id), { headers: { 'User-Agent': 'Mozilla/5.0', Accept: 'application/json' } });
    const body = await res.json().catch(() => ({}));
    if (!res.ok || body.success === false) {
      console.error(`\n✗ D&D Beyond returned ${res.status} for character ${id}.`);
      console.error('  The character is almost certainly private. Ask the player to open the');
      console.error('  sheet → ⚙ gear → Character Privacy → Public, then re-run.\n');
      process.exit(1);
    }
    data = body.data || body;
  }

  const c = map(data);
  const md = toMarkdown(c);
  const slug = forcedSlug || slugify(c.name);

  if (write) {
    const here = dirname(fileURLToPath(import.meta.url));
    const dest = join(here, '..', 'src', 'content', 'characters', `${slug}.md`);
    await writeFile(dest, md, 'utf8');
    console.error(`✓ Wrote ${dest}`);
    console.error('  Review AC (derived), add spell slots, set player, and download the portrait.');
  } else {
    process.stdout.write(md);
    console.error(`\n(slug: ${slug} — pass --write to save to src/content/characters/${slug}.md)`);
  }
}

main().catch((e) => { console.error(e); process.exit(1); });
