import { Button } from "@base-ui/react/button";
import {
  type FormEvent,
  type MouseEvent,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import type { Diagnostic, RenderNode, SourcePosition } from "../mdx/types";
import { reanchor } from "../review/reanchor";
import type {
  CommentTarget,
  DraftFeedbackItem,
  SubmittedComment,
} from "../review/types";
import { renderNodes } from "./render";

type Hour = "yoru" | "yoi" | "asa" | "hiru";

type Props = {
  document: RenderNode | undefined;
  artifactId: string;
  revision: string;
  assetVersion?: string;
  diagnostics?: Diagnostic[];
  submittedComments?: SubmittedComment[];
  onSubmit?: (items: DraftFeedbackItem[]) => Promise<void>;
};

export function Reader({
  document: artifactDocument,
  artifactId,
  revision,
  assetVersion = "",
  diagnostics = [],
  submittedComments = [],
  onSubmit,
}: Props) {
  const [hour, setHour] = useState<Hour>(initialHour);
  const form = useRef<HTMLFormElement>(null);
  const [target, setTarget] = useState<CommentTarget | undefined>();
  const [comment, setComment] = useState("");
  const [comments, setComments] = useState<DraftFeedbackItem[]>([]);
  const [sendState, setSendState] = useState<"idle" | "sending" | "sent" | "error">("idle");
  const outline = useMemo(
    () => (artifactDocument ? collectOutline(artifactDocument) : []),
    [artifactDocument],
  );
  const targets = useMemo(
    () => (artifactDocument ? collectTargets(artifactDocument, revision) : []),
    [artifactDocument, revision],
  );
  const presentedComments = useMemo(
    () =>
      artifactDocument
        ? submittedComments.map((comment) => ({
            comment,
            anchor: reanchor(comment.target, artifactDocument),
          }))
        : [],
    [artifactDocument, submittedComments],
  );

  useEffect(() => {
    window.document.documentElement.dataset.theme = hour;
    localStorage.setItem("orihon-hour", hour);
  }, [hour]);

  useEffect(() => {
    if (!target && targets[0]) setTarget(targets[0].target);
  }, [target, targets]);

  const selectText = (event: MouseEvent<HTMLElement>) => {
    const selection = window.getSelection();
    const exact = selection?.toString().trim();
    if (!selection || !exact || selection.rangeCount === 0) return;
    const container =
      selection.getRangeAt(0).commonAncestorContainer.nodeType === Node.ELEMENT_NODE
        ? (selection.getRangeAt(0).commonAncestorContainer as Element)
        : selection.getRangeAt(0).commonAncestorContainer.parentElement;
    const component = container?.closest<HTMLElement>("[data-component-id]");
    if (!component) return;
    const text = component.textContent ?? "";
    const offset = text.indexOf(exact);
    setTarget({
      component_id: component.dataset.componentId ?? "",
      source_span: datasetSpan(component),
      text_quote: {
        exact,
        prefix: offset < 0 ? "" : text.slice(Math.max(0, offset - 32), offset),
        suffix: offset < 0 ? "" : text.slice(offset + exact.length, offset + exact.length + 32),
      },
      revision,
    });
  };

  const addComment = () => {
    if (!target || !comment.trim()) return;
    setComments((current) => [
      ...current,
      { kind: "comment", body: comment.trim(), target },
    ]);
    setComment("");
  };

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!onSubmit || !form.current) return;
    const items = [...comments, ...collectResponses(form.current)];
    if (items.length === 0) return;
    setSendState("sending");
    try {
      await onSubmit(items);
      setComments([]);
      setSendState("sent");
    } catch {
      setSendState("error");
    }
  };

  return (
    <div className="reader-shell">
      <a className="skip-link" href="#artifact-content">
        Skip to artifact
      </a>
      <header className="reader-chrome">
        <a className="orihon-mark" href="#artifact-content" aria-label="Orihon artifact reader">
          <span aria-hidden="true">折</span>
          <span>orihon</span>
        </a>
        <div className="reader-identity">
          <span>{artifactId}</span>
          <span aria-hidden="true">·</span>
          <span>{revision}</span>
        </div>
        <label className="hour-picker">
          <span>Koi hour</span>
          <select value={hour} onChange={(event) => setHour(event.target.value as Hour)}>
            <option value="yoru">yoru · night</option>
            <option value="yoi">yoi · evening</option>
            <option value="asa">asa · morning</option>
            <option value="hiru">hiru · day</option>
          </select>
        </label>
      </header>

      <div className="reader-layout">
        <aside className="reader-outline" aria-label="Artifact outline">
          <p className="chrome-label">On this page</p>
          <nav>
            <ol>
              {outline.map(({ id, title }) => (
                <li key={id}>
                  <a href={`#${id}`}>{title}</a>
                </li>
              ))}
            </ol>
          </nav>
        </aside>

        <main id="artifact-content" className="reading-column" onMouseUp={selectText}>
          {diagnostics.length > 0 ? (
            <section className="source-diagnostics" role="status">
              <h2>Source edit needs repair</h2>
              <p>The reader is keeping the last valid revision visible.</p>
              <ul>
                {diagnostics.map((diagnostic) => (
                  <li key={`${diagnostic.line}:${diagnostic.column}:${diagnostic.rule}`}>
                    <code>{diagnostic.rule}</code> at {diagnostic.line}:{diagnostic.column}
                  </li>
                ))}
              </ul>
            </section>
          ) : null}
          <form ref={form} onSubmit={submit}>
            {artifactDocument ? (
              renderNodes(
                artifactDocument.type === "root"
                  ? artifactDocument.children
                  : [artifactDocument],
                assetVersion,
              )
            ) : (
              <section className="reader-error" role="alert">
                <h1>This artifact could not be rendered</h1>
                <p>Run orihon check for source diagnostics.</p>
              </section>
            )}
          </form>
        </main>

        <aside className="reader-action" aria-label="Review status">
          <p className="chrome-label">Reader action</p>
          <label>
            Comment target
            <select
              value={target?.component_id ?? ""}
              onChange={(event) => {
                const selected = targets.find(
                  (entry) => entry.target.component_id === event.target.value,
                );
                if (selected) setTarget(selected.target);
              }}
            >
              {targets.map((entry) => (
                <option key={entry.target.component_id} value={entry.target.component_id}>
                  {entry.label}
                </option>
              ))}
            </select>
          </label>
          {target?.text_quote ? (
            <p className="selection-quote">“{target.text_quote.exact}”</p>
          ) : null}
          <label>
            Comment
            <textarea
              value={comment}
              onChange={(event) => setComment(event.target.value)}
              placeholder="Name the required change"
            />
          </label>
          <Button type="button" onClick={addComment} disabled={!comment.trim()}>
            Add comment
          </Button>
          <p>{comments.length} comment draft{comments.length === 1 ? "" : "s"}</p>
          <Button type="submit" onClick={() => form.current?.requestSubmit()}>
            {sendState === "sending" ? "Sending…" : "Send batch"}
          </Button>
          <p aria-live="polite">
            {sendState === "sent"
              ? "Batch submitted."
              : sendState === "error"
                ? "Batch could not be submitted."
                : "Drafts stay in this browser until Send batch."}
          </p>
          {presentedComments.length > 0 ? (
            <section className="submitted-comments" aria-labelledby="submitted-comments-title">
              <h2 id="submitted-comments-title">Submitted comments</h2>
              <ul>
                {presentedComments.map(({ comment, anchor }) => (
                  <li key={comment.feedback_id}>
                    <span
                      className="anchor-status"
                      data-stale={anchor.status === "stale" ? "" : undefined}
                    >
                      {anchor.status === "stale"
                        ? "Stale anchor"
                        : `Anchored · ${anchor.component_id}`}
                    </span>
                    <p>{comment.body}</p>
                    {comment.target.text_quote ? (
                      <blockquote>{comment.target.text_quote.exact}</blockquote>
                    ) : null}
                  </li>
                ))}
              </ul>
            </section>
          ) : null}
        </aside>
      </div>
    </div>
  );
}

