// Players: registering, finding an existing person, the list, a player's
// profile, editing, photos, archiving and deleting (docs/specification.md §5).
//
// A person is shared by every academy they're registered in; each academy
// keeps its own registration (number, join date, sport details, notes,
// archived or not). An academy never sees the person's other academies.
import { v, type Infer } from "convex/values";
import { mutation, query, type MutationCtx, type QueryCtx } from "./_generated/server";
import type { Doc, Id } from "./_generated/dataModel";
import { keysFor, type Keys } from "./match";
import { phoneSearchText, toE164 } from "./phones";
import { coachPlayers } from "./teams";
import { CAN, fail, isEmail, normalizeEmail, requireAccess, vGuardian, vMedical, vSportDetails, type Access, type Role } from "./model";

const vGender = v.union(v.literal("male"), v.literal("female"));

/** The person's shared information, as a form sends it. */
const vPersonInput = v.object({
  firstName: v.string(),
  middleName: v.optional(v.string()),
  lastName: v.string(),
  otherName: v.optional(v.string()),
  birthDate: v.string(),
  gender: vGender,
  nationality: v.optional(v.string()),
  phone: v.optional(v.string()),
  email: v.optional(v.string()),
  guardians: v.array(vGuardian),
  medical: vMedical,
  idNumber: v.optional(v.string()),
});
type PersonInput = Infer<typeof vPersonInput>;

/** The academy's own part. */
const vRegInput = v.object({
  regNumber: v.optional(v.string()),
  joinDate: v.string(),
  sport: vSportDetails,
  notes: v.optional(v.string()),
});
type RegInput = Infer<typeof vRegInput>;

// ---------------------------------------------------------------- checks

function text(s: string | undefined, max = 100): string | undefined {
  const t = (s ?? "").trim().replace(/\s+/g, " ");
  if (t.length > max) fail("TOO_LONG", "That's too long.");
  return t === "" ? undefined : t;
}

function isDate(s: string): boolean {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(s)) return false;
  const d = new Date(`${s}T00:00:00Z`);
  return !Number.isNaN(d.getTime()) && d.toISOString().slice(0, 10) === s;
}

/** The latest date anywhere on Earth right now (UTC+14), as YYYY-MM-DD. */
function today(): string {
  return new Date(Date.now() + 14 * 3600 * 1000).toISOString().slice(0, 10);
}

/** A phone number, checked against the academy's country and kept in full (+966…). */
function cleanPhone(raw: string | undefined, country: string | undefined) {
  const { e164, problem } = toE164(raw ?? "", country);
  if (problem === "needsCountry") fail("PHONE_NEEDS_COUNTRY", "Pick the academy's country in Settings, or write the number in full, starting with +.");
  if (problem) fail("BAD_PHONE", "That phone number doesn't look right.");
  return e164 ?? undefined;
}

function cleanPerson(p: PersonInput, country: string | undefined) {
  const firstName = text(p.firstName);
  const lastName = text(p.lastName);
  if (!firstName || !lastName) fail("NAME_REQUIRED", "First and last name are required.");
  if (!isDate(p.birthDate) || p.birthDate > today() || p.birthDate < "1920-01-01") fail("BAD_BIRTH_DATE", "Enter a valid date of birth.");
  const email = p.email ? normalizeEmail(p.email) : "";
  if (email && !isEmail(email)) fail("BAD_EMAIL", "That email address doesn't look right.");
  if (p.guardians.length > 4) fail("TOO_MANY_GUARDIANS", "Up to 4 guardians.");
  const guardians = p.guardians
    .map((g) => {
      const ge = g.email ? normalizeEmail(g.email) : "";
      if (ge && !isEmail(ge)) fail("BAD_EMAIL", "A guardian's email address doesn't look right.");
      const phone = cleanPhone(g.phone, country);
      // Left empty, the WhatsApp number is the phone number.
      const whatsapp = cleanPhone(g.whatsapp, country) ?? phone;
      return { name: text(g.name) ?? "", relation: text(g.relation, 40), phone, whatsapp, email: ge || undefined };
    })
    .filter((g) => g.name || g.phone || g.whatsapp || g.email);
  if (guardians.some((g) => !g.name)) fail("GUARDIAN_NAME", "Each guardian needs a name.");
  const m = p.medical;
  return {
    firstName,
    middleName: text(p.middleName),
    lastName,
    otherName: text(p.otherName, 200),
    birthDate: p.birthDate,
    gender: p.gender,
    nationality: text(p.nationality, 60),
    phone: cleanPhone(p.phone, country),
    email: email || undefined,
    guardians,
    medical: {
      bloodType: text(m.bloodType, 10),
      allergies: text(m.allergies, 500),
      conditions: text(m.conditions, 500),
      medication: text(m.medication, 500),
      emergencyName: text(m.emergencyName),
      emergencyPhone: cleanPhone(m.emergencyPhone, country),
    },
    idNumber: text(p.idNumber, 40),
  };
}

