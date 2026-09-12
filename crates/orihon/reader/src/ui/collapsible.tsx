import { Collapsible as Base } from "@base-ui/react/collapsible";
import type { ComponentProps } from "react";

export const Collapsible = {
  Root(props: ComponentProps<typeof Base.Root>) {
    return <Base.Root data-slot="collapsible" {...props} />;
  },
  Trigger(props: ComponentProps<typeof Base.Trigger>) {
    return <Base.Trigger type="button" data-slot="collapsible-trigger" {...props} />;
  },
  Panel(props: ComponentProps<typeof Base.Panel>) {
    return <Base.Panel data-slot="collapsible-panel" {...props} />;
  },
};
