---
name: Hiram Hibernia Hellion
type: character
subtype: pc
status: active
player: kippenwolf
description: A halfling druid with three names and at least as many shapes.
appearance: A small halfling man with sandy-blond hair tied in a topknot, bushy sideburns, warm weathered features, and a serene half-smile; often playing a wooden flute; simple traveling robes, staff on his back.
portrait: /img/hiram.jpeg
egg: /audio/keep-it-mellow.mp3
ddbId: 165387981
race: "Halfling"
class: "Druid"
level: 4
background: "Sage"
alignment: "Chaotic Neutral"

abilityScores:
  str: 8
  dex: 13
  con: 11
  int: 15
  wis: 16
  cha: 12

combat:
  ac: 14
  hp: 23
  maxHp: 23
  speed: 30
  initiative: 1
  proficiencyBonus: 2

savingThrows:
  int: true
  wis: true

skills:
  - name: "Arcana"
    proficient: true
    bonus: 4
  - name: "History"
    proficient: true
    bonus: 4
  - name: "Nature"
    proficient: true
    bonus: 4
  - name: "Perception"
    proficient: true
    bonus: 5

senses:
  passivePerception: 15

spellcasting:
  ability: wis
  spellSaveDC: 13
  spellAttackBonus: 5
  spellSlots:
    - level: 1
      total: 4
    - level: 2
      total: 3
  cantrips:
    - "Elementalism"
    - "Fire Bolt"
    - "Shocking Grasp"
    - "True Strike"
  preparedSpells:
    - "Speak with Animals"
  knownSpells:
    - "Find Familiar"
    - "Magic Missile"
    - "Misty Step"
    - "Sleep"

equipment:
  currency:
    gp: 16
  mundane:
    - name: "Potion of Healing"
      quantity: 1
    - name: "Shield"
      quantity: 1
    - name: "Leather"
      quantity: 1
    - name: "Quarterstaff"
      quantity: 1
    - name: "Sickle"
      quantity: 1
    - name: "Crossbow, Light"
      quantity: 1
    - name: "Parchment"
      quantity: 8
    - name: "Backpack"
      quantity: 1
    - name: "Calligrapher's Supplies"
      quantity: 1
    - name: "Robe"
      quantity: 1
    - name: "Book"
      quantity: 1
    - name: "Herbalism Kit"
      quantity: 1
    - name: "Crossbow Bolt Case"
      quantity: 1
    - name: "Staff"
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

attacks:
  - name: "Quarterstaff"
    bonus: 1
    damage: "1d6-1 bludgeoning"
    notes: "versatile, topple"
  - name: "Sickle"
    bonus: 1
    damage: "1d4-1 slashing"
    notes: "light, nick"
  - name: "Crossbow, Light"
    bonus: 3
    damage: "1d8+1 piercing"
    notes: "ammunition, loading, range, two-handed, slow"
  - name: "Spell attack"
    bonus: 5
    damage: "by spell"

languages:
  - "Common"
  - "Druidic"
  - "Elvish"
  - "Halfling"

armorProficiencies:
  - "Light Armor"
  - "Shields"

weaponProficiencies:
  - "Martial Weapons"
  - "Simple Weapons"

toolProficiencies:
  - "Calligrapher's Supplies"
  - "Herbalism Kit"

counters:
  - name: Wild Shape
    max: 2
    recharge: short_one
  - name: Potion of Healing
    max: 1
    recharge: none

features:
  - name: "Core Druid Traits"
    source: "Druid"
  - name: "Spellcasting"
    source: "Druid"
  - name: "Druidic"
    source: "Druid"
  - name: "Primal Order"
    source: "Druid"
  - name: "Wild Shape"
    source: "Druid"
  - name: "Wild Companion"
    source: "Druid"
  - name: "Brave"
    source: "Halfling"
  - name: "Halfling Nimbleness"
    source: "Halfling"
  - name: "Luck"
    source: "Halfling"
  - name: "Naturally Stealthy"
    source: "Halfling"
  - name: "Magic Initiate (Wizard)"
    source: "Feat"
  - name: "Sage Ability Score Improvements"
    source: "Feat"
  - name: "Dark Bargain"
    source: "Feat"
  - name: "Circle of the Land Spells"
    source: "Druid"
  - name: "Land’s Aid"
    source: "Druid"
  - name: "Druid Subclass"
    source: "Druid"
  - name: "Martial Weapon Training"
    source: "Feat"

subclass: "Circle of the Land"

tags:
  - party
  - the-afterdark
---

Hiram is small, cheerful, and occasionally something with far too many teeth. The wild answers when he calls, though it does not always answer politely.

He carries a flute, ten torches, and a book he will not summarize. Of his three names, he answers most readily to the first, and the sage's robes have never quite covered the wolf in him.