function cleanReg(r: RegInput) {
  if (!isDate(r.joinDate)) fail("BAD_JOIN_DATE", "Enter a valid join date.");
  const s = r.sport;
  const num = (n: number | undefined, min: number, max: number, code: string) => {
    if (n === undefined) return undefined;
    if (!Number.isFinite(n) || n < min || n > max) fail(code, "That number doesn't look right.");
    return Math.round(n * 10) / 10;
  };
  return {
    joinDate: r.joinDate,
    sport: {
      position: text(s.position, 60),
      side: s.side,
      jersey: num(s.jersey, 0, 999, "BAD_JERSEY"),
      heightCm: num(s.heightCm, 40, 250, "BAD_HEIGHT"),
      weightKg: num(s.weightKg, 8, 250, "BAD_WEIGHT"),
      level: s.level,
      extra: text(s.extra, 60),
    },
    notes: text(r.notes, 2000),
  };
}

/** Strips anything the caller's role may not see. */
function canSeeMedical(role: Role) {
  return (CAN.seeMedical as readonly Role[]).includes(role);
}

/** Whether the caller may see this registration: coaches only see the players in their teams. */
async function canSee(ctx: QueryCtx | MutationCtx, access: Access, reg: Doc<"registrations">) {
  if (access.membership.role !== "coach") return true;
  return (await coachPlayers(ctx, reg.academyId, access.user._id)).has(reg._id);
}

export async function getRegistration(ctx: QueryCtx | MutationCtx, registrationId: Id<"registrations">, allowed?: readonly Role[]) {
  const reg = await ctx.db.get(registrationId);
  if (!reg) fail("NOT_FOUND", "This player doesn't exist.");
  const access = await requireAccess(ctx, reg.academyId, allowed);
  if (!(await canSee(ctx, access, reg))) fail("NOT_FOUND", "This player doesn't exist.");
  const person = await ctx.db.get(reg.personId);
  if (!person) fail("NOT_FOUND", "This player doesn't exist.");
  return { reg, person, access };
}

export async function setKeys(ctx: MutationCtx, personId: Id<"people">, keys: Keys) {
  for (const k of await ctx.db.query("personKeys").withIndex("by_person", (q) => q.eq("personId", personId)).collect()) {
    await ctx.db.delete(k._id);
  }
  for (const k of keys) await ctx.db.insert("personKeys", { personId, ...k });
}

/** The academy's next free registration number, e.g. FFA-0007. */
export async function nextNumber(ctx: MutationCtx, academy: Doc<"academies">): Promise<string> {
  let n = academy.nextRegNumber;
  for (;;) {
    const candidate = `${academy.regPrefix}-${String(n).padStart(4, "0")}`;
    const taken = await ctx.db
      .query("registrations")
      .withIndex("by_academy_number", (q) => q.eq("academyId", academy._id).eq("regNumber", candidate))
      .first();
    n++;
    if (!taken) {
      await ctx.db.patch(academy._id, { nextRegNumber: n });
      return candidate;
    }
  }
}

async function checkNumber(ctx: QueryCtx | MutationCtx, academyId: Id<"academies">, regNumber: string, except?: Id<"registrations">) {
  const n = regNumber.trim().toUpperCase();
  if (!/^[A-Z0-9][A-Z0-9-]{0,19}$/.test(n)) fail("BAD_NUMBER", "Use letters, digits and dashes (up to 20).");
  const taken = await ctx.db.query("registrations").withIndex("by_academy_number", (q) => q.eq("academyId", academyId).eq("regNumber", n)).first();
  if (taken && taken._id !== except) fail("NUMBER_TAKEN", "Another player already has this number.");
  return n;
}

// ---------------------------------------------------------------- finding a person

