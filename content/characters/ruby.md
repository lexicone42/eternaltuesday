---
name: "Ruby Silverstich"
type: character
subtype: pc
status: active
player: PNW2022
description: A half-elf artificer who grew up above a repair shop and never stopped asking how things work. She travels with Ohm, a four-legged construct built from the heaviest scrap in the shop, and Pi, a spoon that walks, mostly in circles. Sharp-tongued, impossible to boss around, and far more frightened than she will ever admit.
appearance: A tall half-elf, five foot eleven, with strawberry-blonde hair pulled back out of the way of her work, green eyes, and olive skin; scale mail over a tinkerer's apron, a hunting rifle slung across her back, and a heavy iron construct never more than a step behind her.
portrait: /img/ruby.webp
egg: /audio/wind-it-back-up.mp3
ddbId: 170663620
race: "Half-Elf"
class: "Artificer"
subclass: "Battle Smith"
level: 3
background: "Sage"
alignment: "Neutral Good"

abilityScores:
  str: 10
  dex: 12
  con: 15
  int: 18
  wis: 15
  cha: 15

combat:
  ac: 15
  hp: 24
  maxHp: 24
  speed: 30
  initiative: 1
  proficiencyBonus: 2

savingThrows:
  con: true
  int: true

skills:
  - name: "Arcana"
    proficient: true
    bonus: 6
  - name: "History"
    proficient: true
    bonus: 6
  - name: "Insight"
    proficient: true
    bonus: 4
  - name: "Investigation"
    proficient: true
    bonus: 6
  - name: "Nature"
    proficient: true
    bonus: 6
  - name: "Perception"
    proficient: true
    bonus: 4

senses:
  passivePerception: 14

attacks:
  - name: "Light Hammer"
    bonus: 2
    damage: "1d4 bludgeoning"
    notes: "light, thrown, nick"
  - name: "Crossbow, Light"
    bonus: 3
    damage: "1d8+1 piercing"
    notes: "ammunition, loading, range, two-handed, slow"
  - name: "Hunting Rifle"
    bonus: 3
    damage: "2d6+1 piercing"
    notes: "ammunition, firearm, reload, two-handed, sighted"
  - name: "Spell attack"
    bonus: 6
    damage: "by spell"

languages:
  - "Common"
  - "Elvish"
  - "Undercommon"

armorProficiencies:
  - "Light Armor"
  - "Medium Armor"
  - "Shields"

weaponProficiencies:
  - "Martial Weapons"
  - "Simple Weapons"

toolProficiencies:
  - "Firearms"
  - "Jeweler's Tools"
  - "Smith's Tools"
  - "Thieves' Tools"
  - "Tinker's Tools"

features:
  - name: "Tool Proficiency"
    source: "Artificer"
  - name: "Battle Smith Spells"
    source: "Artificer"
  - name: "Battle Ready"
    source: "Artificer"
  - name: "Steel Defender"
    source: "Artificer"
  - name: "Hit Points"
    source: "Artificer"
  - name: "Proficiencies"
    source: "Artificer"
  - name: "Magical Tinkering"
    source: "Artificer"
  - name: "Spellcasting"
    source: "Artificer"
  - name: "Infuse Item"
    source: "Artificer"
  - name: "Artificer Infusions"
    source: "Artificer"
  - name: "Artificer Specialist"
    source: "Artificer"
  - name: "The Right Tool for the Job"
    source: "Artificer"
  - name: "Equipment"
    source: "Artificer"
  - name: "Darkvision"
    source: "Half-Elf"
  - name: "Fey Ancestry"
    source: "Half-Elf"
  - name: "Skill Versatility"
    source: "Half-Elf"
  - name: "Ability Score Increase"
    source: "Half-Elf"
  - name: "Age"
    source: "Half-Elf"
  - name: "Dark Bargain"
    source: "Feat"

personality:
  traits: "There’s nothing I like more than a good mystery. ¶ I’m willing to listen to every side of an argument before I make my own judgment."
  ideals: "Self-Improvement. The goal of a life of study is the betterment of oneself. ¶ Beauty. What is beautiful points us beyond itself toward what is true. ¶ Knowledge. The path to power and self-improvement is through knowledge."
  flaws: "Most people scream and run when they see a demon. I stop and take notes on its anatomy. ¶ I can’t keep a secret to save my life, or anyone else’s. ¶ I speak without really thinking through my words, invariably insulting others."

