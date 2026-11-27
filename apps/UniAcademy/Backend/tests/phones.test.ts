// Phone numbers: typed the way they're written at home in the academy's
// country, kept in full international form (+966…), shown back at home form.
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { phonePattern, phoneSearchText, showPhone, toE164, waDigits } from "../convex/phones.ts";

describe("phone numbers", () => {
  it("keeps a number typed at home in full international form", () => {
    assert.deepEqual(toE164("0512345678", "SA"), { e164: "+966512345678" });
    assert.deepEqual(toE164("051 234 5678", "SA"), { e164: "+966512345678" });
    assert.deepEqual(toE164("0791234567", "JO"), { e164: "+962791234567" });
    assert.deepEqual(toE164("51234567", "KW"), { e164: "+96551234567" }, "Kuwait writes no leading 0");
    assert.deepEqual(toE164("", "SA"), { e164: null });
  });

  it("refuses a wrong number, or one without its 0", () => {
    assert.equal(toE164("05123456789", "SA").problem, "invalid");
    assert.equal(toE164("051234567", "SA").problem, "invalid");
    assert.equal(toE164("05123abc78", "SA").problem, "invalid");
    assert.equal(toE164("512345678", "SA").problem, "needsZero");
  });

  it("takes a number from another country written in full", () => {
    assert.deepEqual(toE164("+44 7400 123456", "SA"), { e164: "+447400123456" });
    assert.deepEqual(toE164("00447400123456", "SA"), { e164: "+447400123456" });
    assert.deepEqual(toE164("+447400123456", undefined), { e164: "+447400123456" });
    assert.equal(toE164("+123", "SA").problem, "invalid");
  });

  it("needs the academy's country for a number typed at home", () => {
    assert.equal(toE164("0512345678", undefined).problem, "needsCountry");
  });

  it("shows numbers at home form when they're from the academy's country", () => {
    assert.equal(showPhone("+966512345678", "SA").replace(/\D/g, ""), "0512345678");
    assert.equal(showPhone("+447400123456", "SA").replace(/\s/g, ""), "+447400123456");
    assert.equal(showPhone("not a number", "SA"), "not a number");
  });

  it("shows how a number is written, without a made-up number", () => {
    assert.match(phonePattern("SY") ?? "", /^09x[x ]+$/);
    assert.match(phonePattern("SA") ?? "", /^05[x ]+$/);
    assert.match(phonePattern("KW") ?? "", /^[x ]+$/, "no 0: no digit is the same for all");
    assert.equal(phonePattern(undefined), undefined);
  });

  it("makes WhatsApp links and search text", () => {
    assert.equal(waDigits("+966512345678", "SA"), "966512345678");
    assert.equal(waDigits("0512345678", "SA"), "966512345678", "older numbers kept as typed");
    assert.ok(phoneSearchText("+966512345678").replace(/\D/g, "").includes("0512345678"));
  });
});
