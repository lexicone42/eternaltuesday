---
name: Ohm
type: character
subtype: npc
status: active
visibility: public
description: Ruby Silverstich's Steel Defender — four legs of copper, the heaviest stock in a repair shop, and a patience that borders on geology. Everyone calls him a machine. Ruby calls him her best friend.
appearance: A machine shaped like an animal, with no humanoid body, arms or face; a sphere of hammered copper and brass about the size of a large dog, with one round red glass eye set in a brass ring at the front, a carrying handle on top, and four short jointed crab-like legs ending in pointed brass feet; worn, dented and patched with riveted plates. He can draw his legs inside and roll as a ball.
race: Construct (Steel Defender)
portrait: /img/ohm.webp
trick: roll
relationships:
  - entity: ruby
    type: built by, and will not leave
firstAppearance: session-iv
tags:
  - npc
  - companion
  - the-afterdark

# Ohm's numbers follow Ruby's: his hit points, attack bonus and proficiency
# bonus all come from her sheet. When Ruby gains a level, update maxHp
# (2 + her Intelligence modifier + 5 per artificer level), hitDice (one d8
# per level) and anything marked with her proficiency bonus.
abilityScores:
  str: 14
  dex: 12
  con: 14
  int: 4
  wis: 10
  cha: 6

combat:
  ac: 15
  hp: 21
  maxHp: 21
  speed: 40
  initiative: 1
  proficiencyBonus: 2
  hitDice: "3d8"

savingThrows:
  dex: true
  con: true

skills:
  - name: "Athletics"
    proficient: true
    bonus: 4
  - name: "Perception"
    proficient: true
    expertise: true
    bonus: 4

senses:
  darkvision: 60
  passivePerception: 14

languages:
  - "Understands what Ruby speaks (Common, Elvish, Undercommon); does not talk"

attacks:
  - name: "Force-Empowered Rend"
    bonus: 6
    damage: "1d8+2 force"
    notes: "melee; uses Ruby's spell attack bonus"

features:
  - name: "Acts on Ruby's turn"
    source: "Steel Defender"
    description: He shares Ruby's initiative and goes right after her. He moves and uses his reaction on his own, but only dodges unless Ruby spends a bonus action to tell him to do something else. If she cannot act, he chooses for himself.
  - name: "Deflect Attack"
    source: "Steel Defender"
    description: Reaction. When something within 5 feet of Ohm attacks anyone other than Ohm, that attack is made with disadvantage.
  - name: "Repair"
    source: "Steel Defender"
    description: Action, three times a day. Ohm restores 2d8+2 hit points to himself or to one construct or object within 5 feet.
  - name: "Vigilant"
    source: "Steel Defender"
    description: Ohm cannot be surprised.
  - name: "Immunities"
    source: "Steel Defender"
    description: Poison damage does nothing to him, and he cannot be charmed, exhausted or poisoned.
  - name: "Mending"
    source: "Ruby"
    description: When Ruby casts Mending on him he regains 2d6 hit points.
  - name: "Back on his feet"
    source: "Ruby"
    description: If Ohm drops, Ruby can bring him back within the hour by touching him with her smith's tools and spending a spell slot; he gets up a minute later with all his hit points. After a long rest she can also build him anew.
---

Ohm was the big project. Ruby built him in the back storage room of her parents' repair shop out of copper — the heaviest stock in the shop and the only metal she had enough of — and he came out steady, patient, and immovable once he had decided where to stand. He has decided where to stand a great many times since. It is always between Ruby and the thing she is looking at.

The sheet calls him a **Steel Defender**, which is the rules' word for him; he is copper, and carries the green-dark patina to prove it. His numbers are above, and most of them are Ruby's: he grows as she does. He acts on her turn and dodges unless she tells him otherwise. If he falls, she can bring him back with her smith's tools inside the hour, which she has never once had to do and does not intend to start.

He tucks his legs in and attacks as a ball. Ask him; he will show you.

He does not speak. He does not need to. When the room went cold and the mist came in, it wrapped around Ohm first, and Ruby grabbed hold and refused to let go.

*See [the Artificer primer](/reference/artificer) for what a Steel Defender does at the table.*
