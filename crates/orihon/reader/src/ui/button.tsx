import { Button as BaseButton } from "@base-ui/react/button";
import type { ComponentProps } from "react";
import type { Size, Surface, Variant } from "@getkoi/dotto";

type Props = ComponentProps<typeof BaseButton> & {
  variant?: Variant;
  size?: Size;
  surface?: Surface;
};

export function Button({
  variant = "default",
  size = "md",
  surface = "frame",
  ...props
}: Props) {
  return (
    <BaseButton
      data-slot="button"
      data-variant={variant}
      data-size={size}
      data-surface={surface}
      {...props}
    />
  );
}

export function IconButton({
  variant = "ghost",
  size = "sm",
  surface = "frame",
  ...props
}: Props) {
  return (
    <BaseButton
      data-slot="icon-button"
      data-variant={variant}
      data-size={size}
      data-surface={surface}
      {...props}
    />
  );
}
