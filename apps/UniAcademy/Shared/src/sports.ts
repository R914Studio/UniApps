// What the "Sport details" of a player look like for each sport: suggested
// positions, whether the preferred foot or hand matters, whether players have
// shirt numbers, and the sport's own extra field (belt, stroke, event…).

type ExtraField = { label: { en: string; ar: string }; options?: { en: string; ar: string }[] };

export type SportForm = {
  positions: { en: string; ar: string }[];
  side: "foot" | "hand" | null;
  jersey: boolean;
  extra: ExtraField | null;
};

const p = (en: string, ar: string) => ({ en, ar });

const BELTS = [p("White", "أبيض"), p("Yellow", "أصفر"), p("Orange", "برتقالي"), p("Green", "أخضر"), p("Blue", "أزرق"), p("Purple", "بنفسجي"), p("Brown", "بني"), p("Red", "أحمر"), p("Black", "أسود")];

const FORMS: Record<string, SportForm> = {
  football: {
    positions: [p("Goalkeeper", "حارس مرمى"), p("Defender", "مدافع"), p("Midfielder", "لاعب وسط"), p("Forward", "مهاجم")],
    side: "foot", jersey: true, extra: null,
  },
  futsal: { positions: [p("Goalkeeper", "حارس مرمى"), p("Defender", "مدافع"), p("Winger", "جناح"), p("Pivot", "محور")], side: "foot", jersey: true, extra: null },
  basketball: {
    positions: [p("Point guard", "صانع ألعاب"), p("Shooting guard", "مدافع مسدد"), p("Small forward", "جناح صغير"), p("Power forward", "جناح قوي"), p("Center", "لاعب ارتكاز")],
    side: "hand", jersey: true, extra: null,
  },
  volleyball: {
    positions: [p("Setter", "معد"), p("Outside hitter", "ضارب خارجي"), p("Opposite", "ضارب مقابل"), p("Middle blocker", "حائط صد أوسط"), p("Libero", "ليبرو")],
    side: "hand", jersey: true, extra: null,
  },
  handball: {
    positions: [p("Goalkeeper", "حارس مرمى"), p("Wing", "جناح"), p("Back", "ظهير"), p("Centre back", "ظهير أوسط"), p("Pivot", "دائرة")],
    side: "hand", jersey: true, extra: null,
  },
  hockey: { positions: [p("Goalkeeper", "حارس مرمى"), p("Defender", "مدافع"), p("Midfielder", "لاعب وسط"), p("Forward", "مهاجم")], side: "hand", jersey: true, extra: null },
  rugby: { positions: [p("Forward", "مهاجم"), p("Back", "ظهير")], side: "foot", jersey: true, extra: null },
  cricket: { positions: [p("Batter", "ضارب"), p("Bowler", "رامٍ"), p("All-rounder", "متعدد المهارات"), p("Wicket-keeper", "حارس الويكيت")], side: "hand", jersey: true, extra: null },
  tennis: { positions: [], side: "hand", jersey: false, extra: { label: p("Plays", "يلعب"), options: [p("Singles", "فردي"), p("Doubles", "زوجي"), p("Both", "كلاهما")] } },
  padel: { positions: [p("Left side", "الجهة اليسرى"), p("Right side", "الجهة اليمنى")], side: "hand", jersey: false, extra: null },
  badminton: { positions: [], side: "hand", jersey: false, extra: { label: p("Plays", "يلعب"), options: [p("Singles", "فردي"), p("Doubles", "زوجي"), p("Both", "كلاهما")] } },
  "table-tennis": { positions: [], side: "hand", jersey: false, extra: { label: p("Grip", "المسكة"), options: [p("Shakehand", "مصافحة"), p("Penhold", "قلم")] } },
  swimming: {
    positions: [], side: null, jersey: false,
    extra: { label: p("Main stroke", "السباحة الرئيسية"), options: [p("Freestyle", "حرة"), p("Backstroke", "ظهر"), p("Breaststroke", "صدر"), p("Butterfly", "فراشة"), p("Medley", "متنوعة")] },
  },
  athletics: {
    positions: [], side: null, jersey: false,
    extra: { label: p("Main event", "المسابقة الرئيسية"), options: [p("Sprints", "عدو سريع"), p("Middle distance", "مسافات متوسطة"), p("Long distance", "مسافات طويلة"), p("Hurdles", "حواجز"), p("Jumps", "وثب"), p("Throws", "رمي")] },
  },
  gymnastics: { positions: [], side: null, jersey: false, extra: { label: p("Discipline", "التخصص"), options: [p("Artistic", "فني"), p("Rhythmic", "إيقاعي"), p("Trampoline", "ترامبولين")] } },
  karate: { positions: [], side: null, jersey: false, extra: { label: p("Belt", "الحزام"), options: BELTS } },
  taekwondo: { positions: [], side: null, jersey: false, extra: { label: p("Belt", "الحزام"), options: BELTS } },
  judo: { positions: [], side: null, jersey: false, extra: { label: p("Belt", "الحزام"), options: BELTS } },
  boxing: { positions: [], side: "hand", jersey: false, extra: { label: p("Weight class", "فئة الوزن") } },
  other: { positions: [], side: null, jersey: true, extra: null },
};

