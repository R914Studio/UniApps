// The columns the players table can show, after the name and photo (always
// first). Each academy picks which ones and in what order (Settings); on
// narrower screens the ones at the end of its list are hidden first.
export const PLAYER_COLUMNS = [
  "regNumber",
  "otherName",
  "age",
  "birthDate",
  "gender",
  "teams",
  "position",
  "jersey",
  "side",
  "level",
  "extra",
  "heightCm",
  "weightKg",
  "nationality",
  "phone",
  "guardian",
  "joinDate",
] as const;

export type PlayerColumn = (typeof PLAYER_COLUMNS)[number];

export const DEFAULT_PLAYER_COLUMNS: PlayerColumn[] = ["regNumber", "age", "birthDate", "teams", "position", "jersey", "guardian"];

export function isPlayerColumn(x: string): x is PlayerColumn {
  return (PLAYER_COLUMNS as readonly string[]).includes(x);
}