/** People in UniAcademy who are very likely the same person as these details. */
async function strongMatches(ctx: QueryCtx | MutationCtx, details: Parameters<typeof keysFor>[0]): Promise<Id<"people">[]> {
  const keys = keysFor(details);
  const hits = new Map<Id<"people">, Set<string>>();
  for (const k of keys) {
    const rows = await ctx.db.query("personKeys").withIndex("by_kind_key", (q) => q.eq("kind", k.kind).eq("key", k.key)).take(20);
    for (const r of rows) {
      if (!hits.has(r.personId)) hits.set(r.personId, new Set());
      hits.get(r.personId)!.add(k.kind);
    }
  }
  // Strong: the same ID number, or the same name and birth date plus a phone.
  return [...hits.entries()].filter(([, kinds]) => kinds.has("id") || (kinds.has("namebirth") && kinds.has("phone"))).map(([id]) => id);
}

export const findMatches = query({
  args: {
    academyId: v.id("academies"),
    firstName: v.string(),
    lastName: v.string(),
    birthDate: v.string(),
    idNumber: v.optional(v.string()),
    phone: v.optional(v.string()),
    guardianPhones: v.array(v.string()),
    /** The registration being edited (never suggest the player themself). */
    except: v.optional(v.id("registrations")),
  },
  handler: async (ctx, args) => {
    await requireAccess(ctx, args.academyId, CAN.registerPlayers);
    if (!args.firstName.trim() || !args.lastName.trim()) return [];
    const ids = await strongMatches(ctx, { ...args, guardians: args.guardianPhones.map((phone) => ({ phone })) });
    const exceptPerson = args.except ? (await ctx.db.get(args.except))?.personId : undefined;
    const out = [];
    for (const personId of ids.slice(0, 10)) {
      if (personId === exceptPerson) continue;
      const p = await ctx.db.get(personId);
      if (!p) continue;
      const here = await ctx.db
        .query("registrations")
        .withIndex("by_person", (q) => q.eq("personId", personId))
        .filter((q) => q.eq(q.field("academyId"), args.academyId))
        .first();
      // Just enough to recognise them.
      const phone = (p.phone ?? p.guardians.find((g) => g.phone)?.phone ?? "").replace(/\D/g, "");
      out.push({
        personId,
        name: `${p.firstName} ${p.lastName}`,
        birthYear: p.birthDate.slice(0, 4),
        thumbUrl: p.thumb ? await ctx.storage.getUrl(p.thumb) : null,
        phoneEnding: phone.length >= 3 ? phone.slice(-3) : null,
        registrationHere: here?._id ?? null,
      });
    }
    // Someone already in this academy first; at most three suggestions.
    return out.sort((a, b) => Number(!!b.registrationHere) - Number(!!a.registrationHere)).slice(0, 3);
  },
});

// ---------------------------------------------------------------- registering and editing

export const register = mutation({
  args: { academyId: v.id("academies"), person: vPersonInput, registration: vRegInput, usePersonId: v.optional(v.id("people")) },
  handler: async (ctx, { academyId, person, registration, usePersonId }) => {
    const { user, academy } = await requireAccess(ctx, academyId, CAN.registerPlayers);
    const p = cleanPerson(person, academy.country);
    const r = cleanReg(registration);
    const now = Date.now();
    let personId: Id<"people">;
    if (usePersonId) {
      // Only a person these details really match (so an id can't be guessed).
      const matches = await strongMatches(ctx, p);
      if (!matches.includes(usePersonId)) fail("NOT_A_MATCH", "These details don't match that person.");
      const already = await ctx.db
        .query("registrations")
        .withIndex("by_person", (q) => q.eq("personId", usePersonId))
        .filter((q) => q.eq(q.field("academyId"), academyId))
        .first();
      if (already) fail("ALREADY_REGISTERED", "This person is already registered in this academy.");
      const existing = (await ctx.db.get(usePersonId))!;
      // Fill in what the shared record is missing; keep what's there.
      const gaps: Partial<Doc<"people">> = {};
      for (const k of ["middleName", "otherName", "nationality", "phone", "email", "idNumber"] as const) {
        if (!existing[k] && p[k]) gaps[k] = p[k];
      }
      if (existing.guardians.length === 0 && p.guardians.length > 0) gaps.guardians = p.guardians;
      const med = { ...existing.medical };
      for (const k of Object.keys(p.medical) as (keyof typeof med)[]) if (!med[k] && p.medical[k]) med[k] = p.medical[k];
      await ctx.db.patch(usePersonId, { ...gaps, medical: med, updatedAt: now, updatedBy: user._id });
      personId = usePersonId;
      await setKeys(ctx, personId, keysFor({ ...existing, ...gaps }));
    } else {
      personId = await ctx.db.insert("people", { ...p, createdAt: now, updatedAt: now, updatedBy: user._id });
      await setKeys(ctx, personId, keysFor(p));
    }
    const regNumber = registration.regNumber?.trim() ? await checkNumber(ctx, academyId, registration.regNumber) : await nextNumber(ctx, academy);
    return await ctx.db.insert("registrations", { academyId, personId, regNumber, ...r, createdAt: now, updatedAt: now });
  },
});