spellcasting:
  ability: int
  spellSaveDC: 14
  spellAttackBonus: 6
  spellSlots:
    - level: 1
      total: 3
  cantrips: []
  preparedSpells: []

equipment:
  currency:
    gp: 220
  mundane:
    - name: "Scale Mail"
      quantity: 1
    - name: "Light Hammer"
      quantity: 1
    - name: "Crossbow, Light"
      quantity: 1
    - name: "Hunting Rifle"
      quantity: 1
    - name: "Crossbow Bolts"
      quantity: 20
    - name: "Crossbow Bolts"
      quantity: 20
    - name: "Ink (1 ounce bottle)"
      quantity: 1
    - name: "Backpack"
      quantity: 1
    - name: "Backpack"
      quantity: 1
    - name: "Clothes, Common"
      quantity: 1
    - name: "Clothes, Common"
      quantity: 1
    - name: "Jeweler's Tools"
      quantity: 1
    - name: "Thieves' Tools"
      quantity: 1
    - name: "Small Knife"
      quantity: 1
    - name: "Riding Horse"
      quantity: 1
    - name: "Hammer"
      quantity: 1
    - name: "Piton"
      quantity: 10
    - name: "Rations (1 day)"
      quantity: 10
    - name: "Rope, Hempen (50 feet)"
      quantity: 1
    - name: "Crowbar"
      quantity: 1
    - name: "Rations (1 day)"
      quantity: 10
    - name: "Tinderbox"
      quantity: 1
    - name: "Torch"
      quantity: 10
    - name: "Waterskin"
      quantity: 1
    - name: "Ball Bearings (bag of 1,000)"
      quantity: 1000
    - name: "Bell"
      quantity: 1
    - name: "Candle"
      quantity: 5
    - name: "Crowbar"
      quantity: 1
    - name: "Hammer"
      quantity: 1
    - name: "Lantern, Hooded"
      quantity: 1
    - name: "Oil (flask)"
      quantity: 2
    - name: "Piton"
      quantity: 10
    - name: "Rations (1 day)"
      quantity: 5
    - name: "Rope, Hempen (50 feet)"
      quantity: 1
    - name: "Tinderbox"
      quantity: 1
    - name: "Waterskin"
      quantity: 1
    - name: "String"
      quantity: 10

counters:
  - name: Ohm (Steel Defender)
    max: 21
    recharge: long

tags:
  - party
  - artificer
  - the-afterdark
---

Ruby grew up as the only child of a repair-shop keeper, in the rooms above a cluttered little shop where the townsfolk brought anything that had stopped working: clocks, music boxes, lanterns, locks. The first question in that house was always the same. *Have you tried winding it back up?*

Other children had siblings. Ruby had the back storage room, where broken things went to wait, so she built her own company. A wind-up mouse that patrolled the shelves. A brass songbird that sang one note, slightly flat. A spoon named **Pi** that walked, mostly in circles. Her parents stopped asking where their tools went.

The big project was **Ohm**: four legs, the heaviest scrap in the shop, steady and patient and immovable once he had decided where to stand. Everyone called him a machine. Ruby called him her best friend. The sheet calls him a [Steel Defender](/characters/ohm), which is the same thing with a stat block — and [the Artificer primer](/reference/artificer) explains what that means for those of us who have never played one. [Pi](/characters/pi) came too.

She grew up sharp-tongued and impossible to boss around, and she never stopped asking *how does that work?* about everything. One evening she was elbow-deep in a parts bin, chasing a piece she swore she had seen, when the room went cold.

What the sheet says she brought: scale mail, a light crossbow, a **hunting rifle** nobody at this table has seen the like of, three sets of tools and a fourth for locks, a thousand ball bearings, a hooded lantern, and a riding horse whose prospects in the Afterdark are uncertain. She is scared. She will never admit it. Mostly she wants to know how the mist works.

*Newly seated. Her first appearance will be told when the chronicle reaches it.*
