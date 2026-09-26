import type { ComponentProps } from "react";

type Variant = "default" | "primary" | "ghost";

type Props = ComponentProps<"button"> & {
  variant?: Variant;
};

export function Button({ variant = "default", className, type = "button", ...props }: Props) {
  const classes = ["btn", variant === "default" ? undefined : variant, className]
    .filter(Boolean)
    .join(" ");
  return <button type={type} className={classes} {...props} />;
}

export function IconButton(props: Props) {
  return <Button variant="ghost" {...props} />;
}
