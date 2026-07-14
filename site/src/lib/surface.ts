export type Surface = "junji" | "yokai" | "docs" | "tengu";

export const SURFACE_ORDER: Surface[] = ["junji", "yokai", "docs", "tengu"];

export function surfaceFromPath(pathname: string): Surface {
  if (pathname.startsWith("/yokai")) return "yokai";
  if (pathname.startsWith("/docs")) return "docs";
  if (pathname.startsWith("/tengu")) return "tengu";
  return "junji";
}
