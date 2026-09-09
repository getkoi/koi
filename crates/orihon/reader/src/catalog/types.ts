export type PropKind =
  | { type: "string" }
  | { type: "number" }
  | { type: "boolean" }
  | { type: "enum"; values: readonly string[] };

export type PropContract = {
  name: string;
  required: boolean;
} & PropKind;

export type ComponentContract = {
  name: string;
  intent: string;
  commentable: boolean;
  props: readonly PropContract[];
  slots: readonly string[];
  accessibility: string;
  guidance: string;
  anti_patterns: readonly string[];
};

export type ArchetypeContract = {
  name: string;
  required_components: readonly string[];
  reader_goal_required: boolean;
};

export type CatalogManifest = {
  format: "orihon.catalog/v1";
  version: 1;
  components: readonly ComponentContract[];
  archetypes: readonly ArchetypeContract[];
};
