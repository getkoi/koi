import { ScrollArea } from "@base-ui/react/scroll-area";
import { DocsNavTree } from "./DocsNavTree";
import type { DocsNavData } from "./nav-types";

export default function DocsSidebar({ current, sections }: DocsNavData) {
  return (
    <div className="flex h-full min-h-0 flex-1 flex-col">
      <ScrollArea.Root className="min-h-0 flex-1">
        <ScrollArea.Viewport className="h-full overscroll-contain" data-docs-nav-scroll>
          <DocsNavTree current={current} sections={sections} />
        </ScrollArea.Viewport>
        <ScrollArea.Scrollbar className="flex w-1 justify-center bg-transparent">
          <ScrollArea.Thumb className="w-1 rounded-[2px] bg-steel" />
        </ScrollArea.Scrollbar>
      </ScrollArea.Root>
    </div>
  );
}
