"use client";

import { useState } from "react";
import { Badge } from "@astryxdesign/core/Badge";
import { Banner } from "@astryxdesign/core/Banner";
import { Button } from "@astryxdesign/core/Button";
import { Card } from "@astryxdesign/core/Card";
import { CheckboxInput } from "@astryxdesign/core/CheckboxInput";
import { Collapsible } from "@astryxdesign/core/Collapsible";
import { Divider } from "@astryxdesign/core/Divider";
import { IconButton } from "@astryxdesign/core/IconButton";
import { TextInput } from "@astryxdesign/core/TextInput";
import { Tooltip } from "@astryxdesign/core/Tooltip";
import { CloseIcon } from "../../icons/docs/pixels";

export default function DottoGallery() {
  const [chip, setChip] = useState(true);
  const [phase, setPhase] = useState("");

  return (
    <div className="flex flex-col gap-10">
      <section className="flex flex-col gap-3">
        <h2 className="pixel m-0 text-xl text-bone">Actions</h2>
        <div className="flex flex-wrap items-center gap-3">
          <Button label="Secondary" variant="secondary" />
          <Button label="Primary" variant="primary" />
          <Button label="Ghost" variant="ghost" />
          <Button label="Outline" variant="outline" />
          <Button label="Destructive" variant="destructive" />
          <Button label="Disabled" variant="secondary" isDisabled />
          <IconButton label="Close" icon={<CloseIcon />} />
        </div>
        <div className="flex flex-wrap items-center gap-3">
          <Button label="Notch" variant="notch" />
          <Button label="Notch primary" variant="notch" />
        </div>
      </section>

      <section className="flex flex-col gap-3">
        <h2 className="pixel m-0 text-xl text-bone">Field</h2>
        <TextInput
          label="Name"
          description="Uses Astryx TextInput."
          placeholder="phase-12"
          value={phase}
          onChange={setPhase}
          width="100%"
        />
      </section>

      <section className="flex flex-col gap-3">
        <h2 className="pixel m-0 text-xl text-bone">Checkbox</h2>
        <CheckboxInput
          label="Enable gate"
          value={chip}
          onChange={(checked) => setChip(checked)}
        />
      </section>

      <section className="flex flex-col gap-3">
        <h2 className="pixel m-0 text-xl text-bone">Status</h2>
        <div className="flex flex-wrap gap-2">
          <Badge label="neutral" />
          <Badge label="success" variant="success" />
          <Badge label="warning" variant="warning" />
          <Badge label="error" variant="error" />
          <Badge label="plan" variant="plan" />
          <Badge label="tool" variant="tool" />
          <Badge label="file" variant="file" />
          <Badge label="judge" variant="judge" />
        </div>
        <Banner status="info" title="A callout uses Astryx Banner." collapsible={false} />
        <Card padding={3}>Panel as Card. Tokens remap with the hour.</Card>
      </section>

      <section className="flex flex-col gap-3">
        <h2 className="pixel m-0 text-xl text-bone">Overlay</h2>
        <Tooltip content="Tooltip" placement="above">
          <Button label="Hover me" variant="secondary" />
        </Tooltip>
      </section>

      <section className="flex flex-col gap-3">
        <h2 className="pixel m-0 text-xl text-bone">Collapsible</h2>
        <Collapsible trigger="Section" defaultIsOpen>
          <p className="px-2 py-2 text-fog">Panel body.</p>
        </Collapsible>
        <Divider />
      </section>
    </div>
  );
}
