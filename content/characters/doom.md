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
subclass: "Oath of Devotion"
level: 4
background: "Soldier"
alignment: "Chaotic Good"

abilityScores:
  str: 18
  dex: 13
  con: 13
  int: 8
  wis: 10
  cha: 14

combat:
  ac: 18
  hp: 32
  maxHp: 32
  speed: 30
  initiative: 1
  proficiencyBonus: 2
  hitDice: "4d10"

savingThrows:
  wis: true
  cha: true

skills:
  - name: "Athletics"
    proficient: true
    bonus: 6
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
      total: 3
      expended: 0
  cantrips:
    - "Dancing Lights"
  preparedSpells:
    - "Divine Smite"
    - "Protection from Evil and Good"
    - "Shield of Faith"
  knownSpells:
    - "Bless"
    - "Command"
    - "Detect Evil and Good"
    - "Faerie Fire"
    - "Wrathful Smite"

equipment:
  currency:
    gp: 78
  mundane:
    - name: "Silvered Longsword"
      quantity: 1
    - name: "Shield"
      quantity: 1
    - name: "Chain Mail"
      quantity: 1
    - name: "Dagger"
      quantity: 1
    - name: "Longsword"
      quantity: 1
    - name: "Javelin"
      quantity: 5
    - name: "Backpack"
      quantity: 1
    - name: "Holy Symbol"
      quantity: 1
    - name: "Potion of Healing"
      quantity: 1
    - name: "Dagger"
      quantity: 1
    - name: "Potion of Healing"
      quantity: 1
    - name: "Net"
      quantity: 0
    - name: "Rations"
      quantity: 5
    - name: "Holy Water"
      quantity: 1

relationships:
  - entity: gloomy
    type: brother

attacks:
  - name: "Silvered Longsword"
    bonus: 6
    damage: "1d8+4 slashing"
    notes: "versatile, sap"
  - name: "Dagger"
    bonus: 6
    damage: "1d4+4 piercing"
    notes: "finesse, light, thrown, nick"
  - name: "Longsword"
    bonus: 6
    damage: "1d8+4 slashing"
    notes: "versatile, sap"
  - name: "Javelin"
    bonus: 6
    damage: "1d6+4 piercing"
    notes: "thrown, slow"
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
    max: 20
    recharge: long
  - name: Channel Divinity
    max: 2
    recharge: short_one
  - name: Faerie Fire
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
  - name: "Oath of Devotion Spells"
    source: "Paladin"
  - name: "Sacred Weapon"
    source: "Paladin"
  - name: "Channel Divinity"
    source: "Paladin"
  - name: "Paladin Subclass"
    source: "Paladin"
  - name: "Interception"
    source: "Feat"
  - name: "Sentinel"
    source: "Feat"

tags:
  - party
  - the-afterdark
---

Doom carries the light in the family. Where his brother watches from the treeline, Doom walks first into the dark, oath on his lips and something heavier behind his eyes.

![Doom under the moon, shield bearing the crescent](/img/doom-moonlit.webp)

The sheet tells the shape of the oath: a **soldier** who came out of someone's army *chaotic* good — which is to say, a man who learned exactly which orders deserve following. Chain mail, a shield, and seventeen points of strength stand between the dark and his brother; Divine Smite waits behind the sword for anything that gets past the first warning. He and Gloomy share the family's dancing lights — and seventy-eight gold pieces, which makes him, somewhat against his aesthetic, the party's treasurer.

The oath is a heavy thing. It is not, however, a full-time thing.

![Doom off duty, journaling in the mushroom cave](/img/doom-chillin.webp)

*Imported from D&D Beyond — third of the party's sheets to be unsealed.*
