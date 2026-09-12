import { Checkbox } from "@base-ui/react/checkbox";
import { Collapsible } from "@base-ui/react/collapsible";
import { Field } from "@base-ui/react/field";
import { Input } from "@base-ui/react/input";
import { Radio } from "@base-ui/react/radio";
import { RadioGroup } from "@base-ui/react/radio-group";
import { Tabs } from "@base-ui/react/tabs";
import { Fragment, type ReactNode, useState } from "react";

import type { RenderNode, SourcePosition } from "../mdx/types";
import { useCommented } from "../review/marks";
import { FlowDiagram, parseDiagramRelations } from "./diagram";
import { highlightSource } from "./highlight";
import { parseFileTree, type TreeNode } from "./tree";

type ComponentProps = Record<string, string | number | boolean>;

export const renderNodes = (nodes: RenderNode[], assetVersion = ""): ReactNode =>
  nodes.map((node, index) => renderNode(node, index, assetVersion));

const renderNode = (
  node: RenderNode,
  key: number | string,
  assetVersion: string,
): ReactNode => {
  switch (node.type) {
    case "root":
      return <Fragment key={key}>{renderNodes(node.children, assetVersion)}</Fragment>;
    case "component":
      return renderComponent(
        node.name,
        node.props,
        node.children,
        key,
        node.position,
        assetVersion,
      );
    case "paragraph":
      return <p key={key}>{renderNodes(node.children, assetVersion)}</p>;
    case "blockquote":
      return <blockquote key={key}>{renderNodes(node.children, assetVersion)}</blockquote>;
    case "emphasis":
      return <em key={key}>{renderNodes(node.children, assetVersion)}</em>;
    case "strong":
      return <strong key={key}>{renderNodes(node.children, assetVersion)}</strong>;
    case "delete":
      return <del key={key}>{renderNodes(node.children, assetVersion)}</del>;
    case "heading": {
      const Heading = `h${Math.min(6, Math.max(1, node.depth))}` as
        | "h1"
        | "h2"
        | "h3"
        | "h4"
        | "h5"
        | "h6";
      return <Heading key={key}>{renderNodes(node.children, assetVersion)}</Heading>;
    }
    case "list": {
      const List = node.ordered ? "ol" : "ul";
      return (
        <List key={key} {...(node.start === undefined ? {} : { start: node.start })}>
          {renderNodes(node.children, assetVersion)}
        </List>
      );
    }
    case "listItem":
      return <li key={key}>{renderNodes(node.children, assetVersion)}</li>;
    case "text":
      return node.value;
    case "code":
      return (
        <CodeBlock
          key={key}
          language={node.language ?? "text"}
          source={node.value}
        />
      );
    case "inlineCode":
      return <code key={key}>{node.value}</code>;
    case "link":
      return (
        <a key={key} href={node.url} title={node.title}>
          {renderNodes(node.children, assetVersion)}
        </a>
      );
    case "image":
      return (
        <img
          key={key}
          src={`/${node.url}${assetVersion ? `?v=${assetVersion}` : ""}`}
          alt={node.alt}
          title={node.title}
        />
      );
    case "table":
      return (
        <div key={key} className="orihon-table-scroll" tabIndex={0}>
          <table>{renderNodes(node.children, assetVersion)}</table>
        </div>
      );
    case "tableRow":
      return <tr key={key}>{renderNodes(node.children, assetVersion)}</tr>;
    case "tableCell":
      return node.header ? (
        <th key={key} scope="col">
          {renderNodes(node.children, assetVersion)}
        </th>
      ) : (
        <td key={key}>{renderNodes(node.children, assetVersion)}</td>
      );
    case "break":
      return <br key={key} />;
    case "thematicBreak":
      return <hr key={key} />;
  }
};