export const update = mutation({
  args: { registrationId: v.id("registrations"), person: vPersonInput, registration: vRegInput },
  handler: async (ctx, { registrationId, person, registration }) => {
    const { reg, person: before, access } = await getRegistration(ctx, registrationId, CAN.registerPlayers);
    const academy = (await ctx.db.get(reg.academyId))!;
    const cleaned = cleanPerson(person, academy.country);
    // Staff who may not see medical details can't overwrite them either.
    const p = { ...cleaned, medical: canSeeMedical(access.membership.role) ? cleaned.medical : before.medical };
    const r = cleanReg(registration);
    const regNumber = registration.regNumber?.trim() ? await checkNumber(ctx, reg.academyId, registration.regNumber, reg._id) : reg.regNumber;
    const now = Date.now();
    await ctx.db.patch(reg.personId, { ...p, updatedAt: now, updatedBy: access.user._id });
    await setKeys(ctx, reg.personId, keysFor(p));
    await ctx.db.patch(reg._id, { ...r, regNumber, updatedAt: now });
  },
});

export const photoUploadUrl = mutation({
  args: { academyId: v.id("academies") },
  handler: async (ctx, { academyId }) => {
    await requireAccess(ctx, academyId, CAN.registerPlayers);
    return await ctx.storage.generateUploadUrl();
  },
});

/** Sets (or, with nulls, removes) the photo: a 512 px square and a 128 px thumbnail. */
export const setPhoto = mutation({
  args: { registrationId: v.id("registrations"), photo: v.union(v.id("_storage"), v.null()), thumb: v.union(v.id("_storage"), v.null()) },
  handler: async (ctx, { registrationId, photo, thumb }) => {
    const { person, access } = await getRegistration(ctx, registrationId, CAN.registerPlayers);
    for (const old of [person.photo, person.thumb]) if (old && old !== photo && old !== thumb) await ctx.storage.delete(old);
    await ctx.db.patch(person._id, { photo: photo ?? undefined, thumb: thumb ?? undefined, updatedAt: Date.now(), updatedBy: access.user._id });
  },
});

export const archive = mutation({
  args: { registrationId: v.id("registrations"), archived: v.boolean() },
  handler: async (ctx, { registrationId, archived }) => {
    const { reg } = await getRegistration(ctx, registrationId, CAN.registerPlayers);
    await ctx.db.patch(reg._id, { archivedAt: archived ? Date.now() : undefined, updatedAt: Date.now() });
  },
});

/**
 * Removes the player from this academy for good. The person (with photo) is
 * deleted too, unless another academy still has them.
 */
export const remove = mutation({
  args: { registrationId: v.id("registrations") },
  handler: async (ctx, { registrationId }) => {
    const { reg, person } = await getRegistration(ctx, registrationId, CAN.deletePlayers);
    for (const e of await ctx.db.query("evaluations").withIndex("by_registration", (q) => q.eq("registrationId", reg._id)).collect()) {
      await ctx.db.delete(e._id);
    }
    for (const m of await ctx.db.query("teamMembers").withIndex("by_registration", (q) => q.eq("registrationId", reg._id)).collect()) {
      await ctx.db.delete(m._id);
    }
    await ctx.db.delete(reg._id);
    const others = await ctx.db.query("registrations").withIndex("by_person", (q) => q.eq("personId", person._id)).first();
    if (!others) {
      for (const f of [person.photo, person.thumb]) if (f) await ctx.storage.delete(f);
      await setKeys(ctx, person._id, []);
      await ctx.db.delete(person._id);
    }
  },
});

// ---------------------------------------------------------------- reading

function age(birthDate: string): number {
  const [y, m, d] = birthDate.split("-").map(Number);
  const now = new Date();
  let a = now.getUTCFullYear() - y;
  if (now.getUTCMonth() + 1 < m || (now.getUTCMonth() + 1 === m && now.getUTCDate() < d)) a--;
  return a;
}

