---
name: Sparkly McTwilight
type: character
subtype: pc
status: active
player: Creed4Now
description: A travel-worn drow cleric met at the shrine to Eilistraee in Shellthorn Hollow, drawn into the party's orbit just as the road turned downward. His sheet once read Rhylfryn Baenrret; he answers to Sparkly now, a name chosen to stand beside Doom and Gloomy.
appearance: A tall elf with slate-blue skin, white hair swept up and back, golden eyes, and pale ritual markings across his face; chain shirt under a dark mantle, warhammer and holy symbol at his belt.
portrait: /img/rhylfryn.jpeg
ddbId: 168137599
race: "Elf"
class: "Cleric"
level: 4
background: "Sage"
alignment: "Neutral Good"

abilityScores:
  str: 11
  dex: 13
  con: 15
  int: 10
  wis: 18
  cha: 9

combat:
  ac: 16
  hp: 24
  maxHp: 24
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
    bonus: 6
  - name: "Perception"
    proficient: true
    bonus: 6
  - name: "Religion"
    proficient: true
    bonus: 2

senses:
  passivePerception: 16

spellcasting:
  ability: wis
  spellSaveDC: 14
  spellAttackBonus: 6
  spellSlots:
    - level: 1
      total: 4
    - level: 2
      total: 3
  cantrips:
    - "Chill Touch"
    - "Dancing Lights"
    - "Guidance"
    - "Light"
    - "Mage Hand"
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
    - "Faerie Fire"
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
    bonus: 6
    damage: "by spell"

languages:
  - "Common"
  - "Common Sign Language"
  - "Elvish"

armorProficiencies:
  - "Heavy Armor"
  - "Light Armor"
  - "Medium Armor"
  - "Shields"

weaponProficiencies:
  - "Martial Weapons"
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
  - name: "Domain Spells"
    source: "Cleric"
  - name: "Bonus Proficiencies"
    source: "Cleric"
  - name: "Eyes of Night"
    source: "Cleric"
  - name: "Vigilant Blessing"
    source: "Cleric"
  - name: "Channel Divinity: Twilight Sanctuary"
    source: "Cleric"
  - name: "Cleric Subclass"
    source: "Cleric"
  - name: "Telekinetic"
    source: "Feat"

firstAppearance: session-ii

relationships:
  - entity: shellthorn-hollow
    type: met at the shrine of Eilistraee

subclass: "Twilight Domain (TCoE)"

tags:
  - party
  - the-afterdark
---

The shrine to Eilistraee in Shellthorn Hollow does not get many visitors. It had one: road-worn, quiet, drow. He joined the party's orbit at the exact moment their journey bent toward the Underdark — the kind of timing that is either providence or its opposite. In the Feydark, the difference matters.

His sheet once read **Rhylfryn Baenrret**, and the party had questions about the surname. He has since taken the name **Sparkly McTwilight**, which settles nothing about the surname and everything about whose side of the table he sits on: Doom and Gloomy McGloomface finally have a third.

What god answers his prayers this far down, and why a drow of *that* family walks toward the Afterdark instead of away from it — both remain to be seen.

What the sheet does say: he arrived wearing chain under a scholar's robe, carrying a warhammer he clearly knows how to use, and praying with **Light on his lips** — the first at-will light this party has ever had. The dark noticed.