const renderComponent = (
  name: string,
  props: ComponentProps,
  childNodes: RenderNode[],
  key: number | string,
  position: SourcePosition | undefined,
  assetVersion: string,
): ReactNode => {
  const id = stringProp(props, "id");
  const target = targetAttributes(id, position);
  const children = renderNodes(childNodes, assetVersion);
  const mark = <CommentMark id={id} />;
  switch (name) {
    case "ArtifactHeader":
      return (
        <header key={key} className="artifact-header">
          <p className="artifact-kind">{stringProp(props, "kind")}</p>
          <h1>{stringProp(props, "title")}</h1>
          {props.readerGoal ? (
            <p className="reader-goal">{stringProp(props, "readerGoal")}</p>
          ) : null}
        </header>
      );
    case "Summary":
      return (
        <div key={key} className="summary">
          <h2>Short answer</h2>
          {children}
        </div>
      );
    case "Section":
      return (
        <section key={key} id={id} className="artifact-section" {...target}>
          {mark}
          <h2>{stringProp(props, "title")}</h2>
          {children}
        </section>
      );
    case "Callout":
      return (
        <aside key={key} className="callout" data-tone={stringProp(props, "tone")}>
          <p className="component-label">{stringProp(props, "tone")}</p>
          {children}
        </aside>
      );
    case "Decision":
      return (
        <section
          key={key}
          id={id}
          className="decision"
          data-layout={stringProp(props, "layout") || "stack"}
          aria-labelledby={`${id}-title`}
          {...target}
        >
          {mark}
          <div className="component-heading">
            <h2 id={`${id}-title`}>{stringProp(props, "question")}</h2>
            <span className="status-label">{stringProp(props, "status")}</span>
          </div>
          <div
            className={
              stringProp(props, "layout") === "columns" ? "option-columns" : "option-stack"
            }
          >
            {children}
          </div>
        </section>
      );
    case "Option":
      return (
        <article
          key={key}
          id={id}
          className="option"
          data-recommended={props.recommended ? "" : undefined}
          {...target}
        >
          {mark}
          <div className="option-head">
            <h3>{stringProp(props, "title")}</h3>
            {props.recommended ? <span className="reco-mark">Recommended</span> : null}
          </div>
          {children}
        </article>
      );
    case "Tradeoff":
      return (
        <div
          key={key}
          className="tradeoff"
          data-kind={stringProp(props, "kind") || undefined}
        >
          <h4>{stringProp(props, "title")}</h4>
          {children}
        </div>
      );
    case "Risk":
      return (
        <aside
          key={key}
          id={id}
          className="risk"
          data-severity={stringProp(props, "severity")}
          {...target}
        >
          {mark}
          <p className="component-label">
            Risk · {stringProp(props, "severity")} severity
          </p>
          {children}
        </aside>
      );
    case "Evidence":
      return (
        <figure key={key} className="evidence">
          {hasVisibleChildren(childNodes) ? <blockquote>{children}</blockquote> : null}
          <figcaption>Source: {evidenceSource(stringProp(props, "source"))}</figcaption>
        </figure>
      );
    case "Code":
      return (
        <CodeBlock
          key={key}
          language={stringProp(props, "language")}
          source={stringProp(props, "source")}
          filename={stringProp(props, "filename") || undefined}
        />
      );
    case "FileTree":
      return (
        <figure key={key} className="file-tree">
          <figcaption>{stringProp(props, "root")}</figcaption>
          <FileTreeView tree={parseFileTree(stringProp(props, "root"), textOf(childNodes))} />
        </figure>
      );
    case "Diff":
      return (
        <DiffView
          key={key}
          language={stringProp(props, "language")}
          before={stringProp(props, "before")}
          after={stringProp(props, "after")}
          filename={stringProp(props, "filename") || undefined}
        />
      );
    case "Timeline":
      return (
        <ol key={key} className="timeline">
          {children}
        </ol>
      );
    case "Step":
      return (
        <li key={key} id={id} className="timeline-step" {...target}>
          <div className="step-meta">
            {props.when ? <span className="step-when">{stringProp(props, "when")}</span> : null}
            {props.owner ? <span className="step-owner">{stringProp(props, "owner")}</span> : null}
          </div>
          <h3>{stringProp(props, "title")}</h3>
          {children}
        </li>
      );
    case "Diagram": {
      const summary = stringProp(props, "summary");
      return (
        <figure key={key} id={id} className="diagram" {...target}>
          <figcaption>{summary}</figcaption>
          <div className="diagram-body">
            <FlowDiagram summary={summary} edges={parseDiagramRelations(textOf(childNodes))} />
          </div>
        </figure>
      );
    }
    case "Details":
      return (
        <Collapsible.Root key={key} className="details">
          <Collapsible.Trigger className="details-trigger">
            <span>{stringProp(props, "summary")}</span>
            <span aria-hidden="true">＋</span>
          </Collapsible.Trigger>
          <Collapsible.Panel hiddenUntilFound className="details-panel">
            <div>{children}</div>
          </Collapsible.Panel>
        </Collapsible.Root>
      );
    case "Question": {
      const choices = childNodes.filter(
        (node) => node.type === "component" && node.name === "Choice",
      );
      const rest = childNodes.filter(
        (node) => !(node.type === "component" && node.name === "Choice"),
      );
      return (
        <fieldset key={key} id={id} className="question" {...target}>
          {mark}
          <legend>{stringProp(props, "prompt")}</legend>
          <p className="question-why">{stringProp(props, "why")}</p>
          {choices.length > 0 ? (
            <RadioGroup aria-label={stringProp(props, "prompt")} name={id} className="choice-set">
              {renderNodes(choices, assetVersion)}
            </RadioGroup>
          ) : null}
          {renderNodes(rest, assetVersion)}
        </fieldset>
      );
    }
    case "Choice": {
      const label = hasVisibleChildren(childNodes) ? children : stringProp(props, "value");
      return (
        <div key={key} id={id} className="choice" {...target}>
          <Radio.Root value={stringProp(props, "value")} className="choice-radio">
            <span className="radio-control" aria-hidden="true">
              <Radio.Indicator className="radio-indicator" />
            </span>
            <span>{label}</span>
          </Radio.Root>
        </div>
      );
    }
    case "MultiChoice": {
      const label = hasVisibleChildren(childNodes) ? children : stringProp(props, "value");
      return (
        <div key={key} id={id} className="choice" {...target}>
          <Checkbox.Root value={stringProp(props, "value")} className="choice-radio">
            <span className="checkbox-control" aria-hidden="true">
              <Checkbox.Indicator className="checkbox-indicator">✓</Checkbox.Indicator>
            </span>
            <span>{label}</span>
          </Checkbox.Root>
        </div>
      );
    }
    case "FreeResponse":
      return (
        <Field.Root key={key} name={id} className="free-response" {...target}>
          <Field.Label>{stringProp(props, "label")}</Field.Label>
          <Input placeholder={stringProp(props, "placeholder")} />
        </Field.Root>
      );
    case "Approval":
      return (
        <div key={key} id={id} className="choice approval" {...target}>
          <Checkbox.Root className="choice-radio">
            <span className="checkbox-control" aria-hidden="true">
              <Checkbox.Indicator className="checkbox-indicator">✓</Checkbox.Indicator>
            </span>
            <span>{stringProp(props, "label")}</span>
          </Checkbox.Root>
        </div>
      );
    case "Stat":
      return (
        <div key={key} className="stat">
          <p className="stat-label">{stringProp(props, "label")}</p>
          <p className="stat-value">{stringProp(props, "value")}</p>
          {props.hint ? <p className="stat-hint">{stringProp(props, "hint")}</p> : null}
        </div>
      );
    case "Chip":
      return (
        <span
          key={key}
          className="chip"
          data-tone={stringProp(props, "tone") || "note"}
        >
          {stringProp(props, "label")}
        </span>
      );
    case "Tabs": {
      const tabs = childNodes.filter(
        (node): node is Extract<RenderNode, { type: "component" }> =>
          node.type === "component" && node.name === "Tab",
      );
      const first = stringProp(tabs[0]?.props ?? {}, "id");
      return (
        <Tabs.Root key={key} className="code-tabs" defaultValue={first}>
          <Tabs.List className="tabbar" aria-label="Code excerpts">
            {tabs.map((tab) => (
              <Tabs.Tab
                key={stringProp(tab.props, "id")}
                value={stringProp(tab.props, "id")}
                className="tab"
              >
                {stringProp(tab.props, "label")}
              </Tabs.Tab>
            ))}
          </Tabs.List>
          {tabs.map((tab) => (
            <Tabs.Panel
              key={stringProp(tab.props, "id")}
              value={stringProp(tab.props, "id")}
              className="tab-panel"
            >
              <div
                id={stringProp(tab.props, "id")}
                {...targetAttributes(stringProp(tab.props, "id"), tab.position)}
              >
                {renderNodes(tab.children, assetVersion)}
              </div>
            </Tabs.Panel>
          ))}
        </Tabs.Root>
      );
    }
    case "Tab":
      return null;
    case "Glossary":
      return (
        <aside key={key} className="glossary">
          <p className="chrome-label">{stringProp(props, "title") || "Glossary"}</p>
          <dl>{children}</dl>
        </aside>
      );
    case "Term":
      return (
        <div key={key} id={id} className="term" {...target}>
          <dt>{stringProp(props, "name")}</dt>
          <dd>{children}</dd>
        </div>
      );
    case "FileCard":
      return (
        <article
          key={key}
          id={id}
          className="file-card"
          data-attention={stringProp(props, "attention") || "medium"}
          {...target}
        >
          <header className="file-card-head">
            <h3>{stringProp(props, "path")}</h3>
            <span className="file-attention">
              {(stringProp(props, "attention") || "medium").toUpperCase()}
            </span>
            {props.stats ? <span className="file-stats">{stringProp(props, "stats")}</span> : null}
          </header>
          {children}
        </article>
      );
    case "Mockup": {
      const src = stringProp(props, "src");
      return (
        <figure key={key} id={id} className="mockup" {...target}>
          <figcaption>{stringProp(props, "caption")}</figcaption>
          <div className="mockup-stage">
            {src ? (
              <img
                src={`/${src}${assetVersion ? `?v=${assetVersion}` : ""}`}
                alt={stringProp(props, "caption")}
              />
            ) : (
              <div className="mockup-body">{children}</div>
            )}
          </div>
        </figure>
      );
    }
    case "OpenQuestion":
      return (
        <aside key={key} id={id} className="open-question" {...target}>
          <p className="component-label">Open question</p>
          {props.owner ? <p className="step-owner">{stringProp(props, "owner")}</p> : null}
          {children}
        </aside>
      );
    default:
      return null;
  }
};

