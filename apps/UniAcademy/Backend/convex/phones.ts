// Phone numbers (libphonenumber-js, Google's phone rules for every country).
//
// Stored in full international form (E.164: +966512345678), so a number means
// the same thing to every academy a person is in, whatever its country.
// People type and read them the way they're written at home, using the
// academy's country (Settings): 0512345678 in Saudi Arabia. A number from
// another country is typed in full, starting with + or 00.
import { getCountries, getExampleNumber, parsePhoneNumberFromString, type CountryCode } from "libphonenumber-js/max";
import examples from "libphonenumber-js/mobile/examples";

/** Every country code (ISO 3166, as stored in academies.country). */
export const COUNTRY_CODES: readonly string[] = getCountries();

export function isCountry(code: string | undefined): code is CountryCode {
  return !!code && (COUNTRY_CODES as string[]).includes(code);
}

/** Why a typed number can't be kept. */
export type PhoneProblem = "invalid" | "needsZero" | "needsCountry";

/**
 * A typed number in full international form, or why it can't be. Empty is
 * fine (null, no problem). Without the academy's country only full numbers
 * (+… or 00…) can be understood.
 */
export function toE164(raw: string, country: string | undefined): { e164: string | null; problem?: PhoneProblem } {
  const s = raw.trim();
  if (!s) return { e164: null };
  const full = s.startsWith("+") || s.replace(/[\s\-().]/g, "").startsWith("00");
  if (!full && !isCountry(country)) return { e164: null, problem: "needsCountry" };
  const typed = full && !s.startsWith("+") ? "+" + s.replace(/[\s\-().]/g, "").slice(2) : s;
  const p = parsePhoneNumberFromString(typed, isCountry(country) ? country : undefined);
  if (!p || !p.isValid()) return { e164: null, problem: "invalid" };
  // Written at home, it starts with 0 where the country writes it so.
  if (!full && p.formatNational().replace(/\D/g, "").startsWith("0") && !typed.replace(/\D/g, "").startsWith("0")) {
    return { e164: null, problem: "needsZero" };
  }
  return { e164: p.number };
}

/** Whether a typed number can be kept (empty counts as fine). */
export function phoneOk(raw: string, country: string | undefined): boolean {
  return !toE164(raw, country).problem;
}

/**
 * How to show a stored number: as written at home when it's from the
 * academy's country, in full otherwise. Anything that isn't a number (an
 * older entry) is shown as it is.
 */
export function showPhone(stored: string, country: string | undefined): string {
  const p = stored.startsWith("+") ? parsePhoneNumberFromString(stored) : undefined;
  if (!p) return stored;
  return p.country === country ? p.formatNational() : p.formatInternational();
}

/** The digits after the +, for wa.me links (country code included). */
export function waDigits(stored: string, country: string | undefined): string {
  const { e164 } = toE164(stored, country);
  return (e164 ?? stored).replace(/\D/g, "");
}

/** A tel: link target. */
export function telTarget(stored: string, country: string | undefined): string {
  return toE164(stored, country).e164 ?? stored.replace(/[^\d+]/g, "");
}

/**
 * How a mobile number of the country is written at home, with only its first
 * digits and x for the rest: 09xx xxx xxx in Syria.
 */
export function phonePattern(country: string | undefined): string | undefined {
  const sample = isCountry(country) ? getExampleNumber(country, examples)?.formatNational() : undefined;
  if (!sample) return undefined;
  // The leading 0 and the next digit. Where there's no 0, mobile numbers
  // start with different digits: all x.
  let keep = sample.replace(/\D/g, "").startsWith("0") ? 2 : 0;
  return sample.replace(/\d/g, (d) => (keep-- > 0 ? d : "x"));
}

/** For search: the stored number and its digits as written at home. */
export function phoneSearchText(stored: string | undefined): string {
  if (!stored) return "";
  const p = stored.startsWith("+") ? parsePhoneNumberFromString(stored) : undefined;
  return p ? `${p.number} ${p.formatNational()}` : stored;
}
