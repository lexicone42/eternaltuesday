---
name: Gloomy McGloomface
type: character
subtype: pc
ddbId: 165387978
status: active
player: mzseal
description: A drow who watches from the dark so his brother doesn't have to look back.
egg: /audio/doom-and-gloom.mp3

race: "Elf"
class: "Ranger"
level: 4
background: "Criminal"
alignment: "Neutral Good"

abilityScores:
  str: 10
  dex: 18
  con: 14
  int: 8
  wis: 14
  cha: 12

combat:
  ac: 15
  hp: 36
  maxHp: 36
  speed: 30
  initiative: 4
  proficiencyBonus: 2

savingThrows:
  str: true
  dex: true

skills:
  - name: "Insight"
    proficient: true
    bonus: 4
  - name: "Investigation"
    proficient: true
    bonus: 1
  - name: "Perception"
    proficient: true
    expertise: true
    bonus: 6
  - name: "Sleight of Hand"
    proficient: true
    bonus: 6
  - name: "Stealth"
    proficient: true
    bonus: 6
  - name: "Survival"
    proficient: true
    bonus: 4

senses:
  passivePerception: 16

spellcasting:
  ability: wis
  spellSaveDC: 12
  spellAttackBonus: 4
  spellSlots:
    - level: 1
      total: 3
      expended: 0
  cantrips:
    - "Dancing Lights"
  preparedSpells:
    - "Disguise Self"
    - "Hunter's Mark"
  knownSpells:
    - "Faerie Fire"

equipment:
  mundane:
    - name: "Studded Leather"
      quantity: 1
    - name: "Crossbow, Hand"
      quantity: 1
    - name: "Dagger"
      quantity: 1
    - name: "Dagger"
      quantity: 1
    - name: "Scimitar"
      quantity: 1
    - name: "Shortsword"
      quantity: 1
    - name: "Longbow"
      quantity: 1
    - name: "Backpack"
      quantity: 1
    - name: "Pouch"
      quantity: 1
    - name: "Pouch"
      quantity: 1
    - name: "Quiver"
      quantity: 1
    - name: "Thieves' Tools"
      quantity: 1
    - name: "Crossbow Bolt Case"
      quantity: 1
    - name: "Crossbow Bolt Case"
      quantity: 1
    - name: "Arrows"
      quantity: 20
    - name: "Sprig of Mistletoe"
      quantity: 1
    - name: "Crowbar"
      quantity: 1
    - name: "Traveler's Clothes"
      quantity: 1
    - name: "Healer's Kit"
      quantity: 1
    - name: "Oil"
      quantity: 2
    - name: "Rations"
      quantity: 10
    - name: "Rope"
      quantity: 1
    - name: "Bedroll"
      quantity: 1
    - name: "Tinderbox"
      quantity: 1
    - name: "Torch"
      quantity: 10
    - name: "Waterskin"
      quantity: 1
    - name: "Bolts"
      quantity: 20
    - name: "Bolts"
      quantity: 20

relationships:
  - entity: doom
    type: brother

attacks:
  - name: "Crossbow, Hand"
    bonus: 6
    damage: "1d6+4 piercing"
    notes: "ammunition, range, light, loading, vex"
  - name: "Dagger"
    bonus: 6
    damage: "1d4+4 piercing"
    notes: "finesse, light, thrown, nick"
  - name: "Scimitar"
    bonus: 6
    damage: "1d6+4 slashing"
    notes: "finesse, light, nick"
  - name: "Shortsword"
    bonus: 6
    damage: "1d6+4 piercing"
    notes: "finesse, light, vex"
  - name: "Longbow"
    bonus: 6
    damage: "1d8+4 piercing"
    notes: "ammunition, heavy, range, two-handed, slow"
  - name: "Spell attack"
    bonus: 4
    damage: "by spell"

languages:
  - "Common"
  - "Druidic"
  - "Elvish"
  - "Gnomish"
  - "Undercommon"

armorProficiencies:
  - "Light Armor"
  - "Medium Armor"
  - "Shields"

weaponProficiencies:
  - "Martial Weapons"
  - "Simple Weapons"

toolProficiencies:
  - "Thieves' Tools"

counters:
  - name: Favored Enemy
    max: 2
    recharge: long
  - name: Dreadful Strike
    max: 2
    recharge: long
  - name: Faerie Fire
    max: 1
    recharge: long

features:
  - name: "Core Ranger Traits"
    source: "Ranger"
  - name: "Spellcasting"
    source: "Ranger"
  - name: "Favored Enemy"
    source: "Ranger"
  - name: "Weapon Mastery"
    source: "Ranger"
  - name: "Deft Explorer"
    source: "Ranger"
  - name: "Fighting Style"
    source: "Ranger"
  - name: "Darkvision"
    source: "Elf"
  - name: "Elven Lineage"
    source: "Elf"
  - name: "Fey Ancestry"
    source: "Elf"
  - name: "Keen Senses"
    source: "Elf"
  - name: "Trance"
    source: "Elf"
  - name: "Elven Lineage Spells"
    source: "Elf"
  - name: "Alert"
    source: "Feat"
  - name: "Criminal Ability Score Improvements"
    source: "Feat"
  - name: "Weapon Mastery"
    source: "Feat"
  - name: "Dark Bargain"
    source: "Feat"
  - name: "Archery"
    source: "Feat"
  - name: "Dread Ambusher"
    source: "Ranger"
  - name: "Gloom Stalker Spells"
    source: "Ranger"
  - name: "Umbral Sight"
    source: "Ranger"
  - name: "Ranger Subclass"
    source: "Ranger"
  - name: "Crossbow Expert"
    source: "Feat"

subclass: "Gloom Stalker"
tags:
  - party
  - the-afterdark
---

Gloomy keeps to the edges — the treeline, the rooftop, the moment before the ambush. He and Doom share a name, and something older than a name.

The sheet fills in what the treeline hid: a criminal's past, a thief's tools, a crowbar he has clearly used, and exactly one gold piece to his name. Whatever he did before the oath-taking brother came along, he watched his way through it — nothing gets past those eyes (or the darkvision behind them), and the dancing lights are the family birthright.

He keeps a sprig of mistletoe in his pouch. He does not explain it.

*Imported from D&D Beyond — second of the party's sheets to be unsealed.*