const CodeBlock = ({
  language,
  source,
  filename,
}: {
  language: string;
  source: string;
  filename?: string;
}) => {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    await navigator.clipboard.writeText(source);
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1200);
  };
  return (
    <figure className="catalog-code" data-language={language}>
      <figcaption>
        <span>{filename || language}</span>
        <button type="button" className="copy-code" onClick={() => void copy()}>
          {copied ? "Copied" : "Copy"}
        </button>
      </figcaption>
      <pre>
        <code>
          {highlightSource(source, language).map((token, index) =>
            token.kind === "plain" ? (
              token.value
            ) : (
              <span key={index} className={`tok-${token.kind}`}>
                {token.value}
              </span>
            ),
          )}
        </code>
      </pre>
    </figure>
  );
};

const DiffView = ({
  language,
  before,
  after,
  filename,
}: {
  language: string;
  before: string;
  after: string;
  filename?: string;
}) => (
  <figure className="diff" data-language={language}>
    <figcaption>{filename || "Before and after"}</figcaption>
    <div>
      <div>
        <p className="component-label">Before</p>
        <pre className="diff-pane diff-before">
          {before.split("\n").map((line, index) => (
            <span key={index} className="diff-line del">
              − {line}
            </span>
          ))}
        </pre>
      </div>
      <div>
        <p className="component-label">After</p>
        <pre className="diff-pane diff-after">
          {after.split("\n").map((line, index) => (
            <span key={index} className="diff-line add">
              + {line}
            </span>
          ))}
        </pre>
      </div>
    </div>
  </figure>
);

