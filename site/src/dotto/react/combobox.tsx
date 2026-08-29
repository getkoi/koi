import { Combobox as Base } from "@base-ui/react/combobox";
import type { ComponentProps } from "react";

export const Combobox = {
  Root: Base.Root,
  Label(props: ComponentProps<typeof Base.Label>) {
    return <Base.Label data-slot="combobox-label" {...props} />;
  },
  Input(props: ComponentProps<typeof Base.Input>) {
    return <Base.Input data-slot="combobox-input" {...props} />;
  },
  Portal: Base.Portal,
  Positioner(props: ComponentProps<typeof Base.Positioner>) {
    return <Base.Positioner data-slot="combobox-positioner" {...props} />;
  },
  Popup(props: ComponentProps<typeof Base.Popup>) {
    return <Base.Popup data-slot="combobox-popup" {...props} />;
  },
  List(props: ComponentProps<typeof Base.List>) {
    return <Base.List data-slot="combobox-list" {...props} />;
  },
  Item(props: ComponentProps<typeof Base.Item>) {
    return <Base.Item data-slot="combobox-item" {...props} />;
  },
  Empty(props: ComponentProps<typeof Base.Empty>) {
    return <Base.Empty data-slot="combobox-empty" {...props} />;
  },
  Status(props: ComponentProps<typeof Base.Status>) {
    return <Base.Status data-slot="combobox-status" {...props} />;
  },
  Collection: Base.Collection,
  useFilter: Base.useFilter,
};