const initialHour = (): Hour => {
  const stored = localStorage.getItem("orihon-hour");
  if (stored === "yoru" || stored === "yoi" || stored === "asa" || stored === "hiru") {
    return stored;
  }
  return window.matchMedia?.("(prefers-color-scheme: light)").matches ? "hiru" : "yoru";
};

type TargetEntry = { label: string; target: CommentTarget };

const collectTargets = (root: RenderNode, revision: string): TargetEntry[] => {
  const targets: TargetEntry[] = [];
  const visit = (node: RenderNode): void => {
    if (node.type === "component" && typeof node.props.id === "string") {
      targets.push({
        label: String(node.props.title ?? node.props.question ?? node.props.prompt ?? node.props.label ?? node.props.id),
        target: {
          component_id: node.props.id,
          source_span: positionSpan(node.position),
          revision,
        },
      });
    }
    if ("children" in node) node.children.forEach(visit);
  };
  visit(root);
  return targets;
};

const positionSpan = (position?: SourcePosition) =>
  position
    ? {
        start: position.start.offset,
        end: position.end.offset,
        line: position.start.line,
        column: position.start.column,
      }
    : undefined;

const datasetSpan = (element: HTMLElement) => {
  const start = Number(element.dataset.sourceStart);
  const end = Number(element.dataset.sourceEnd);
  const line = Number(element.dataset.sourceLine);
  const column = Number(element.dataset.sourceColumn);
  return [start, end, line, column].every(Number.isFinite)
    ? { start, end, line, column }
    : undefined;
};

const collectResponses = (form: HTMLFormElement): DraftFeedbackItem[] =>
  [...form.querySelectorAll<HTMLFieldSetElement>("fieldset.question")].flatMap(
    (question) => {
      const values: Record<string, unknown> = {};
      for (const target of question.querySelectorAll<HTMLElement>("[data-component-id]")) {
        const input = target.querySelector<HTMLInputElement>("input");
        if (!input) continue;
        const id = target.dataset.componentId;
        if (!id) continue;
        if (input.type === "radio" && input.checked) values[id] = input.value;
        if (input.type === "checkbox") values[id] = input.checked;
        if (!["radio", "checkbox", "hidden"].includes(input.type) && input.value.trim()) {
          values[id] = input.value;
        }
      }
      return Object.keys(values).length === 0
        ? []
        : [
            {
              kind: "response" as const,
              question_id: question.id,
              value: values,
            },
          ];
    },
  );

const collectOutline = (root: RenderNode): Array<{ id: string; title: string }> => {
  const items: Array<{ id: string; title: string }> = [];
  const visit = (node: RenderNode): void => {
    if (
      node.type === "component" &&
      (node.name === "Section" || node.name === "Decision")
    ) {
      const id = String(node.props.id ?? "");
      const title = String(node.props.title ?? node.props.question ?? "");
      if (id && title) items.push({ id, title });
    }
    if ("children" in node) node.children.forEach(visit);
  };
  visit(root);
  return items;
};
