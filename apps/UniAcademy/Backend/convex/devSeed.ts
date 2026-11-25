// Test data for trying UniAcademy locally: random players with Arabic names.
// Internal (not callable from the app), and refused unless the backend is a
// local development one (TRUST_UNVERIFIED_EMAILS=true). Run with:
//   npx convex run devSeed:addTestPlayers '{"academyId":"…","count":30}'
import { v } from "convex/values";
import { internalMutation } from "./_generated/server";
import { keysFor } from "./match";
import { fail } from "./model";
import { nextNumber, setKeys } from "./players";

const BOYS = ["محمد", "أحمد", "عمر", "علي", "يوسف", "خالد", "حسن", "إبراهيم", "سامر", "كريم", "زيد", "مازن", "طارق", "فادي", "رامي", "وسيم", "أنس", "باسل", "مهند", "جود", "آدم", "تيم", "ليث", "قصي", "معاذ", "حمزة", "عبدالله", "نزار", "ورد", "سليم"];
const GIRLS = ["سارة", "لين", "ريم", "نور", "جنى", "تالا", "ميرا", "يارا", "لمى", "رنا", "هيا", "جوري"];
const FAMILIES = ["الحلبي", "الشامي", "الحمصي", "العلي", "الخطيب", "النجار", "الحداد", "القاسم", "الأحمد", "السيد", "العمر", "الزعبي", "المصري", "الدمشقي", "الحسيني", "الرفاعي", "العطار", "الصباغ", "الكردي", "الجابر"];
const FATHERS = ["أحمد", "محمد", "خالد", "مصطفى", "سمير", "عماد", "وائل", "بسام", "ماهر", "نبيل", "رياض", "هشام", "جمال", "عادل", "فراس"];
const MOTHERS = ["هدى", "منى", "رشا", "سوزان", "لينا", "رهف", "عبير", "ديما", "سلمى", "غادة"];
const POSITIONS = ["حارس مرمى", "مدافع", "مدافع", "لاعب وسط", "لاعب وسط", "لاعب وسط", "مهاجم", "مهاجم"];
const BLOOD = ["O+", "O+", "A+", "A+", "B+", "AB+", "O-", "A-"];
const ALLERGIES = ["الفول السوداني", "الغبار", "البنسلين", "حبوب اللقاح"];
const CONDITIONS = ["ربو خفيف", "حساسية موسمية"];
const NOTES = ["سريع ومثابر في التدريب.", "يحتاج إلى تحسين اللياقة.", "قائد جيد داخل الملعب.", "منضبط ويحضر في الوقت.", "موهبة واعدة، يُنصح بمتابعته."];

export const addTestPlayers = internalMutation({
  args: { academyId: v.id("academies"), count: v.number() },
  handler: async (ctx, { academyId, count }) => {
    if (process.env.TRUST_UNVERIFIED_EMAILS !== "true") fail("NOT_DEV", "Test data only on a local development backend.");
    const academy = await ctx.db.get(academyId);
    if (!academy) fail("NOT_FOUND", "No such academy.");
    let seed = (Date.now() % 2147483647) || 1;
    const rand = () => (seed = (seed * 48271) % 2147483647) / 2147483647;
    const pick = <T>(a: T[]) => a[Math.floor(rand() * a.length)];
    const pad = (n: number, w = 2) => String(n).padStart(w, "0");
    const phone = () => `+963 9${Math.floor(rand() * 10)}${Math.floor(rand() * 10)} ${pad(Math.floor(rand() * 1000), 3)} ${pad(Math.floor(rand() * 1000), 3)}`;
    const thisYear = new Date().getUTCFullYear();
    const usedJersey = new Set<number>();
    const made = [];
    for (let i = 0; i < count; i++) {
      const girl = rand() < 0.2;
      const first = pick(girl ? GIRLS : BOYS);
      const father = pick(FATHERS);
      const family = pick(FAMILIES);
      const age = 7 + Math.floor(rand() * 11); // 7 to 17
      const birthDate = `${thisYear - age}-${pad(1 + Math.floor(rand() * 12))}-${pad(1 + Math.floor(rand() * 28))}`;
      const fatherPhone = phone();
      const guardians = [{ name: `${father} ${family}`, relation: "الأب", phone: fatherPhone }];
      if (rand() < 0.5) guardians.push({ name: `${pick(MOTHERS)} ${pick(FAMILIES)}`, relation: "الأم", phone: phone() });
      const now = Date.now();
      const personId = await ctx.db.insert("people", {
        firstName: first,
        middleName: father,
        lastName: family,
        birthDate,
        gender: girl ? "female" : "male",
        nationality: "سوري",
        phone: age >= 14 && rand() < 0.5 ? phone() : undefined,
        guardians,
        medical: {
          bloodType: rand() < 0.8 ? pick(BLOOD) : undefined,
          allergies: rand() < 0.15 ? pick(ALLERGIES) : undefined,
          conditions: rand() < 0.08 ? pick(CONDITIONS) : undefined,
        },
        createdAt: now,
        updatedAt: now,
        updatedBy: academy.ownerId,
      });
      await setKeys(ctx, personId, keysFor({ firstName: first, lastName: family, birthDate, guardians }));
      let jersey = 1 + Math.floor(rand() * 30);
      while (usedJersey.has(jersey) && usedJersey.size < 30) jersey = 1 + Math.floor(rand() * 30);
      usedJersey.add(jersey);
      const height = Math.round(115 + (age - 7) * 6.5 + (rand() * 10 - 5));
      const weight = Math.round(22 + (age - 7) * 4.2 + (rand() * 6 - 3));
      const regNumber = await nextNumber(ctx, (await ctx.db.get(academyId))!);
      const joined = `${thisYear - Math.floor(rand() * 3)}-${pad(1 + Math.floor(rand() * 10))}-${pad(1 + Math.floor(rand() * 28))}`;
      await ctx.db.insert("registrations", {
        academyId,
        personId,
        regNumber,
        joinDate: joined,
        sport: {
          position: pick(POSITIONS),
          side: rand() < 0.75 ? "right" : rand() < 0.8 ? "left" : "both",
          jersey,
          heightCm: height,
          weightKg: weight,
          level: pick(["beginner", "beginner", "intermediate", "intermediate", "advanced", "elite"] as const),
        },
        notes: rand() < 0.3 ? pick(NOTES) : undefined,
        archivedAt: rand() < 0.1 ? now : undefined,
        createdAt: now + i,
        updatedAt: now,
      });
      made.push(`${regNumber} ${first} ${father} ${family}`);
    }
    return made;
  },
});
