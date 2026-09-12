import { Checkbox as BaseCheckbox } from "@base-ui/react/checkbox";
import type { ComponentProps } from "react";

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
        {children ?? (
          <svg viewBox="0 0 12 12" aria-hidden="true">
            <path
              d="M2 6.5 5 9.5 10 3"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.6"
            />
          </svg>
        )}
      </BaseCheckbox.Indicator>
    );
  },
};
