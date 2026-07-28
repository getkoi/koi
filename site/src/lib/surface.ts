export type Surface = "koi" | "junji" | "yokai" | "docs" | "tengu";

export const SURFACE_ORDER: Surface[] = ["koi", "junji", "yokai", "docs", "tengu"];

export function surfaceFromPath(pathname: string): Surface {
  if (pathname === "/junji" || pathname.startsWith("/junji/")) return "junji";
  if (pathname.startsWith("/yokai")) return "yokai";
  if (pathname.startsWith("/docs")) return "docs";
  if (pathname.startsWith("/tengu")) return "tengu";
  if (pathname === "/" || pathname === "") return "koi";
  return "koi";
}
