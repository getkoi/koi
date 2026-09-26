import { Tabs } from "@base-ui/react/tabs";
import { Fragment, type ReactNode, useId, useState } from "react";

import type { RenderNode, SourcePosition } from "../mdx/types";
import { componentAnchorId } from "../review/anchors";
import { Button } from "../ui";
import { FlowDiagram, parseDiagramRelations } from "./diagram";
import { highlightSource } from "./highlight";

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
        <CodeBlock key={key} language={node.language ?? "text"} source={node.value} />
      );
    case "inlineCode":
      return (
        <code key={key} className="inline">
          {node.value}
        </code>
      );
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
          <table className="md-table">{renderNodes(node.children, assetVersion)}</table>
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
  const id = componentAnchorId(name, props.id);
  const target = targetAttributes(id, position);
  const children = renderNodes(childNodes, assetVersion);
  switch (name) {
    case "ArtifactHeader":
      return (
        <header key={key} className="artifact-header" {...target}>
          <p className="kind">{stringProp(props, "kind")}</p>
          <h1>{stringProp(props, "title")}</h1>
          {props.readerGoal ? (
            <p className="reader-goal">{stringProp(props, "readerGoal")}</p>
          ) : null}
        </header>
      );
    case "Summary": {
      const nodes = flattenRoots(childNodes);
      const stats = named(nodes, "Stat");
      const chips = named(nodes, "Chip");
      const rest = nodes.filter(
        (node) =>
          !(node.type === "component" && (node.name === "Stat" || node.name === "Chip")),
      );
      return (
        <div key={key} className="summary" {...target}>
          <h2>Short answer</h2>
          {renderNodes(rest, assetVersion)}
          {stats.length > 0 ? (
            <div className="stat-row">{renderNodes(stats, assetVersion)}</div>
          ) : null}
          {chips.length > 0 ? (
            <div className="chip-row">{renderNodes(chips, assetVersion)}</div>
          ) : null}
        </div>
      );
    }
    case "Section":
      return (
        <section key={key} id={id} {...target}>
          <h2 className="sec">{stringProp(props, "title")}</h2>
          {children}
        </section>
      );
    case "Callout":
      return (
        <aside
          key={key}
          className="note"
          data-kind="callout"
          data-tone={stringProp(props, "tone")}
        >
          <div className="note-head">
            <span className="note-kicker">{stringProp(props, "tone")}</span>
          </div>
          {children}
        </aside>
      );
    case "Decision": {
      const nodes = flattenRoots(childNodes);
      const options = named(nodes, "Option");
      const rest = nodes.filter((node) => !(node.type === "component" && node.name === "Option"));
      const status = stringProp(props, "status");
      return (
        <section
          key={key}
          id={id}
          className="decision"
          data-layout={stringProp(props, "layout") || "stack"}
          aria-labelledby={`${id}-title`}
          {...target}
        >
          <div className="component-heading">
            <h2 id={`${id}-title`}>{stringProp(props, "question")}</h2>
            <span className="status-label" data-status={status}>
              {status}
            </span>
          </div>
          <div
            className={
              stringProp(props, "layout") === "columns" ? "option-columns" : "option-stack"
            }
          >
            {renderNodes(options, assetVersion)}
          </div>
          {renderNodes(rest, assetVersion)}
        </section>
      );
    }
    case "Option":
      return (
        <article
          key={key}
          id={id}
          className="option"
          data-recommended={props.recommended ? "" : undefined}
          {...target}
        >
          <div className="option-head">
            <h3>{stringProp(props, "title")}</h3>
            {props.recommended ? <span className="reco-mark">Recommended</span> : null}
          </div>
          {children}
        </article>
      );
    case "Tradeoff":
      return (
        <div key={key} className="tradeoff" data-kind={stringProp(props, "kind") || undefined}>
          <h4>
            {stringProp(props, "kind") === "con" ? "Con" : stringProp(props, "kind") === "pro" ? "Pro" : null}
            {stringProp(props, "kind") ? " · " : null}
            {stringProp(props, "title")}
          </h4>
          {children}
        </div>
      );
    case "Risk": {
      const severity = stringProp(props, "severity");
      return (
        <aside
          key={key}
          id={id}
          className="note"
          data-kind="risk"
          data-severity={severity}
          {...target}
        >
          <div className="note-head">
            <span className="note-kicker">Risk · {severity}</span>
          </div>
          {children}
        </aside>
      );
    }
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
          <pre>{textOf(childNodes)}</pre>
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
            {props.when ? <span>{stringProp(props, "when")}</span> : null}
            {props.owner ? <span>{stringProp(props, "owner")}</span> : null}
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
          <FlowDiagram summary={summary} edges={parseDiagramRelations(textOf(childNodes))} />
        </figure>
      );
    }
    case "Details":
      return (
        <details key={key} className="details">
          <summary>{stringProp(props, "summary")}</summary>
          <div className="inner">{children}</div>
        </details>
      );
    case "Question":
      return (
        <QuestionBlock
          key={key}
          id={id}
          prompt={stringProp(props, "prompt")}
          why={stringProp(props, "why")}
          target={target}
          childNodes={childNodes}
          assetVersion={assetVersion}
        />
      );
    case "Choice":
      return null;
    case "MultiChoice": {
      const label = hasVisibleChildren(childNodes) ? children : stringProp(props, "value");
      return (
        <label key={key} id={id} className="q-opt" {...target}>
          <input type="checkbox" value={stringProp(props, "value")} />
          <span>{label}</span>
        </label>
      );
    }
    case "FreeResponse":
      return (
        <div key={key} id={id} className="q-set q-free" {...target}>
          <label className="q-free-label" htmlFor={`${id}-input`}>
            {stringProp(props, "label")}
          </label>
          <input
            id={`${id}-input`}
            type="text"
            placeholder={stringProp(props, "placeholder")}
          />
        </div>
      );
    case "Approval":
      return (
        <label key={key} id={id} className="q-approve" {...target}>
          <input type="checkbox" />
          <span>{stringProp(props, "label")}</span>
        </label>
      );
    case "Stat":
      return (
        <div key={key} className="stat">
          <p className="stat-label">{stringProp(props, "label")}</p>
          <p className="stat-value">{stringProp(props, "value")}</p>
          {props.hint ? <p className="stat-hint">{stringProp(props, "hint")}</p> : null}
        </div>
      );
    case "Chip": {
      const tone = stringProp(props, "tone") || "note";
      return (
        <span key={key} className="chip" data-tone={tone}>
          {stringProp(props, "label")}
        </span>
      );
    }
    case "Tabs": {
      const tabs = named(flattenRoots(childNodes), "Tab");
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
          <span className="chrome-label">{stringProp(props, "title") || "Glossary"}</span>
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
    case "FileCard": {
      const attention = stringProp(props, "attention") || "medium";
      const head = (
        <>
          <span className="file-path">{stringProp(props, "path")}</span>
          <span className="file-attention" data-status={attention}>
            {attention}
          </span>
          {props.stats ? <span className="file-stats">{stringProp(props, "stats")}</span> : null}
        </>
      );
      if (attention === "safe") {
        return (
          <details key={key} id={id} className="file-card" data-attention={attention} {...target}>
            <summary className="file-card-head">{head}</summary>
            {hasVisibleChildren(childNodes) ? <div className="file-note">{children}</div> : null}
          </details>
        );
      }
      return (
        <article key={key} id={id} className="file-card" data-attention={attention} {...target}>
          <header className="file-card-head">{head}</header>
          {children}
        </article>
      );
    }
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
        <aside
          key={key}
          id={id}
          className="note"
          data-kind="open-question"
          {...target}
        >
          <div className="note-head">
            <span className="note-kicker">Open question</span>
            {props.owner ? <span className="note-kicker">{stringProp(props, "owner")}</span> : null}
          </div>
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
        <span>{filename ? `${filename} · ${language}` : language}</span>
        <Button variant="ghost" onClick={() => void copy()}>
          {copied ? "Copied" : "Copy"}
        </Button>
      </figcaption>
      <pre className="code">
        <code>
          {highlightSource(source, language).map((token, index) =>
            token.kind === "plain" ? (
              token.value
            ) : (
              <span key={index} className={token.kind}>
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
    <figcaption>{filename ? `${filename} · Before and after` : "Before and after"}</figcaption>
    <div className="diff-grid">
      <pre className="diff-pane">
        <span className="lbl">Before</span>
        {before.split("\n").map((line, index) => (
          <span key={index} className="diff-line del">
            − {line}
          </span>
        ))}
      </pre>
      <pre className="diff-pane">
        <span className="lbl">After</span>
        {after.split("\n").map((line, index) => (
          <span key={index} className="diff-line add">
            + {line}
          </span>
        ))}
      </pre>
    </div>
  </figure>
);

const flattenRoots = (nodes: RenderNode[]): RenderNode[] =>
  nodes.flatMap((node) => (node.type === "root" ? flattenRoots(node.children) : [node]));

const named = (
  nodes: RenderNode[],
  name: string,
): Array<Extract<RenderNode, { type: "component" }>> =>
  nodes.filter(
    (node): node is Extract<RenderNode, { type: "component" }> =>
      node.type === "component" && node.name === name,
  );

const QuestionBlock = ({
  id,
  prompt,
  why,
  target,
  childNodes,
  assetVersion,
}: {
  id: string;
  prompt: string;
  why: string;
  target: ReturnType<typeof targetAttributes>;
  childNodes: RenderNode[];
  assetVersion: string;
}) => {
  const generatedName = useId();
  const groupName = id || generatedName;
  const [selected, setSelected] = useState("");
  const nodes = flattenRoots(childNodes);
  const choices = named(nodes, "Choice");
  const rest = nodes.filter((node) => !(node.type === "component" && node.name === "Choice"));
  return (
    <fieldset id={id} className="question" aria-label={prompt} {...target}>
      <header className="q-head">
        <h2>{prompt}</h2>
        <p className="why">{why}</p>
      </header>
      {choices.length > 0 ? (
        <fieldset className="q-set">
          <legend>Choice</legend>
          {choices.map((choice, index) => {
            const choiceId = componentAnchorId(choice.name, choice.props.id);
            const value = stringProp(choice.props, "value");
            const choiceTarget = targetAttributes(choiceId, choice.position);
            const label = hasVisibleChildren(choice.children)
              ? renderNodes(choice.children, assetVersion)
              : value;
            const inputId = `${groupName}-${choiceId || index}`;
            return (
              <label key={choiceId || index} id={choiceId} className="q-opt" {...choiceTarget}>
                <input
                  id={inputId}
                  type="radio"
                  name={groupName}
                  value={value}
                  checked={selected === value}
                  aria-checked={selected === value ? "true" : "false"}
                  onChange={() => setSelected(value)}
                />
                <span>{label}</span>
              </label>
            );
          })}
        </fieldset>
      ) : null}
      {renderNodes(rest, assetVersion)}
    </fieldset>
  );
};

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

const stringProp = (props: ComponentProps, name: string): string => String(props[name] ?? "");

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
