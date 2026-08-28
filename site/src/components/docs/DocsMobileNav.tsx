import { Drawer } from "@base-ui/react/drawer";
import { ScrollArea } from "@base-ui/react/scroll-area";
import type { ReactNode } from "react";
import { MenuIcon } from "../../icons/docs/pixels";
import { DocsNavTree } from "./DocsNavTree";
import type { DocsNavData } from "./nav-types";

type Props = DocsNavData & { children?: ReactNode };

export default function DocsMobileNav({ current, currentLabel, sections, children }: Props) {
  return (
    <Drawer.Root swipeDirection="left">
      <Drawer.Trigger className="mb-5 flex min-h-11 w-full items-center gap-3 rounded-[2px] border border-line bg-charcoal/55 px-3.5 py-2.5 text-left font-mono text-[0.84rem] text-fog">
        <MenuIcon className="size-4 shrink-0" />
        <span>
          {currentLabel}
          <span className="text-ash"> · menu</span>
        </span>
      </Drawer.Trigger>
      <Drawer.Portal>
        <Drawer.Backdrop className="fixed inset-0 z-[70] bg-void/70 transition-opacity duration-200 data-ending-style:opacity-0 data-starting-style:opacity-0" />
        <Drawer.Viewport className="fixed inset-0 z-[71] flex justify-start">
          <Drawer.Popup
            className="flex h-full w-[min(20rem,90vw)] flex-col border-r border-line bg-obsidian pt-[env(safe-area-inset-top)] outline-none transition-transform duration-200 ease-out data-ending-style:-translate-x-full data-starting-style:-translate-x-full motion-reduce:transition-none"
          >
            <div className="flex items-center justify-between gap-3 border-b border-line px-3 py-3">
              <Drawer.Title className="font-mono text-[0.84rem] text-bone">
                Documentation
              </Drawer.Title>
              <Drawer.Description className="sr-only">
                Section list and search for the documentation reading room.
              </Drawer.Description>
              <Drawer.Close className="inline-flex min-h-11 min-w-11 items-center justify-center rounded-[2px] border border-line font-mono text-[0.72rem] text-fog hover:border-accent-line hover:text-bone">
                Close
              </Drawer.Close>
            </div>
            <ScrollArea.Root className="min-h-0 flex-1">
              <ScrollArea.Viewport className="h-full px-3 py-3">
                {children ? <div className="mb-4">{children}</div> : null}
                <DocsNavTree current={current} sections={sections} />
              </ScrollArea.Viewport>
              <ScrollArea.Scrollbar className="flex w-1 justify-center bg-transparent">
                <ScrollArea.Thumb className="w-1 rounded-[2px] bg-steel" />
              </ScrollArea.Scrollbar>
            </ScrollArea.Root>
          </Drawer.Popup>
        </Drawer.Viewport>
      </Drawer.Portal>
    </Drawer.Root>
  );
}
