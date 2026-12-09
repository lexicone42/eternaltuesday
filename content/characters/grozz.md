---
name: Grozz Ulmhauer
type: character
subtype: pc
ddbId: 165267221
status: inactive
lastAppearance: session-iii
player: ffeoG_The_Damned
description: A fighter who is exactly as subtle as a closing door.
portrait: /img/grozz.webp
egg: /audio/mighty-grozz.mp3

race: "Human"
class: "Fighter"
level: 3
background: "Farmer"
alignment: "Lawful Neutral"

abilityScores:
  str: 17
  dex: 15
  con: 13
  int: 15
  wis: 12
  cha: 9

combat:
  ac: 14
  hp: 31
  maxHp: 31
  speed: 30
  initiative: 2
  proficiencyBonus: 2

savingThrows:
  str: true
  con: true

skills:
  - name: "Animal Handling"
    proficient: true
    bonus: 3
  - name: "Arcana"
    proficient: true
    bonus: 4
  - name: "Athletics"
    proficient: true
    bonus: 5
  - name: "Intimidation"
    proficient: true
    bonus: 1
  - name: "Nature"
    proficient: true
    bonus: 4
  - name: "Perception"
    proficient: true
    bonus: 3

senses:
  passivePerception: 13

equipment:
  currency:
    gp: 20
    sp: 5
  mundane:
    - name: "Potion of Healing"
      quantity: 1
    - name: "Cast-Off Chain Shirt"
      quantity: 1
    - name: "Studded Leather"
      quantity: 1
    - name: "Light Hammer"
      quantity: 1
    - name: "Sickle"
      quantity: 1
    - name: "Scimitar"
      quantity: 1
    - name: "Shortsword"
      quantity: 1
    - name: "Longbow"
      quantity: 1
    - name: "Arrows"
      quantity: 50
    - name: "Backpack"
      quantity: 1
    - name: "Iron Pot"
      quantity: 1
    - name: "Quiver"
      quantity: 1
    - name: "Carpenter's Tools"
      quantity: 1
    - name: "Shovel"
      quantity: 1
    - name: "Arrows"
      quantity: 20
    - name: "Healer's Kit"
      quantity: 1
    - name: "Traveler's Clothes"
      quantity: 1
    - name: "Book"
      quantity: 1
    - name: "Ink (1 ounce bottle)"
      quantity: 1
    - name: "Ink Pen"
      quantity: 1
    - name: "Parchment (one sheet)"
      quantity: 10
    - name: "Little Bag of Sand"
      quantity: 1
    - name: "Small Knife"
      quantity: 1
    - name: "Oil"
      quantity: 2
    - name: "Rations"
      quantity: 10
    - name: "Rope"
      quantity: 1
    - name: "Tinderbox"
      quantity: 1
    - name: "Torch"
      quantity: 10
    - name: "Waterskin"
      quantity: 1
    - name: "Caltrops"
      quantity: 20
    - name: "Antitoxin"
      quantity: 1
    - name: "Crowbar"
      quantity: 1

attacks:
  - name: "Light Hammer"
    bonus: 5
    damage: "1d4+3 bludgeoning"
    notes: "light, thrown, nick"
  - name: "Sickle"
    bonus: 5
    damage: "1d4+3 slashing"
    notes: "light, nick"
  - name: "Scimitar"
    bonus: 5
    damage: "1d6+3 slashing"
    notes: "finesse, light, nick"
  - name: "Shortsword"
    bonus: 5
    damage: "1d6+3 piercing"
    notes: "finesse, light, vex"
  - name: "Longbow"
    bonus: 5
    damage: "1d8+3 piercing"
    notes: "ammunition, heavy, range, two-handed, slow"

languages:
  - "Common"
  - "Draconic"
  - "Goblin"

armorProficiencies:
  - "Heavy Armor"
  - "Light Armor"
  - "Medium Armor"
  - "Shields"

weaponProficiencies:
  - "Martial Weapons"
  - "Simple Weapons"

toolProficiencies:
  - "Carpenter's Tools"
  - "Smith's Tools"

counters:
  - name: Second Wind
    max: 2
    recharge: short_one
  - name: Action Surge
    max: 1
    recharge: short_all
  - name: Potion of Healing
    max: 1
    recharge: none
  - name: Healer's Kit
    max: 10
    recharge: none

