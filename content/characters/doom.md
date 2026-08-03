---
name: Doom McGloomface
type: character
subtype: pc
ddbId: 165387365
status: active
player: Otakuma
description: A drow who took an oath so that his brother wouldn't have to.
portrait: /img/doom.jpeg
egg: /audio/doom-and-gloom.mp3

race: "Elf"
class: "Paladin"
level: 2
background: "Soldier"
alignment: "Chaotic Good"

abilityScores:
  str: 17
  dex: 13
  con: 13
  int: 8
  wis: 10
  cha: 14

combat:
  ac: 18
  hp: 18
  maxHp: 18
  speed: 30
  initiative: 1
  proficiencyBonus: 2
  hitDice: "2d10"

savingThrows:
  wis: true
  cha: true

skills:
  - name: "Athletics"
    proficient: true
    bonus: 5
  - name: "Intimidation"
    proficient: true
    bonus: 4
  - name: "Medicine"
    proficient: true
    bonus: 2
  - name: "Perception"
    proficient: true
    bonus: 2
  - name: "Survival"
    proficient: true
    bonus: 2

senses:
  passivePerception: 12

spellcasting:
  ability: cha
  spellSaveDC: 12
  spellAttackBonus: 4
  spellSlots:
    - level: 1
      total: 2
      expended: 0
  cantrips:
    - "Dancing Lights"
    - "Guidance"
    - "Sacred Flame"
  preparedSpells:
    - "Divine Smite"
  knownSpells:
    - "Bless"

equipment:
  currency:
    gp: 78
  mundane:
    - name: "Shield"
      quantity: 1
    - name: "Chain Mail"
      quantity: 1
    - name: "Dagger"
      quantity: 1
    - name: "Longsword"
      quantity: 1
    - name: "Backpack"
      quantity: 1
    - name: "Holy Symbol"
      quantity: 1
    - name: "Dagger"
      quantity: 1
    - name: "Potion of Healing"
      quantity: 2
    - name: "Net"
      quantity: 0
    - name: "Rations"
      quantity: 5

relationships:
  - entity: gloomy
    type: brother

attacks:
  - name: "Dagger"
    bonus: 5
    damage: "1d4+3 piercing"
    notes: "finesse, light, thrown, nick"
  - name: "Longsword"
    bonus: 5
    damage: "1d8+3 slashing"
    notes: "versatile, sap"
  - name: "Spell attack"
    bonus: 4
    damage: "by spell"

languages:
  - "Common"
  - "Dwarvish"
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
  - "Bowls"

counters:
  - name: Lay on Hands
    max: 10
    recharge: long
  - name: Divine Smite
    max: 1
    recharge: long
  - name: Potion of Healing
    max: 2
    recharge: none

features:
  - name: "Core Paladin Traits"
    source: "Paladin"
  - name: "Lay On Hands"
    source: "Paladin"
  - name: "Spellcasting"
    source: "Paladin"
  - name: "Weapon Mastery"
    source: "Paladin"
  - name: "Fighting Style"
    source: "Paladin"
  - name: "Paladin’s Smite"
    source: "Paladin"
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
  - name: "Savage Attacker"
    source: "Feat"
  - name: "Soldier Ability Score Improvements"
    source: "Feat"
  - name: "Weapon Mastery"
    source: "Feat"
  - name: "Dark Bargain"
    source: "Feat"
tags:
  - party
  - the-afterdark
---

Doom carries the light in the family. Where his brother watches from the treeline, Doom walks first into the dark, oath on his lips and something heavier behind his eyes.

![Doom under the moon, shield bearing the crescent](/img/doom-moonlit.jpeg)

The sheet tells the shape of the oath: a **soldier** who came out of someone's army *chaotic* good — which is to say, a man who learned exactly which orders deserve following. Chain mail, a shield, and seventeen points of strength stand between the dark and his brother; Divine Smite waits behind the sword for anything that gets past the first warning. He and Gloomy share the family's dancing lights — and seventy-eight gold pieces, which makes him, somewhat against his aesthetic, the party's treasurer.

The oath is a heavy thing. It is not, however, a full-time thing.

![Doom off duty, journaling in the mushroom cave](/img/doom-chillin.jpeg)

*Imported from D&D Beyond — third of the party's sheets to be unsealed.*
