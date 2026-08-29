import { Field as BaseField } from "@base-ui/react/field";
import { Input as BaseInput } from "@base-ui/react/input";
import type { ComponentProps } from "react";

export const Field = {
  Root(props: ComponentProps<typeof BaseField.Root>) {
    return <BaseField.Root data-slot="field" {...props} />;
  },
  Label(props: ComponentProps<typeof BaseField.Label>) {
    return <BaseField.Label data-slot="field-label" {...props} />;
  },
  Description(props: ComponentProps<typeof BaseField.Description>) {
    return <BaseField.Description data-slot="field-description" {...props} />;
  },
  Error(props: ComponentProps<typeof BaseField.Error>) {
    return <BaseField.Error data-slot="field-error" {...props} />;
  },
};

export function Input(props: ComponentProps<typeof BaseInput>) {
  return <BaseInput data-slot="input" {...props} />;
}