export function sportForm(sport: string): SportForm {
  return FORMS[sport] ?? FORMS.other;
}

// ---------------------------------------------------------------- evaluations

const GENERAL = [
  p("Speed", "السرعة"), p("Agility", "الرشاقة"), p("Stamina", "التحمل"), p("Strength", "القوة"), p("Flexibility", "المرونة"),
  p("Coordination", "التوافق الحركي"), p("Technique", "المهارة الفنية"), p("Tactical awareness", "الوعي التكتيكي"),
  p("Teamwork", "العمل الجماعي"), p("Discipline", "الانضباط"), p("Attitude", "السلوك"), p("Concentration", "التركيز"),
];

const BALL_FOOT = [p("Ball control", "التحكم بالكرة"), p("Passing", "التمرير"), p("Shooting", "التسديد"), p("Dribbling", "المراوغة"), p("Heading", "ضربات الرأس"), p("Weak foot", "القدم الضعيفة"), p("Positioning", "التمركز")];
const BALL_HAND = [p("Shooting", "التصويب"), p("Passing", "التمرير"), p("Ball handling", "التحكم بالكرة"), p("Defense", "الدفاع"), p("Positioning", "التمركز")];
const RACKET = [p("Forehand", "الضربة الأمامية"), p("Backhand", "الضربة الخلفية"), p("Serve", "الإرسال"), p("Footwork", "حركة القدمين"), p("Net play", "اللعب على الشبكة")];
const MARTIAL = [p("Kata", "الكاتا"), p("Sparring", "القتال"), p("Kicks", "الركلات"), p("Punches", "اللكمات"), p("Balance", "التوازن"), p("Reaction time", "سرعة رد الفعل")];

const EVAL: Record<string, { en: string; ar: string }[]> = {
  football: BALL_FOOT, futsal: BALL_FOOT, rugby: [p("Tackling", "الالتحام"), p("Passing", "التمرير"), p("Kicking", "الركل")],
  basketball: [...BALL_HAND, p("Rebounding", "المتابعة"), p("Dribbling", "المراوغة")], handball: BALL_HAND, hockey: BALL_HAND,
  volleyball: [p("Serve", "الإرسال"), p("Reception", "الاستقبال"), p("Setting", "الإعداد"), p("Spike", "الضرب الساحق"), p("Block", "حائط الصد")],
  tennis: RACKET, padel: RACKET, badminton: RACKET, "table-tennis": RACKET,
  swimming: [p("Starts", "البدايات"), p("Turns", "الدورانات"), p("Breathing", "التنفس"), p("Kick", "ضربات الرجلين"), p("Stroke technique", "تقنية السباحة")],
  athletics: [p("Start", "الانطلاق"), p("Acceleration", "التسارع"), p("Running form", "أسلوب الجري"), p("Explosive power", "القوة الانفجارية")],
  gymnastics: [p("Balance", "التوازن"), p("Execution", "الأداء"), p("Landing", "الهبوط"), p("Artistry", "الجانب الفني")],
  karate: MARTIAL, taekwondo: MARTIAL, judo: [p("Throws", "الرميات"), p("Groundwork", "القتال الأرضي"), p("Grips", "المسكات"), p("Balance", "التوازن")],
  boxing: [p("Footwork", "حركة القدمين"), p("Punching", "اللكمات"), p("Defense", "الدفاع"), p("Reaction time", "سرعة رد الفعل")],
  cricket: [p("Batting", "الضرب"), p("Bowling", "الرمي"), p("Fielding", "الالتقاط")],
};

/** Usual things to evaluate in `sport`: the sport's own first, then general ones. */
export function evalSuggestions(sport: string): { en: string; ar: string }[] {
  return [...(EVAL[sport] ?? []), ...GENERAL];
}
