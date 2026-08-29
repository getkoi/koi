import { ScrollArea } from "../../dotto/react/scroll-area";
import { DocsNavTree } from "./DocsNavTree";
import type { DocsNavData } from "./nav-types";

export default function DocsSidebar({ current, sections }: DocsNavData) {
  return (
    <div className="flex h-full min-h-0 flex-1 flex-col">
      <ScrollArea.Root>
        <ScrollArea.Viewport data-docs-nav-scroll>
          <DocsNavTree current={current} sections={sections} />
        </ScrollArea.Viewport>
        <ScrollArea.Scrollbar>
          <ScrollArea.Thumb />
        </ScrollArea.Scrollbar>
      </ScrollArea.Root>
    </div>
  );
}
