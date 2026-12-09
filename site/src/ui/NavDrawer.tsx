// The phone's menu: a sheet that rises from the bottom edge, within reach of
// a thumb, and is swiped down or tapped away. Like NavMenu.tsx, Shell.tsx
// loads this file only when a reader reaches for the menu.
import { Drawer } from "@base-ui/react/drawer";
import { useEffect, useRef, useState, type ReactNode } from "react";
import type { NavItem } from "./NavMenu";

export default function NavDrawer({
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
  // Counts clicks on the stand-in; each one asks the drawer to open.
  open: number;
  focus: boolean;
}) {
  const button = useRef<HTMLButtonElement>(null);
  const [shown, setShown] = useState(false);
  useEffect(() => {
    if (focus) button.current?.focus();
  }, [focus]);
  useEffect(() => {
    if (open) setShown(true);
  }, [open]);
  return (
    <Drawer.Root open={shown} onOpenChange={setShown}>
      <Drawer.Trigger
        ref={button}
        className={"nav-control " + style}
        aria-label={label}
      >
        {trigger}
      </Drawer.Trigger>
      <Drawer.Portal>
        <Drawer.Backdrop className="drawer-backdrop" />
        <Drawer.Viewport className="drawer-viewport">
          <Drawer.Popup className="drawer">
            <div className="drawer-handle" aria-hidden="true" />
            <Drawer.Content>
              <Drawer.Title className="drawer-title">{label}</Drawer.Title>
              <nav aria-label={label}>
                {items.map(({ key, href, content, hrefLang, lang, external, newTab }) => (
                  <a
                    key={key}
                    href={href}
                    hrefLang={hrefLang}
                    lang={lang}
                    onClick={() => (external && !newTab) || setShown(false)}
                    {...(newTab && { target: "_blank", rel: "noopener noreferrer" })}
                  >
                    {content}
                  </a>
                ))}
              </nav>
            </Drawer.Content>
          </Drawer.Popup>
        </Drawer.Viewport>
      </Drawer.Portal>
    </Drawer.Root>
  );
}
