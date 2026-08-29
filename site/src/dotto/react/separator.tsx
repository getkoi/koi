import { Separator as BaseSeparator } from "@base-ui/react/separator";
import type { ComponentProps } from "react";

export function Separator(props: ComponentProps<typeof BaseSeparator>) {
  return <BaseSeparator data-slot="separator" {...props} />;
}