const FileTreeView = ({ tree }: { tree: TreeNode }) => (
  <ul className="tree-list">
    {tree.children.length === 0 ? (
      <li>{tree.name}</li>
    ) : (
      tree.children.map((child) => <TreeItem key={child.name} node={child} />)
    )}
  </ul>
);

const TreeItem = ({ node }: { node: TreeNode }) => (
  <li>
    <span className="tree-name">{node.name}</span>
    {node.children.length > 0 ? (
      <ul>
        {node.children.map((child) => (
          <TreeItem key={`${node.name}/${child.name}`} node={child} />
        ))}
      </ul>
    ) : null}
  </li>
);

const evidenceSource = (source: string): ReactNode => {
  try {
    const url = new URL(source);
    if (url.protocol === "http:" || url.protocol === "https:") {
      return (
        <a href={source} rel="noreferrer">
          {source}
        </a>
      );
    }
  } catch {
    return source;
  }
  return source;
};

const textOf = (nodes: RenderNode[]): string =>
  nodes
    .map((node) => {
      if (node.type === "text") return node.value;
      if ("children" in node) return textOf(node.children);
      if (node.type === "code" || node.type === "inlineCode") return node.value;
      return "";
    })
    .join("");

const hasVisibleChildren = (nodes: RenderNode[]): boolean => textOf(nodes).trim() !== "";

const CommentMark = ({ id }: { id: string }) => {
  const commented = useCommented(id);
  return commented ? <span className="inline-mark" title="Has comments" /> : null;
};

const stringProp = (props: ComponentProps, name: string): string =>
  String(props[name] ?? "");

const targetAttributes = (id: string, position?: SourcePosition) =>
  id
    ? {
        "data-component-id": id,
        "data-source-start": position?.start.offset,
        "data-source-end": position?.end.offset,
        "data-source-line": position?.start.line,
        "data-source-column": position?.start.column,
      }
    : {};
