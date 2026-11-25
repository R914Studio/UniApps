// Keys for spotting that a new registration is a person already in
// UniAcademy (docs/specification.md §5.4). They ignore case, spacing, Arabic
// letter variants and diacritics, and phone formatting, so "Ahmed  Ali" and
// "ahmed ali", or "أحمد" and "احمد", or "+966 55 123 4567" and "0551234567",
// give the same key.

/** Arabic and Latin letters folded to one plain form. */
export function foldText(s: string): string {
  return s
    .normalize("NFKD")
    .replace(/[̀-ͯ]/g, "") // Latin accents
    .replace(/[ً-ٰٟـ]/g, "") // Arabic diacritics, dagger alif, tatweel
    .replace(/[إأآٱ]/g, "ا")
    .replace(/ة/g, "ه")
    .replace(/ى/g, "ي")
    .replace(/ؤ/g, "و")
    .replace(/ئ/g, "ي")
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim();
}

/** First + last name with the date of birth, e.g. "ahmed ali|2014-03-09". */
export function nameBirthKey(first: string, last: string, birthDate: string): string | null {
  const name = foldText(`${first} ${last}`);
  return name && birthDate ? `${name}|${birthDate}` : null;
}

/** The last 9 digits of a phone number (so country codes and leading 0s don't matter). */
export function phoneKey(phone: string | undefined): string | null {
  const digits = (phone ?? "").replace(/\D/g, "");
  return digits.length >= 7 ? digits.slice(-9) : null;
}

/** ID / passport number: letters and digits only, upper case. */
export function idKey(id: string | undefined): string | null {
  const k = (id ?? "").toUpperCase().replace(/[^A-Z0-9]/g, "");
  return k.length >= 4 ? k : null;
}

export type Keys = { kind: "id" | "namebirth" | "phone"; key: string }[];

export function keysFor(p: {
  firstName: string;
  lastName: string;
  birthDate: string;
  idNumber?: string;
  phone?: string;
  guardians?: { phone?: string }[];
}): Keys {
  const out: Keys = [];
  const id = idKey(p.idNumber);
  if (id) out.push({ kind: "id", key: id });
  const nb = nameBirthKey(p.firstName, p.lastName, p.birthDate);
  if (nb) out.push({ kind: "namebirth", key: nb });
  const phones = new Set([p.phone, ...(p.guardians ?? []).map((g) => g.phone)].map(phoneKey).filter((k): k is string => !!k));
  for (const ph of phones) out.push({ kind: "phone", key: ph });
  return out;
}
