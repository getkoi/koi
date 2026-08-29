import type { ReactNode } from "react";
import { Drawer } from "../../dotto/react/drawer";
import { ScrollArea } from "../../dotto/react/scroll-area";
import { MenuIcon } from "../../icons/docs/pixels";
import { DocsNavTree } from "./DocsNavTree";
import type { DocsNavData } from "./nav-types";

type Props = DocsNavData & { children?: ReactNode };

export default function DocsMobileNav({ current, currentLabel, sections, children }: Props) {
  return (
    <Drawer.Root swipeDirection="left">
      <Drawer.Trigger>
        <MenuIcon className="size-4 shrink-0" />
        <span>
          {currentLabel}
          <span className="text-fog"> · menu</span>
        </span>
      </Drawer.Trigger>
      <Drawer.Portal>
        <Drawer.Backdrop />
        <Drawer.Viewport>
          <Drawer.Popup>
            <div className="flex items-center justify-between gap-3 border-b border-line px-3 py-3">
              <Drawer.Title>Documentation</Drawer.Title>
              <Drawer.Description className="sr-only">
                Section list and search for the documentation reading room.
              </Drawer.Description>
              <Drawer.Close>Close</Drawer.Close>
            </div>
            <ScrollArea.Root>
              <ScrollArea.Viewport className="h-full px-3 py-3">
                {children ? <div className="mb-4">{children}</div> : null}
                <DocsNavTree current={current} sections={sections} />
              </ScrollArea.Viewport>
              <ScrollArea.Scrollbar>
                <ScrollArea.Thumb />
              </ScrollArea.Scrollbar>
            </ScrollArea.Root>
          </Drawer.Popup>
        </Drawer.Viewport>
      </Drawer.Portal>
    </Drawer.Root>
  );
}
