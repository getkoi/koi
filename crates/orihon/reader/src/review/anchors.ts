export const componentAnchorId = (
  name: string,
  id?: string | number | boolean,
): string => {
  if (typeof id === "string" && id) return id;
  if (name === "ArtifactHeader") return "artifact-header";
  if (name === "Summary") return "summary";
  return "";
};
