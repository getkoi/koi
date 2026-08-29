import { useState } from "react";
import { Button, IconButton } from "../../dotto/react/button";
import { Checkbox } from "../../dotto/react/checkbox";
import { Collapsible } from "../../dotto/react/collapsible";
import { Combobox } from "../../dotto/react/combobox";
import { Drawer } from "../../dotto/react/drawer";
import { Field, Input } from "../../dotto/react/field";
import { ScrollArea } from "../../dotto/react/scroll-area";
import { Separator } from "../../dotto/react/separator";
import { Tooltip } from "../../dotto/react/tooltip";

const sample = [
  { label: "Start here", value: "start" },
  { label: "Sensors", value: "sensors" },
  { label: "Sandbox", value: "sandbox" },
];

export default function DottoGallery() {
  const [chip, setChip] = useState(true);

  return (
    <div className="flex flex-col gap-10">
      <section className="flex flex-col gap-3">
        <h2 className="pixel m-0 text-xl text-bone">Actions</h2>
        <div className="flex flex-wrap items-center gap-3">
          <Button surface="frame">Frame</Button>
          <Button surface="frame" variant="accent">
            Accent
          </Button>
          <Button surface="frame" variant="ghost">
            Ghost
          </Button>
          <Button surface="frame" variant="outline">
            Outline
          </Button>
          <Button surface="frame" variant="destructive">
            Destructive
          </Button>
          <Button surface="frame" disabled>
            Disabled
          </Button>
          <IconButton aria-label="Close">×</IconButton>
        </div>
        <div className="flex flex-wrap items-center gap-3">
          <Button surface="notch">Notch</Button>
          <Button surface="notch" variant="accent">
            Notch accent
          </Button>
          <Button surface="notch" variant="ghost">
            Notch ghost
          </Button>
          <Button surface="notch" variant="outline">
            Notch outline
          </Button>
          <Button surface="notch" variant="destructive">
            Notch halt
          </Button>
        </div>
      </section>

      <section className="flex flex-col gap-3">
        <h2 className="pixel m-0 text-xl text-bone">Field</h2>
        <Field.Root>
          <Field.Label>Name</Field.Label>
          <Input placeholder="phase-12" />
          <Field.Description>Uses the field + input slots.</Field.Description>
        </Field.Root>
      </section>

      <section className="flex flex-col gap-3">
        <h2 className="pixel m-0 text-xl text-bone">Checkbox</h2>
        <label className="flex items-center gap-2 text-fog">
          <Checkbox.Root checked={chip} onCheckedChange={setChip}>
            <Checkbox.Indicator>
              <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor">
                <path d="m2.5 8.5 4 4 7-9" />
              </svg>
            </Checkbox.Indicator>
          </Checkbox.Root>
          Enable gate
        </label>
      </section>

      <section className="flex flex-col gap-3">
        <h2 className="pixel m-0 text-xl text-bone">Combobox</h2>
        <div data-slot="combobox">
          <Combobox.Root
            items={sample}
            itemToStringLabel={(item: (typeof sample)[number]) => item.label}
            autoHighlight
          >
            <Combobox.Label>Jump</Combobox.Label>
            <Combobox.Input placeholder="Filter…" />
            <Combobox.Portal>
              <Combobox.Positioner side="bottom" align="start" sideOffset={6}>
                <Combobox.Popup>
                  <Combobox.Empty>No matches.</Combobox.Empty>
                  <Combobox.List>
                    {(item: (typeof sample)[number]) => (
                      <Combobox.Item key={item.value} value={item}>
                        {item.label}
                      </Combobox.Item>
                    )}
                  </Combobox.List>
                </Combobox.Popup>
              </Combobox.Positioner>
            </Combobox.Portal>
          </Combobox.Root>
        </div>
      </section>

      <section className="flex flex-col gap-3">
        <h2 className="pixel m-0 text-xl text-bone">Overlay</h2>
        <div className="flex flex-wrap gap-3">
          <Tooltip.Provider>
            <Tooltip.Root>
              <Tooltip.Trigger
                data-slot="button"
                data-surface="frame"
                data-variant="default"
                data-size="md"
              >
                Hover me
              </Tooltip.Trigger>
              <Tooltip.Portal>
                <Tooltip.Positioner side="top" sideOffset={8}>
                  <Tooltip.Popup>Tooltip</Tooltip.Popup>
                </Tooltip.Positioner>
              </Tooltip.Portal>
            </Tooltip.Root>
          </Tooltip.Provider>
          <Drawer.Root>
            <Drawer.Trigger>Open drawer</Drawer.Trigger>
            <Drawer.Portal>
              <Drawer.Backdrop />
              <Drawer.Viewport>
                <Drawer.Popup>
                  <div className="flex items-center justify-between border-b border-line px-3 py-3">
                    <Drawer.Title>Drawer</Drawer.Title>
                    <Drawer.Close>Close</Drawer.Close>
                  </div>
                  <p className="p-4 text-fog">Scroll area inside.</p>
                  <ScrollArea.Root className="h-40">
                    <ScrollArea.Viewport className="px-4">
                      <p className="text-fog">
                        Inner scroll. The filesystem is durable memory; the window is a disposable
                        cache.
                      </p>
                    </ScrollArea.Viewport>
                    <ScrollArea.Scrollbar>
                      <ScrollArea.Thumb />
                    </ScrollArea.Scrollbar>
                  </ScrollArea.Root>
                </Drawer.Popup>
              </Drawer.Viewport>
            </Drawer.Portal>
          </Drawer.Root>
        </div>
      </section>

      <section className="flex flex-col gap-3">
        <h2 className="pixel m-0 text-xl text-bone">Collapsible</h2>
        <Collapsible.Root defaultOpen>
          <Collapsible.Trigger>Section</Collapsible.Trigger>
          <Collapsible.Panel>
            <p className="px-2 py-2 text-fog">Panel body.</p>
          </Collapsible.Panel>
        </Collapsible.Root>
        <Separator />
      </section>
    </div>
  );
}
