"use client";

import type { ComponentType, ReactNode } from "react";
import { Collapsible } from "@astryxdesign/core/Collapsible";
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
import { AppLink } from "../AppLink";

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

function TriggerLabel({ icon, children }: { icon: ReactNode; children: ReactNode }) {
  return (
    <span className="docs-nav-section__label">
      {icon}
      <span className="flex-1">{children}</span>
    </span>
  );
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
      <AppLink
        data-slot="nav-link"
        className="dither-link mb-3"
        href="/docs"
        aria-current={overviewCurrent ? "page" : undefined}
      >
        <BookMark className="size-6 shrink-0" />
        <span>Documentation</span>
      </AppLink>
      <div className="flex min-h-0 flex-1 flex-col gap-1">
        {sections.map((section) => {
          const Icon = SECTION_ICONS[section.id] ?? LeafIcon;
          const open = sectionContains(section, current);
          return (
            <Collapsible
              key={section.id}
              className="docs-nav-section"
              defaultIsOpen={open}
              chevronPosition="end"
              trigger={
                <TriggerLabel icon={<Icon className="size-4 shrink-0" />}>
                  {section.label}
                </TriggerLabel>
              }
            >
              <ul className="m-0 flex list-none flex-col gap-0.5 py-1 pl-2">
                {section.entries.map((entry) => (
                  <li key={entry.id}>
                    <AppLink
                      data-slot="nav-link"
                      href={entry.href}
                      aria-current={current === entry.id ? "page" : undefined}
                    >
                      <LeafIcon className="size-4 shrink-0" />
                      <span>{entry.navLabel}</span>
                    </AppLink>
                  </li>
                ))}
              </ul>
            </Collapsible>
          );
        })}
      </div>
    </nav>
  );
}
