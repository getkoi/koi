import { ScrollArea as Base } from "@base-ui/react/scroll-area";
import type { ComponentProps } from "react";

export const ScrollArea = {
  Root(props: ComponentProps<typeof Base.Root>) {
    return <Base.Root data-slot="scroll-area" {...props} />;
  },
  Viewport(props: ComponentProps<typeof Base.Viewport>) {
    return <Base.Viewport data-slot="scroll-area-viewport" {...props} />;
  },
  Scrollbar(props: ComponentProps<typeof Base.Scrollbar>) {
    return <Base.Scrollbar data-slot="scroll-area-scrollbar" {...props} />;
  },
  Thumb(props: ComponentProps<typeof Base.Thumb>) {
    return <Base.Thumb data-slot="scroll-area-thumb" {...props} />;
  },
};
