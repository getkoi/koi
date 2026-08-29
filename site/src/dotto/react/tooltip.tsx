import { Tooltip as Base } from "@base-ui/react/tooltip";
import type { ComponentProps } from "react";

export const Tooltip = {
  Provider: Base.Provider,
  Root: Base.Root,
  Trigger(props: ComponentProps<typeof Base.Trigger>) {
    return <Base.Trigger data-slot="tooltip-trigger" {...props} />;
  },
  Portal: Base.Portal,
  Positioner(props: ComponentProps<typeof Base.Positioner>) {
    return <Base.Positioner data-slot="tooltip-positioner" {...props} />;
  },
  Popup(props: ComponentProps<typeof Base.Popup>) {
    return <Base.Popup data-slot="tooltip-popup" {...props} />;
  },
};
