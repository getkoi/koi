// The header's language and mobile menus. Base UI's Menu and its
// positioning library are most of a page's JavaScript, so Shell.tsx loads
// this file only when a reader reaches for a menu.
import { Menu } from "@base-ui/react/menu";
import { useEffect, useRef, useState, type ReactNode } from "react";

export type NavItem = {
  key: string;
  href: string;
  content: ReactNode;
  hrefLang?: string;
  lang?: string;
  external?: boolean;
  // Opens in a new tab.
  newTab?: boolean;
};

export default function NavMenu({
  label,
  trigger,
  style,
  items,
  open,
  focus,
}: {
  label: string;
  trigger: ReactNode;
  style: string;
  items: NavItem[];
  // Counts clicks on the stand-in; each one asks the menu to open.
  open: number;
  focus: boolean;
}) {
  const button = useRef<HTMLButtonElement>(null);
  const [shown, setShown] = useState(false);
  // This trigger replaces the stand-in button: keep the keyboard on it, and
  // open once the click that loaded it has finished.
  useEffect(() => {
    if (focus) button.current?.focus();
  }, [focus]);
  useEffect(() => {
    if (open) setShown(true);
  }, [open]);
  return (
    <Menu.Root open={shown} onOpenChange={setShown}>
      <Menu.Trigger
        ref={button}
        className={"nav-control " + style}
        aria-label={label}
      >
        {trigger}
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Positioner sideOffset={8} align="end" className="popover-layer">
          <Menu.Popup className="popup">
            {items.map(({ key, href, content, hrefLang, lang, external, newTab }) => (
              <Menu.LinkItem
                key={key}
                href={href}
                hrefLang={hrefLang}
                lang={lang}
                closeOnClick={!external || newTab}
                {...(newTab && { target: "_blank", rel: "noopener noreferrer" })}
              >
                {content}
              </Menu.LinkItem>
            ))}
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  );
}