/** The academy's players (active or archived), newest first. */
export const list = query({
  args: { academyId: v.id("academies"), archived: v.boolean() },
  handler: async (ctx, { academyId, archived }) => {
    const access = await requireAccess(ctx, academyId);
    const regs = await ctx.db.query("registrations").withIndex("by_academy", (q) => q.eq("academyId", academyId)).collect();
    const mine = access.membership.role === "coach" ? await coachPlayers(ctx, academyId, access.user._id) : null;
    // Medical columns stay empty for roles that may not see them.
    const medicalOk = canSeeMedical(access.membership.role);
    const out = [];
    for (const r of regs) {
      if ((r.archivedAt !== undefined) !== archived || (mine && !mine.has(r._id))) continue;
      const teamIds = (await ctx.db.query("teamMembers").withIndex("by_registration", (q) => q.eq("registrationId", r._id)).collect()).map((m) => m.teamId);
      const p = await ctx.db.get(r.personId);
      if (!p) continue;
      out.push({
        _id: r._id,
        regNumber: r.regNumber,
        firstName: p.firstName,
        lastName: p.lastName,
        otherName: p.otherName ?? "",
        middleName: p.middleName ?? "",
        idNumber: p.idNumber ?? "",
        email: p.email ?? "",
        age: age(p.birthDate),
        gender: p.gender,
        position: r.sport.position ?? "",
        jersey: r.sport.jersey,
        side: r.sport.side ?? null,
        level: r.sport.level ?? null,
        extra: r.sport.extra ?? "",
        heightCm: r.sport.heightCm,
        weightKg: r.sport.weightKg,
        birthDate: p.birthDate,
        nationality: p.nationality ?? "",
        phone: p.phone ?? "",
        guardian: p.guardians[0] ? { name: p.guardians[0].name, phone: p.guardians[0].phone ?? "" } : null,
        guardianRelation: p.guardians[0]?.relation ?? "",
        // The first guardian's phone and email that are filled in.
        guardianPhone: p.guardians.find((g) => g.phone)?.phone ?? "",
        guardianEmail: p.guardians.find((g) => g.email)?.email ?? "",
        // The first guardian's WhatsApp: its own number, or else the phone.
        guardianWhatsapp: p.guardians.map((g) => g.whatsapp || g.phone).find(Boolean) ?? "",
        joinDate: r.joinDate,
        notes: r.notes ?? "",
        bloodType: (medicalOk && p.medical.bloodType) || "",
        allergies: (medicalOk && p.medical.allergies) || "",
        conditions: (medicalOk && p.medical.conditions) || "",
        medication: (medicalOk && p.medical.medication) || "",
        emergencyName: (medicalOk && p.medical.emergencyName) || "",
        emergencyPhone: (medicalOk && p.medical.emergencyPhone) || "",
        // For search: phones of the player and guardians.
        phones: [p.phone, ...p.guardians.flatMap((g) => [g.phone, g.whatsapp])].map(phoneSearchText).filter(Boolean).join(" "),
        thumbUrl: p.thumb ? await ctx.storage.getUrl(p.thumb) : null,
        teamIds,
        createdAt: r.createdAt,
      });
    }
    return out.sort((a, b) => b.createdAt - a.createdAt);
  },
});

/** One player's profile. Medical details only for roles that may see them. */
export const get = query({
  args: { registrationId: v.id("registrations") },
  handler: async (ctx, { registrationId }) => {
    const { reg, person, access } = await getRegistration(ctx, registrationId);
    const medical = canSeeMedical(access.membership.role) ? person.medical : null;
    // Who last changed the shared details: a name only if they're in this academy.
    const changer = await ctx.db.get(person.updatedBy);
    const changerHere = changer
      ? await ctx.db
          .query("memberships")
          .withIndex("by_academy_user", (q) => q.eq("academyId", reg.academyId).eq("userId", changer._id))
          .unique()
      : null;
    const { medical: _m, updatedBy: _u, photo, thumb, ...shared } = person;
    return {
      registration: reg,
      person: { ...shared, medical },
      photoUrl: photo ? await ctx.storage.getUrl(photo) : null,
      thumbUrl: thumb ? await ctx.storage.getUrl(thumb) : null,
      age: age(person.birthDate),
      lastChange: { at: person.updatedAt, by: changerHere ? changer?.name || changer?.email || "" : null },
      canEdit: (CAN.registerPlayers as readonly Role[]).includes(access.membership.role),
      canDelete: (CAN.deletePlayers as readonly Role[]).includes(access.membership.role),
    };
  },
});
