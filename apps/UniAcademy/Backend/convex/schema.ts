// UniAcademy's tables. Step 1: people who sign in, academies, staff
// memberships with roles, and invitations. Players, teams, the schedule and
// attendance follow in later steps (see docs/specification.md §16).
import { defineSchema, defineTable } from "convex/server";
import { v } from "convex/values";
import { vColors, vGuardian, vMedical, vRole, vSportDetails, vLook } from "./model";

export default defineSchema({
  users: defineTable({
    name: v.optional(v.string()),
    /** Lower-case email address. */
    email: v.optional(v.string()),
    /** The email was confirmed (by a code, or by Google). */
    emailVerified: v.boolean(),
    language: v.optional(v.union(v.literal("en"), v.literal("ar"))),
    createdAt: v.number(),
  }).index("by_email", ["email"]),

  academies: defineTable({
    name: v.string(),
    sport: v.string(),
    description: v.optional(v.string()),
    founded: v.optional(v.string()),
    logo: v.optional(v.id("_storage")),
    phone: v.optional(v.string()),
    email: v.optional(v.string()),
    website: v.optional(v.string()),
    social: v.optional(v.array(v.string())),
    address: v.optional(v.string()),
    city: v.optional(v.string()),
    country: v.optional(v.string()),
    location: v.optional(v.object({ lat: v.number(), lng: v.number() })),
    colors: vColors,
    /** One of FONT_IDS; missing = the app's own font. */
    font: v.optional(v.string()),
    /** dark (the default), light or colored. */
    theme: v.optional(vLook),
    /** The players table's columns after the name, in order (columns.ts); missing = the default. */
    playerColumns: v.optional(v.array(v.string())),
    /** Prefix of registration numbers, e.g. "FCA" for FCA-0001. */
    regPrefix: v.string(),
    nextRegNumber: v.number(),
    ownerId: v.id("users"),
    createdAt: v.number(),
    /** Set when the owner deletes it; gone for good 30 days later. */
    deletedAt: v.optional(v.number()),
  }).index("by_owner", ["ownerId"]),

  memberships: defineTable({
    academyId: v.id("academies"),
    userId: v.id("users"),
    role: vRole,
    createdAt: v.number(),
  })
    .index("by_user", ["userId"])
    .index("by_academy", ["academyId"])
    .index("by_academy_user", ["academyId", "userId"]),

  /** A person, shared by every academy they're registered in (spec §5.1). */
  people: defineTable({
    firstName: v.string(),
    middleName: v.optional(v.string()),
    lastName: v.string(),
    /** The name in Arabic, if it's written in English above (or the other way round). */
    otherName: v.optional(v.string()),
    /** YYYY-MM-DD */
    birthDate: v.string(),
    gender: v.union(v.literal("male"), v.literal("female")),
    nationality: v.optional(v.string()),
    photo: v.optional(v.id("_storage")),
    thumb: v.optional(v.id("_storage")),
    phone: v.optional(v.string()),
    email: v.optional(v.string()),
    guardians: v.array(vGuardian),
    medical: vMedical,
    idNumber: v.optional(v.string()),
    createdAt: v.number(),
    updatedAt: v.number(),
    updatedBy: v.id("users"),
  }),

  /** Keys for finding the same person again (match.ts). */
  personKeys: defineTable({
    personId: v.id("people"),
    kind: v.union(v.literal("id"), v.literal("namebirth"), v.literal("phone")),
    key: v.string(),
  })
    .index("by_kind_key", ["kind", "key"])
    .index("by_person", ["personId"]),

  /** A person's registration in one academy (spec §5.1, the academy's own part). */
  registrations: defineTable({
    academyId: v.id("academies"),
    personId: v.id("people"),
    regNumber: v.string(),
    /** YYYY-MM-DD */
    joinDate: v.string(),
    sport: vSportDetails,
    notes: v.optional(v.string()),
    archivedAt: v.optional(v.number()),
    createdAt: v.number(),
    updatedAt: v.number(),
  })
    .index("by_academy", ["academyId"])
    .index("by_academy_number", ["academyId", "regNumber"])
    .index("by_person", ["personId"]),

  /** A coach's evaluation of a player on a date (each item scored 1–10). */
  evaluations: defineTable({
    academyId: v.id("academies"),
    registrationId: v.id("registrations"),
    /** YYYY-MM-DD */
    date: v.string(),
    criteria: v.array(v.object({ name: v.string(), score: v.number() })),
    notes: v.optional(v.string()),
    /** The name of the template it was made from, if any (kept if the template goes). */
    template: v.optional(v.string()),
    by: v.id("users"),
    createdAt: v.number(),
    updatedAt: v.number(),
  })
    .index("by_registration", ["registrationId"])
    .index("by_academy", ["academyId"]),

  /** An academy's evaluation templates: a name and the items to evaluate. */
  evalTemplates: defineTable({
    academyId: v.id("academies"),
    name: v.string(),
    items: v.array(v.string()),
    createdBy: v.id("users"),
    createdAt: v.number(),
    updatedAt: v.number(),
  }).index("by_academy", ["academyId"]),

  /** Teams: labels for players (spec §6). */
  teams: defineTable({
    academyId: v.id("academies"),
    name: v.string(),
    color: v.string(),
    /** The staff who coach it (they see the team and its players). */
    coachIds: v.array(v.id("users")),
    createdAt: v.number(),
    updatedAt: v.number(),
  }).index("by_academy", ["academyId"]),

  teamMembers: defineTable({
    academyId: v.id("academies"),
    teamId: v.id("teams"),
    registrationId: v.id("registrations"),
  })
    .index("by_team", ["teamId"])
    .index("by_registration", ["registrationId"]),

  venues: defineTable({
    academyId: v.id("academies"),
    name: v.string(),
    address: v.optional(v.string()),
    mapUrl: v.optional(v.string()),
    notes: v.optional(v.string()),
  }).index("by_academy", ["academyId"]),

  invites: defineTable({
    academyId: v.id("academies"),
    /** Lower-case email address of the person invited. */
    email: v.string(),
    role: vRole,
    invitedBy: v.id("users"),
    createdAt: v.number(),
    expiresAt: v.number(),
    status: v.union(v.literal("pending"), v.literal("accepted"), v.literal("declined"), v.literal("cancelled")),
  })
    .index("by_email_status", ["email", "status"])
    .index("by_academy_status", ["academyId", "status"]),
});
