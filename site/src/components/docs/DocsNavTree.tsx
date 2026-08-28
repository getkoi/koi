import { Collapsible } from "@base-ui/react/collapsible";
import type { ComponentType } from "react";
import {
  BookMark,
  BoxIcon,
  FoxIcon,
  GateIcon,
  HashIcon,
  LanternIcon,
  LeafIcon,
  PagesIcon,
} from "../../icons/docs/pixels";
import type { DocsNavSectionData } from "./nav-types";

const SECTION_ICONS: Record<string, ComponentType<{ className?: string }>> = {
  start: LanternIcon,
  junji: PagesIcon,
  yokai: FoxIcon,
  sensors: GateIcon,
  sandbox: BoxIcon,
  reference: HashIcon,
};

const linkClass =
  "flex min-h-11 items-center gap-2 rounded-[2px] border border-transparent px-2 py-1.5 font-mono text-[0.84rem] text-fog no-underline transition-colors hover:bg-charcoal/70 hover:text-bone aria-[current=page]:border-accent-line aria-[current=page]:bg-accent-soft aria-[current=page]:text-accent aria-[current=page]:shadow-[2px_2px_0_color-mix(in_srgb,var(--accent)_18%,transparent)]";

function sectionContains(section: DocsNavSectionData, current: string) {
  return section.entries.some((entry) => entry.id === current);
}

export function DocsNavTree({
  current,
  sections,
}: {
  current: string;
  sections: DocsNavSectionData[];
}) {
  const overviewCurrent = current === "home";

  return (
    <nav className="docs-nav flex min-h-0 flex-1 flex-col" aria-label="Documentation">
      <a
        className={`${linkClass} mb-3 dither-link`}
        href="/docs"
        aria-current={overviewCurrent ? "page" : undefined}
      >
        <BookMark className="size-6 shrink-0" />
        <span>Documentation</span>
      </a>
      <div className="flex min-h-0 flex-1 flex-col gap-1">
        {sections.map((section) => {
          const Icon = SECTION_ICONS[section.id] ?? LeafIcon;
          const open = sectionContains(section, current);
          return (
            <Collapsible.Root key={section.id} defaultOpen={open} className="p-0">
              <Collapsible.Trigger className="flex min-h-11 w-full items-center gap-2 rounded-[2px] border border-transparent px-2 py-1.5 text-left font-mono text-[0.72rem] font-medium tracking-[0.08em] text-ash uppercase hover:bg-charcoal/70 hover:text-bone data-panel-open:text-bone">
                <Icon className="size-4 shrink-0" />
                <span className="flex-1 normal-case tracking-normal text-[0.84rem] text-fog">
                  {section.label}
                </span>
              </Collapsible.Trigger>
              <Collapsible.Panel
                hiddenUntilFound
                className="h-(--collapsible-panel-height) overflow-hidden transition-[height] duration-200 ease-out motion-reduce:transition-none data-ending-style:h-0 data-starting-style:h-0"
              >
                <ul className="m-0 flex list-none flex-col gap-0.5 py-1 pl-2">
                  {section.entries.map((entry) => (
                    <li key={entry.id}>
                      <a
                        className={linkClass}
                        href={entry.href}
                        aria-current={current === entry.id ? "page" : undefined}
                      >
                        <LeafIcon className="size-4 shrink-0" />
                        <span>{entry.navLabel}</span>
                      </a>
                    </li>
                  ))}
                </ul>
              </Collapsible.Panel>
            </Collapsible.Root>
          );
        })}
      </div>
    </nav>
  );
}
