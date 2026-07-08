import { defineCollection } from 'astro:content';
import { glob } from 'astro/loaders';
import { z } from 'zod';

/**
 * Character/entity content model, ported from the ttrpg chronicles app and
 * trimmed to a single `characters` collection. The character-sheet components
 * read these fields directly, so the schema is kept faithful.
 */

const relationshipSchema = z.object({
  entity: z.string(),
  type: z.string(),
  note: z.string().optional(),
  since: z.string().optional(),
});

const baseEntityFields = {
  name: z.string(),
  slug: z.string().optional(),
  status: z
    .enum(['active', 'inactive', 'dead', 'destroyed', 'unknown', 'missing', 'transformed', 'dormant', 'retired'])
    .default('active'),
  visibility: z.enum(['public', 'gm-only']).default('public'),
  firstAppearance: z.string().optional(),
  lastAppearance: z.string().optional(),
  tags: z.array(z.string()).default([]),
  relationships: z.array(relationshipSchema).default([]),
  description: z.string().optional(),
  portrait: z.string().optional(),
};

const abilityScoresSchema = z
  .object({
    str: z.number().int().min(1).max(30).optional(),
    dex: z.number().int().min(1).max(30).optional(),
    con: z.number().int().min(1).max(30).optional(),
    int: z.number().int().min(1).max(30).optional(),
    wis: z.number().int().min(1).max(30).optional(),
    cha: z.number().int().min(1).max(30).optional(),
  })
  .optional();

const combatStatsSchema = z
  .object({
    ac: z.number().int().optional(),
    hp: z.number().int().optional(),
    maxHp: z.number().int().optional(),
    tempHp: z.number().int().optional(),
    speed: z.number().int().optional(),
    initiative: z.number().int().optional(),
    proficiencyBonus: z.number().int().optional(),
    hitDice: z.string().optional(),
  })
  .optional();

const savingThrowsSchema = z
  .object({
    str: z.boolean().default(false),
    dex: z.boolean().default(false),
    con: z.boolean().default(false),
    int: z.boolean().default(false),
    wis: z.boolean().default(false),
    cha: z.boolean().default(false),
  })
  .optional();

const skillSchema = z.object({
  name: z.string(),
  proficient: z.boolean().default(false),
  expertise: z.boolean().default(false),
  bonus: z.number().int().optional(),
});

const sensesSchema = z
  .object({
    darkvision: z.number().int().optional(),
    blindsight: z.number().int().optional(),
    tremorsense: z.number().int().optional(),
    truesight: z.number().int().optional(),
    passivePerception: z.number().int().optional(),
    passiveInvestigation: z.number().int().optional(),
    passiveInsight: z.number().int().optional(),
  })
  .optional();

const defensesSchema = z
  .object({
    resistances: z.array(z.string()).default([]),
    immunities: z.array(z.string()).default([]),
    vulnerabilities: z.array(z.string()).default([]),
    conditionImmunities: z.array(z.string()).default([]),
  })
  .optional();

const activeConditionSchema = z.object({
  name: z.string(),
  source: z.string().optional(),
  duration: z.string().optional(),
  concentration: z.boolean().default(false),
  beneficial: z.boolean().default(false),
  notes: z.string().optional(),
});

const originSchema = z
  .object({
    species: z.string(),
    lineage: z.string().optional(),
    size: z.enum(['tiny', 'small', 'medium', 'large']).default('medium'),
    background: z.string(),
    originFeat: z.string().optional(),
    backgroundAbilityMods: z.array(z.enum(['str', 'dex', 'con', 'int', 'wis', 'cha'])).max(3).optional(),
  })
  .optional();

const equippedItemSchema = z.object({
  slot: z.enum([
    'main-hand', 'off-hand', 'two-hand',
    'armor', 'shield',
    'head', 'cloak', 'neck', 'ring-1', 'ring-2',
    'gloves', 'boots', 'belt', 'other',
  ]),
  item: z.string(),
  attuned: z.boolean().default(false),
  mastery: z.enum(['cleave', 'graze', 'nick', 'push', 'sap', 'slow', 'topple', 'vex']).optional(),
});

