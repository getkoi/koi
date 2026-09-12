# Dotto

The pixel design language: hours, tokens, and open-box CSS primitives. koi is the product; this package is the visual system the site and Orihon wear. React wrappers stay with each consumer.

## Language

**dotto**:
The pixel design system — tokens, hours, and components.
_Avoid_: koi (as a system name), UI kit, theme kit

**hour**:
One remap of the same token names: yoru, yoi, asa, or hiru. Applied on `html[data-theme]`.
_Avoid_: theme (when meaning an hour), dark mode, light mode

**slot**:
A named part of a component, stamped as `data-slot` on the DOM.
_Avoid_: part, anatomy piece, element

**variant**:
The action role of a control: default, accent, ghost, outline, or destructive.
_Avoid_: tone, color, intent (when meaning the action role)

**status**:
A mechanic color on Badge, Alert, or Progress only: neutral, accent, jade, amber, blood, plus harness roles on Badge.
_Avoid_: tone, variant (when meaning mechanic color)

**surface**:
The chrome shape of a Button: frame or notch.
_Avoid_: look, style, pixel, linear

**frame**:
The default Button surface: single-step pixel corner, 2px `--btn-line`, hard offset.
_Avoid_: linear, flat, outlined (when meaning this shape)

**notch**:
The marketing CTA Button surface: the same pixel corner and offset, plus dither.
_Avoid_: pixel (as a surface name)

**open-box**:
Styles live in CSS that targets data attributes; React only adds behavior; Astro stamps the same slots.
_Avoid_: shadcn, CVA, sealed component
