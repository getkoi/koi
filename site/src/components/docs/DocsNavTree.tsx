import type { ComponentType } from "react";
import { Collapsible } from "../../dotto/react/collapsible";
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
        data-slot="nav-link"
        className="dither-link mb-3"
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
            <Collapsible.Root key={section.id} defaultOpen={open}>
              <Collapsible.Trigger>
                <Icon className="size-4 shrink-0" />
                <span className="flex-1">{section.label}</span>
              </Collapsible.Trigger>
              <Collapsible.Panel hiddenUntilFound>
                <ul className="m-0 flex list-none flex-col gap-0.5 py-1 pl-2">
                  {section.entries.map((entry) => (
                    <li key={entry.id}>
                      <a
                        data-slot="nav-link"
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