const equipmentSchema = z
  .object({
    equipped: z.array(equippedItemSchema).default([]),
    mundane: z
      .array(z.object({
        name: z.string(),
        quantity: z.number().default(1),
        weight: z.number().optional(),
        notes: z.string().optional(),
      }))
      .default([]),
    currency: z
      .object({
        pp: z.number().default(0),
        gp: z.number().default(0),
        ep: z.number().default(0),
        sp: z.number().default(0),
        cp: z.number().default(0),
      })
      .optional(),
  })
  .optional();

const spellSlotSchema = z.object({
  level: z.number().int().min(1).max(9),
  total: z.number().int(),
  expended: z.number().int().default(0),
});

const spellcastingSchema = z
  .object({
    ability: z.enum(['int', 'wis', 'cha']),
    spellSaveDC: z.number().int().optional(),
    spellAttackBonus: z.number().int().optional(),
    spellSlots: z.array(spellSlotSchema).default([]),
    pactSlots: z
      .object({
        level: z.number().int().min(1).max(5),
        total: z.number().int(),
        expended: z.number().int().default(0),
      })
      .optional(),
    cantrips: z.array(z.string()).default([]),
    preparedSpells: z.array(z.string()).default([]),
    knownSpells: z.array(z.string()).default([]),
    spellbook: z.array(z.string()).default([]),
    ritualCaster: z.boolean().default(false),
  })
  .optional();

const featureSchema = z.object({
  name: z.string(),
  source: z.enum(['class', 'subclass', 'species', 'background', 'feat', 'epic-boon', 'item']),
  level: z.number().int().optional(),
  description: z.string().optional(),
  uses: z
    .object({
      current: z.number().int(),
      max: z.number().int(),
      recharge: z.enum(['short-rest', 'long-rest', 'dawn', 'turn', 'encounter']),
    })
    .optional(),
});

const characterCollection = defineCollection({
  loader: glob({ pattern: '**/*.md', base: './src/content/characters' }),
  schema: z.object({
    ...baseEntityFields,
    type: z.literal('character').default('character'),
    subtype: z.enum(['pc', 'npc', 'deity', 'historical']),
    player: z.string().optional(),
    race: z.string().optional(),
    class: z.string().optional(),
    subclass: z.string().optional(),
    level: z.number().int().min(1).max(20).optional(),
    background: z.string().optional(),
    alignment: z.string().optional(),
    ideals: z.array(z.string()).default([]),
    bonds: z.array(z.string()).default([]),
    flaws: z.array(z.string()).default([]),

    // Mechanical sheet
    abilityScores: abilityScoresSchema,
    combat: combatStatsSchema,
    savingThrows: savingThrowsSchema,
    skills: z.array(skillSchema).default([]),
    senses: sensesSchema,
    defenses: defensesSchema,
    activeConditions: z.array(activeConditionSchema).default([]),
    languages: z.array(z.string()).default([]),
    toolProficiencies: z.array(z.string()).default([]),
    weaponProficiencies: z.array(z.string()).default([]),
    armorProficiencies: z.array(z.string()).default([]),
    origin: originSchema,
    equipment: equipmentSchema,
    spellcasting: spellcastingSchema,
    features: z.array(featureSchema).default([]),

    // Afterdark easter egg: an audio track tied to this character.
    egg: z.string().optional(),
  }),
});

/**
 * Spell entity schema (D&D 5e SRD 5.2). Powers the character sheet's
 * spellcasting section and the /spells/<slug> reference pages.
 */
const spellCollection = defineCollection({
  loader: glob({ pattern: '**/*.md', base: './src/content/spells' }),
  schema: z.object({
    name: z.string(),
    level: z.number().int().min(0).max(9), // 0 = cantrip
    school: z.enum([
      'abjuration',
      'conjuration',
      'divination',
      'enchantment',
      'evocation',
      'illusion',
      'necromancy',
      'transmutation',
    ]),
    castingTime: z.string(),
    range: z.string(),
    components: z.array(z.enum(['V', 'S', 'M'])),
    material: z.string().optional(),
    duration: z.string(),
    concentration: z.boolean().default(false),
    ritual: z.boolean().default(false),
    description: z.string(),
    atHigherLevels: z.string().optional(),
    classes: z.array(z.string()).default([]),
    source: z.string().default('SRD 5.2'),
    tags: z.array(z.string()).default([]),
    homebrew: z.boolean().default(false),
    notes: z.string().optional(),
  }),
});

