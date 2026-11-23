---
name: Radek
type: character
subtype: pc
ddbId: 165387941
appearance: A man of about twenty-seven, tousled black hair, sharp tired eyes, clean-shaven; dark hooded robes with worn gold trim; carries a glowing red crackled orb.
status: active
player: bryan_e42
description: A hermit who came back down the mountain with a voice in his ear and a bargain already struck.
ambience: pact
portrait: /img/radek.webp
egg: /audio/brother-radek.mp3

race: "Human"
class: "Warlock"
subclass: "Great Old One Patron"
level: 4
background: "Hermit"
alignment: "True Neutral"

origin:
  species: Human
  background: Hermit
  size: medium

abilityScores:
  str: 8
  dex: 13
  con: 15
  int: 10
  wis: 12
  cha: 18

combat:
  ac: 12
  hp: 39
  maxHp: 39
  speed: 30
  initiative: 1
  proficiencyBonus: 2
  hitDice: "4d8"

savingThrows:
  wis: true
  cha: true

skills:
  - name: "Deception"
    proficient: true
    bonus: 6
  - name: "History"
    proficient: true
    bonus: 2
  - name: "Investigation"
    proficient: true
    bonus: 2
  - name: "Medicine"
    proficient: true
    bonus: 3
  - name: "Religion"
    proficient: true
    bonus: 2

senses:
  passivePerception: 11

languages:
  - "Common"
  - "Elvish"
  - "Netherese"

armorProficiencies:
  - "Light Armor"

weaponProficiencies:
  - "Simple Weapons"

toolProficiencies:
  - "Herbalism Kit"

attacks:
  - name: "Dagger"
    bonus: 3
    damage: "1d4+1 piercing"
    notes: "finesse, light, thrown, nick"
  - name: "Sickle"
    bonus: 1
    damage: "1d4-1 slashing"
    notes: "light, nick"
  - name: "Spell attack"
    bonus: 6
    damage: "by spell"

spellcasting:
  ability: cha
  spellSaveDC: 14
  spellAttackBonus: 6
  pactSlots:
    level: 2
    total: 2
    expended: 0
  cantrips:
    - "Chill Touch"
    - "Eldritch Blast"
    - "Mind Sliver"
  preparedSpells:
    - "Detect Thoughts"
    - "Dissonant Whispers"
    - "Phantasmal Force"
    - "Tasha's Hideous Laughter"
  knownSpells:
    - "Armor of Agathys"
    - "Cloud of Daggers"
    - "Find Familiar"
    - "Hellish Rebuke"
    - "Hex"
    - "Hold Person"
    - "Mage Armor"

counters:
  - name: Magical Cunning
    max: 1
    recharge: long

features:
  - name: Otherworldly Patron
    source: class
    level: 1
    description: Something answered from the dark, and Radek answered back. It is older than the dark, and it has noticed him.
  - name: Pact Magic
    source: class
    level: 1
    description: Two 2nd-level pact slots, recovered on a short or long rest.
  - name: Eldritch Invocations
    source: class
    level: 2
    description: Three invocations known — Agonizing Blast, Armor of Shadows, Pact of the Chain.
  - name: Magical Cunning
    source: class
    level: 1
  - name: Resourceful
    source: Human
  - name: Skillful
    source: Human
  - name: Versatile
    source: Human
  - name: Healer
    source: Feat
  - name: Tough
    source: Feat
    description: The extra hit points are not luck. He simply refuses.
  - name: Dark Bargain
    source: Feat
    description: The terms were agreed. The particulars are between the parties.
  - name: "Eldritch Invocation Options"
    source: "Warlock"
  - name: "Hermit Ability Score Improvements"
    source: "Feat"
  - name: "Awakened Mind"
    source: "Warlock"
  - name: "Great Old One Spells"
    source: "Warlock"
  - name: "Psychic Spells"
    source: "Warlock"
  - name: "Warlock Subclass"
    source: "Warlock"
  - name: "Spell Sniper"
    source: "Feat"

equipment:
  currency:
    gp: 65
  mundane:
    - name: "Leather"
      quantity: 1
    - name: "Dagger"
      quantity: 1
    - name: "Dagger"
      quantity: 1
    - name: "Sickle"
      quantity: 1
    - name: "Backpack"
      quantity: 1
    - name: "Book"
      quantity: 1
    - name: "Orb"
      quantity: 1
    - name: "Oil"
      quantity: 10
    - name: "Parchment"
      quantity: 10
    - name: "Tinderbox"
      quantity: 1
    - name: "Book"
      quantity: 1
    - name: "Lamp"
      quantity: 1
    - name: "Ink Pen"
      quantity: 1
    - name: "Ink"
      quantity: 1

tags:
  - party
  - warlock
  - the-afterdark
---

Radek went up the mountain to be alone with a question, and did not come down alone.

He does not talk about the winter he spent up there, or what he agreed to in order to survive it. He is quiet, watchful, and unfailingly polite to things other people cannot see. When the pact wants something, his eyes go somewhere else for a moment — and then he is back, and the eldritch light is already gathering at his fingertips.

![Leaving the arrangement](/img/radek-walking-away.webp)

*Leaving. The orb came with him. The terms did too.*

![Reading the fine print](/img/radek-gaze-orb.webp)

*Some nights he studies it. Some nights it studies back.*

*More of his story will be told as the campaign unfolds.*