features:
  - name: "Core Fighter Traits"
    source: "Fighter"
  - name: "Fighting Style"
    source: "Fighter"
  - name: "Second Wind"
    source: "Fighter"
  - name: "Weapon Mastery"
    source: "Fighter"
  - name: "Action Surge"
    source: "Fighter"
  - name: "Tactical Mind"
    source: "Fighter"
  - name: "Resourceful"
    source: "Human"
  - name: "Skillful"
    source: "Human"
  - name: "Versatile"
    source: "Human"
  - name: "Archery"
    source: "Feat"
  - name: "Farmer Ability Score Improvements"
    source: "Feat"
  - name: "Weapon Mastery"
    source: "Feat"
  - name: "Lucky"
    source: "Feat"
  - name: "Tough"
    source: "Feat"
  - name: "Dark Bargain"
    source: "Feat"
  - name: "Combat Superiority"
    source: "Fighter"
  - name: "Student of War"
    source: "Fighter"
  - name: "Maneuver Options"
    source: "Fighter"
  - name: "Fighter Subclass"
    source: "Fighter"

relationships:
  - entity: lorgen
    type: sworn enemy of
    note: the Barbarian King who burned his village; marching again
  - entity: cairm
    type: gone to defend
    note: his sister lives there

subclass: "Battle Master"
tags:
  - party
  - the-afterdark
---

Grozz solves problems in the order they present themselves, and most problems, it turns out, are within arm's reach.

He came up in a forge and left it disowned, carrying the hammer and the grudge in equal weight — the sheet says *farmer* now, and maybe that's true too: a man who plants things, tends things, and harvests what's owed. Whatever he did — or refused to do — for the family, he answers for it the only way he trusts: fighting for his own honor, one closing door at a time.

He carries carpenter's tools, fifty-odd arrows, and a journal he writes in and shows no one.

*Imported from D&D Beyond — first of the party's sheets to be unsealed.*

## His farewell

*He left between the Mists and the lonely road, at first light, and left this. His words, as he wrote them.*

> To my friends and companions,
>
> I've never been much good with words. A hammer in my hand has always served me better than a quill. But there are things that need saying, and I fear if I tried to say them to your faces, I might never find the strength to leave.
>
> You all know pieces of my past. You know that my village was burned, my people slaughtered or dragged away in chains, and that I spent years as a slave before I finally broke free.
>
> But there is a name I have carried with me every day since.
>
> Lorgen.
>
> The Barbarian King. The bastard who destroyed my home, murdered my friends, and put my people in shackles. I've dreamed of putting my mallet through his skull more nights than I care to remember.
>
> And now I've learned he's marching again.
>
> His armies are moving toward Cairm, a small village on the coast. Most folk wouldn't know the place. It's quiet, with little worth stealing and even less worth conquering.
>
> But my sister lives there.
>
> For years, I believed she was dead. Somehow, she survived what happened to our home. She escaped the flames, the slaughter, and the chains. She's built herself a life in Cairm, far from the horrors we endured.
>
> And now that monster is coming for her, whether he knows it or not.
>
> I won't let history repeat itself.
>
> I leave at first light. I don't know how many warriors Lorgen commands, nor do I care. I've spent too many years running from the memory of that day. I've carried the shame of surviving when so many others didn't. I've heard their screams in my sleep and seen their faces every time I close my eyes.
>
> No more.
>
> I know what you're thinking. That I should have told you. That we could face him together. And perhaps you're right. But this is a debt written in the blood of my family, and it's mine to settle.
>
> You've given me something I thought I'd lost forever. Friendship. Laughter. A reason to fight for something other than revenge. For that, I owe you more than I can ever repay.
>
> But some ghosts won't rest until you face them.
>
> If I succeed, perhaps I'll find you again. We can share a drink, trade stories, and you can all tell me what a stubborn old fool I've been.
>
> If I don't...
>
> Well, I've made my peace with that.
>
> Keep your blades sharp, your bellies full, and watch each other's backs. I'll always keep a lamp lit for my friends.
>
> Until our paths cross again,
>
> Grozz Ulmhauer
> Blacksmith. Fighter. Your friend.

## The table answered

With a song. [Here's a Horn for Grozz (Remix)](/music) was written by Gloomy's player the week he left, and it sits in the chronicle's music as Episode IV's track: the one who walked, and the horn raised after him.
