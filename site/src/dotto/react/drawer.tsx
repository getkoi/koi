import { Drawer as Base } from "@base-ui/react/drawer";
import type { ComponentProps } from "react";

export const Drawer = {
  Root: Base.Root,
  Trigger(props: ComponentProps<typeof Base.Trigger>) {
    return <Base.Trigger type="button" data-slot="drawer-trigger" {...props} />;
  },
  Portal: Base.Portal,
  Backdrop(props: ComponentProps<typeof Base.Backdrop>) {
    return <Base.Backdrop data-slot="drawer-backdrop" {...props} />;
  },
  Viewport(props: ComponentProps<typeof Base.Viewport>) {
    return <Base.Viewport data-slot="drawer-viewport" {...props} />;
  },
  Popup(props: ComponentProps<typeof Base.Popup>) {
    return <Base.Popup data-slot="drawer-popup" {...props} />;
  },
  Title(props: ComponentProps<typeof Base.Title>) {
    return <Base.Title data-slot="drawer-title" {...props} />;
  },
  Description(props: ComponentProps<typeof Base.Description>) {
    return <Base.Description data-slot="drawer-description" {...props} />;
  },
  Close(props: ComponentProps<typeof Base.Close>) {
    return <Base.Close type="button" data-slot="drawer-close" {...props} />;
  },
};
