import { Checkbox } from "@base-ui/react/checkbox";
import { Collapsible } from "@base-ui/react/collapsible";
import { Field } from "@base-ui/react/field";
import { Input } from "@base-ui/react/input";
import { Radio } from "@base-ui/react/radio";
import { RadioGroup } from "@base-ui/react/radio-group";
import { Fragment, type ReactNode } from "react";

import type { RenderNode, SourcePosition } from "../mdx/types";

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
        renderNodes(node.children, assetVersion),
        key,
        node.position,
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
        <pre key={key} data-language={node.language}>
          <code>{node.value}</code>
        </pre>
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
  children: ReactNode,
  key: number | string,
  position?: SourcePosition,
): ReactNode => {
  const id = stringProp(props, "id");
  const target = targetAttributes(id, position);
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
        <section key={key} className="summary" aria-labelledby="short-answer">
          <h2 id="short-answer">Short answer</h2>
          {children}
        </section>
      );
    case "Section":
      return (
        <section key={key} id={id} className="artifact-section" {...target}>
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
        <section key={key} id={id} className="decision" aria-labelledby={`${id}-title`} {...target}>
          <div className="component-heading">
            <h2 id={`${id}-title`}>{stringProp(props, "question")}</h2>
            <span className="status-label">{stringProp(props, "status")}</span>
          </div>
          {children}
        </section>
      );
    case "Option":
      return (
        <article key={key} id={id} className="option" {...target}>
          <h3>{stringProp(props, "title")}</h3>
          {children}
        </article>
      );
    case "Tradeoff":
      return (
        <div key={key} className="tradeoff">
          <h4>{stringProp(props, "title")}</h4>
          {children}
        </div>
      );
    case "Risk":
      return (
        <aside key={key} id={id} className="risk" {...target}>
          <p className="component-label">
            Risk · {stringProp(props, "severity")} severity
          </p>
          {children}
        </aside>
      );
    case "Evidence":
      return (
        <figure key={key} className="evidence">
          <blockquote>{children}</blockquote>
          <figcaption>Source: {stringProp(props, "source")}</figcaption>
        </figure>
      );
    case "Code":
      return (
        <pre key={key} className="catalog-code" data-language={stringProp(props, "language")}>
          <code>{stringProp(props, "source")}</code>
        </pre>
      );
    case "FileTree":
      return (
        <figure key={key} className="file-tree">
          <figcaption>{stringProp(props, "root")}</figcaption>
          <pre>{children}</pre>
        </figure>
      );
    case "Diff":
      return (
        <figure key={key} className="diff" data-language={stringProp(props, "language")}>
          <figcaption>Before and after</figcaption>
          <div>
            <section aria-label="Before">
              <p className="component-label">Before</p>
              <pre>{stringProp(props, "before")}</pre>
            </section>
            <section aria-label="After">
              <p className="component-label">After</p>
              <pre>{stringProp(props, "after")}</pre>
            </section>
          </div>
        </figure>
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
          <h3>{stringProp(props, "title")}</h3>
          {children}
        </li>
      );
    case "Diagram":
      return (
        <figure key={key} id={id} className="diagram" {...target}>
          <figcaption>{stringProp(props, "summary")}</figcaption>
          <div className="diagram-body">{children}</div>
        </figure>
      );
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
    case "Question":
      return (
        <fieldset key={key} id={id} className="question" {...target}>
          <legend>{stringProp(props, "prompt")}</legend>
          <p className="question-why">{stringProp(props, "why")}</p>
          <RadioGroup aria-label={stringProp(props, "prompt")} name={id}>
            {children}
          </RadioGroup>
        </fieldset>
      );
    case "Choice":
      return (
        <label key={key} id={id} className="choice" {...target}>
          <Radio.Root value={stringProp(props, "value")} className="radio-control">
            <Radio.Indicator className="radio-indicator" />
          </Radio.Root>
          <span>{children}</span>
        </label>
      );
    case "MultiChoice":
      return (
        <label key={key} id={id} className="choice" {...target}>
          <Checkbox.Root value={stringProp(props, "value")} className="checkbox-control">
            <Checkbox.Indicator className="checkbox-indicator">✓</Checkbox.Indicator>
          </Checkbox.Root>
          <span>{children}</span>
        </label>
      );
    case "FreeResponse":
      return (
        <Field.Root key={key} name={id} className="free-response" {...target}>
          <Field.Label>{stringProp(props, "label")}</Field.Label>
          <Input placeholder={stringProp(props, "placeholder")} />
        </Field.Root>
      );
    case "Approval":
      return (
        <label key={key} id={id} className="choice approval" {...target}>
          <Checkbox.Root className="checkbox-control">
            <Checkbox.Indicator className="checkbox-indicator">✓</Checkbox.Indicator>
          </Checkbox.Root>
          <span>{stringProp(props, "label")}</span>
        </label>
      );
    default:
      return null;
  }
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
