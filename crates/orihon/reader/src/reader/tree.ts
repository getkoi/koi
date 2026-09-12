export type TreeNode = {
  name: string;
  children: TreeNode[];
};

export const parseFileTree = (root: string, body: string): TreeNode => {
  const lines = body
    .split(/\r?\n/u)
    .map((line) => line.replace(/\t/gu, "  "))
    .filter((line) => line.trim() !== "");
  const rootNode: TreeNode = { name: root, children: [] };
  const stack: Array<{ indent: number; node: TreeNode }> = [{ indent: -1, node: rootNode }];

  for (const line of lines) {
    const indent = line.length - line.trimStart().length;
    const name = line.trim();
    while (stack.length > 1 && indent <= (stack.at(-1)?.indent ?? -1)) {
      stack.pop();
    }
    const parent = stack.at(-1)?.node ?? rootNode;
    const node: TreeNode = { name, children: [] };
    parent.children.push(node);
    stack.push({ indent, node });
  }

  return rootNode;
};