/** Enemy entity schema (monsters, villains, bosses). */
const enemyCollection = defineCollection({
  loader: glob({ pattern: '**/*.md', base: './src/content/enemies' }),
  schema: z.object({
    ...baseEntityFields,
    type: z.literal('enemy').default('enemy'),
    subtype: z.enum(['boss', 'lieutenant', 'minion', 'creature', 'swarm', 'trap']),
    baseMonster: z.string().optional(),
    cr: z.string().optional(),
    creatureType: z.string().optional(),
    customizations: z.array(z.string()).default([]),
    legendaryActions: z.array(z.string()).default([]),
    lairActions: z.array(z.string()).default([]),
    faction: z.string().optional(),
    master: z.string().optional(),
    minions: z.array(z.string()).default([]),
    encounters: z.array(z.string()).default([]),
    lair: z.string().optional(),
    territory: z.array(z.string()).default([]),
  }),
});

/** Location entity schema (places, dungeons, regions). */
const locationCollection = defineCollection({
  loader: glob({ pattern: '**/*.md', base: './src/content/locations' }),
  schema: z.object({
    ...baseEntityFields,
    type: z.literal('location').default('location'),
    subtype: z.enum(['plane', 'continent', 'region', 'city', 'town', 'village', 'dungeon', 'wilderness', 'building', 'room', 'landmark']),
    parentLocation: z.string().optional(),
    childLocations: z.array(z.string()).default([]),
    climate: z.string().optional(),
    terrain: z.string().optional(),
    population: z.string().optional(),
    controlledBy: z.string().optional(),
    pointsOfInterest: z.array(z.string()).default([]),
    notableEvents: z.array(z.string()).default([]),
  }),
});

/** Faction entity schema (organizations, cults, groups). */
const factionCollection = defineCollection({
  loader: glob({ pattern: '**/*.md', base: './src/content/factions' }),
  schema: z.object({
    ...baseEntityFields,
    type: z.literal('faction').default('faction'),
    subtype: z.enum(['cult', 'guild', 'government', 'military', 'religious', 'criminal', 'merchant', 'noble-house', 'adventuring-party', 'secret-society']),
    leader: z.string().optional(),
    notableMembers: z.array(z.string()).default([]),
    headquarters: z.string().optional(),
    territory: z.array(z.string()).default([]),
    allies: z.array(z.string()).default([]),
    enemies: z.array(z.string()).default([]),
    goals: z.array(z.string()).default([]),
    symbol: z.string().optional(),
    motto: z.string().optional(),
  }),
});

/** Item entity schema (weapons, artifacts, quest items). */
const itemCollection = defineCollection({
  loader: glob({ pattern: '**/*.md', base: './src/content/items' }),
  schema: z.object({
    ...baseEntityFields,
    type: z.literal('item').default('item'),
    subtype: z.enum(['weapon', 'armor', 'artifact', 'consumable', 'quest', 'treasure', 'tool', 'wondrous', 'vehicle', 'property']),
    baseItem: z.string().optional(),
    rarity: z.enum(['common', 'uncommon', 'rare', 'very-rare', 'legendary', 'artifact', 'unique']).optional(),
    attunement: z.boolean().default(false),
    currentOwner: z.string().optional(),
    location: z.string().optional(),
    properties: z.array(z.string()).default([]),
    significance: z.string().optional(),
  }),
});

/** Rules glossary (D&D 5e 2024 / SRD 5.2 rule terms). */
const glossaryCollection = defineCollection({
  loader: glob({ pattern: '**/*.md', base: './src/content/glossary' }),
  schema: z.object({
    name: z.string(),
    slug: z.string(),
    category: z.enum(['action', 'condition', 'area-of-effect', 'hazard', 'attitude', 'skill']).optional(),
    description: z.string(),
    seeAlso: z.array(z.string()).default([]),
    source: z.string().default('SRD 5.2'),
  }),
});

export const collections = {
  characters: characterCollection,
  spells: spellCollection,
  enemies: enemyCollection,
  locations: locationCollection,
  factions: factionCollection,
  items: itemCollection,
  glossary: glossaryCollection,
};
