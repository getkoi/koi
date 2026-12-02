import { Link } from "@tanstack/react-router";
import type { AnchorHTMLAttributes, ComponentProps } from "react";
import { sections, type Page, type Language } from "../lib/i18n";

type Props = Omit<AnchorHTMLAttributes<HTMLAnchorElement>, "href"> & {
  activeOptions?: ComponentProps<typeof Link>["activeOptions"];
  lang: Language;
  page: Page;
};
export function PageLink({ lang, page, ...props }: Props) {
  return <Link {...props} to={sections[page]} params={{ locale: lang }} />;
}
