---
name: Rhylfryn Baenrret
type: character
subtype: pc
status: active
player: newly seated
description: An elf cleric newly come to the table, called down into the dark by something that does not explain itself. The party has questions about the surname. So does he.
appearance: A tall elf with slate-blue skin, white hair swept up and back, golden eyes, and pale ritual markings across his face; chain shirt under a dark mantle, warhammer and holy symbol at his belt.
portrait: /img/rhylfryn.jpeg
ddbId: 168137599
race: "Elf"
class: "Cleric"
level: 2
background: "Sage"
alignment: "Neutral Good"

abilityScores:
  str: 11
  dex: 13
  con: 15
  int: 10
  wis: 17
  cha: 9

combat:
  ac: 16
  hp: 16
  maxHp: 16
  speed: 30
  initiative: 1
  proficiencyBonus: 2

savingThrows:
  wis: true
  cha: true

skills:
  - name: "Arcana"
    proficient: true
    bonus: 2
  - name: "History"
    proficient: true
    bonus: 2
  - name: "Insight"
    proficient: true
    bonus: 5
  - name: "Perception"
    proficient: true
    bonus: 5
  - name: "Religion"
    proficient: true
    bonus: 2

senses:
  passivePerception: 15

spellcasting:
  ability: wis
  spellSaveDC: 13
  spellAttackBonus: 5
  spellSlots:
    - level: 1
      total: 2
  cantrips:
    - "Chill Touch"
    - "Dancing Lights"
    - "Guidance"
    - "Light"
    - "Minor Illusion"
    - "Sacred Flame"
    - "Spare the Dying"
  preparedSpells:
    - "Bless"
    - "Command"
    - "Detect Magic"
    - "Guiding Bolt"
    - "Healing Word"
  knownSpells:
    - "Shield"

equipment:
  currency:
    gp: 31
  mundane:
    - name: "Shield"
      quantity: 1
    - name: "Chain Shirt"
      quantity: 1
    - name: "Mace"
      quantity: 1
    - name: "Warhammer"
      quantity: 1
    - name: "Backpack"
      quantity: 1
    - name: "Holy Symbol"
      quantity: 1
    - name: "Rations"
      quantity: 14
    - name: "Robe"
      quantity: 1
    - name: "Blanket"
      quantity: 1
    - name: "Tinderbox"
      quantity: 1
    - name: "Lamp"
      quantity: 1
    - name: "Holy Water"
      quantity: 1

attacks:
  - name: "Mace"
    bonus: 2
    damage: "1d6 bludgeoning"
    notes: "sap"
  - name: "Warhammer"
    bonus: 2
    damage: "1d8 bludgeoning"
    notes: "versatile, push"
  - name: "Spell attack"
    bonus: 5
    damage: "by spell"

languages:
  - "Common"
  - "Common Sign Language"
  - "Elvish"

armorProficiencies:
  - "Light Armor"
  - "Medium Armor"
  - "Shields"

weaponProficiencies:
  - "Simple Weapons"

toolProficiencies:
  - "Calligrapher's Supplies"

counters:
  - name: Channel Divinity
    max: 2
    recharge: short_one
  - name: Holy Water
    max: 1
    recharge: none

features:
  - name: "Core Cleric Traits"
    source: "Cleric"
  - name: "Spellcasting"
    source: "Cleric"
  - name: "Divine Order"
    source: "Cleric"
  - name: "Channel Divinity"
    source: "Cleric"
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
  - name: "Magic Initiate (Wizard)"
    source: "Feat"
  - name: "Sage Ability Score Improvements"
    source: "Feat"
  - name: "Dark Bargain"
    source: "Feat"
  - name: "Character Threads"
    source: "Feat"
  - name: "Runestones"
    source: "Feat"

tags:
  - party
  - the-afterdark
---

The newest member of the party. What god answers his prayers this far down, and why an elf of *that* family name walks toward the Afterdark instead of away from it — both remain to be seen.

What the sheet does say: he arrived wearing chain under a scholar's robe, carrying a warhammer he clearly knows how to use, and praying with **Light on his lips** — the first at-will light this party has ever had. The dark noticed.
