import { Checkbox as BaseCheckbox } from "@base-ui/react/checkbox";
import type { ComponentProps } from "react";
import { CheckIcon } from "../../icons/docs/pixels";

export const Checkbox = {
  Root(props: ComponentProps<typeof BaseCheckbox.Root>) {
    return <BaseCheckbox.Root data-slot="checkbox-control" {...props} />;
  },
  Indicator({
    children,
    ...props
  }: ComponentProps<typeof BaseCheckbox.Indicator>) {
    return (
      <BaseCheckbox.Indicator data-slot="checkbox-indicator" {...props}>
        {children ?? <CheckIcon />}
      </BaseCheckbox.Indicator>
    );
  },
};
