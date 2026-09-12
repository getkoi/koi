export type Hour = "yoru" | "yoi" | "asa" | "hiru";

export const HOURS: readonly Hour[] = ["yoru", "yoi", "asa", "hiru"];

export type Variant = "default" | "accent" | "ghost" | "outline" | "destructive";
export type Status =
  | "neutral"
  | "accent"
  | "jade"
  | "amber"
  | "blood"
  | "plan"
  | "tool"
  | "file"
  | "judge";
export type Surface = "frame" | "notch";
export type Size = "sm" | "md" | "lg";

export function isHour(value: string | null | undefined): value is Hour {
  return HOURS.includes(value as Hour);
}
