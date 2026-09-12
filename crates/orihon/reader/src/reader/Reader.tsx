import {
  type FormEvent,
  type MouseEvent,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import type { Diagnostic, RenderNode, SourcePosition } from "../mdx/types";
import { ReviewMarks } from "../review/marks";
import { reanchor, type PresentationAnchor } from "../review/reanchor";
import type {
  CommentTarget,
  DraftFeedbackItem,
  SubmittedComment,
} from "../review/types";
import { Button } from "../ui";
import { HourMenu, useHour } from "./chrome";
import { renderNodes } from "./render";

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
  const [hour, setHour] = useHour();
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
  const commentThreads = useMemo(() => {
    const replies = new Map<string, typeof presentedComments>();
    const roots: typeof presentedComments = [];
    for (const entry of presentedComments) {
      const parent = entry.comment.in_reply_to;
      if (parent) {
        const list = replies.get(parent) ?? [];
        list.push(entry);
        replies.set(parent, list);
      } else {
        roots.push(entry);
      }
    }
    return { roots, replies };
  }, [presentedComments]);
  const commentedIds = useMemo(
    () =>
      new Set(
        presentedComments.flatMap(({ anchor }) =>
          anchor.status === "resolved" ? [anchor.component_id] : [],
        ),
      ),
    [presentedComments],
  );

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
        <div className="chrome-tools">
          <a href="/gallery">blocks</a>
          <HourMenu hour={hour} onChange={setHour} />
        </div>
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
            <ReviewMarks.Provider value={commentedIds}>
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
            </ReviewMarks.Provider>
          </form>
        </main>

        <aside className="reader-action" aria-label="Review status">
          <p className="chrome-label">Reader action</p>
          <label data-slot="field">
            <span data-slot="field-label">Comment target</span>
            <select
              data-slot="input"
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
          <label data-slot="field">
            <span data-slot="field-label">Comment</span>
            <textarea
              data-slot="input"
              value={comment}
              onChange={(event) => setComment(event.target.value)}
              placeholder="Name the required change"
            />
          </label>
          <Button type="button" size="sm" onClick={addComment} disabled={!comment.trim()}>
            Add comment
          </Button>
          <p>{comments.length} comment draft{comments.length === 1 ? "" : "s"}</p>
          <Button
            type="submit"
            variant="accent"
            surface="notch"
            onClick={() => form.current?.requestSubmit()}
          >
            {sendState === "sending" ? "Sending…" : "Send batch"}
          </Button>
          <p aria-live="polite">
            {sendState === "sent"
              ? "Batch submitted."
              : sendState === "error"
                ? "Batch could not be submitted."
                : "Drafts stay in this browser until Send batch."}
          </p>
          {commentThreads.roots.length > 0 ? (
            <section className="submitted-comments" aria-labelledby="submitted-comments-title">
              <h2 id="submitted-comments-title">Submitted comments</h2>
              <ul>
                {commentThreads.roots.map(({ comment, anchor }) => (
                  <CommentCard
                    key={comment.feedback_id}
                    comment={comment}
                    status={
                      anchor.status === "stale"
                        ? "Stale anchor"
                        : `Anchored · ${anchor.component_id}`
                    }
                    stale={anchor.status === "stale"}
                    replies={commentThreads.replies.get(comment.feedback_id) ?? []}
                  />
                ))}
              </ul>
            </section>
          ) : null}
        </aside>
      </div>
    </div>
  );
}

type Presented = {
  comment: SubmittedComment;
  anchor: PresentationAnchor;
};

function CommentCard({
  comment,
  status,
  stale,
  replies,
}: {
  comment: SubmittedComment;
  status: string;
  stale: boolean;
  replies: Presented[];
}) {
  const author = comment.author === "agent" ? "Agent" : "You";
  return (
    <li className="comment-card" data-slot="panel">
      <div className="comment-meta">
        <span
          data-slot="badge"
          data-status={comment.author === "agent" ? "jade" : "accent"}
        >
          {author}
        </span>
        {comment.at ? (
          <time className="comment-time" dateTime={comment.at}>
            {comment.at.slice(0, 16).replace("T", " ")}
          </time>
        ) : null}
        <span className="anchor-status" data-stale={stale ? "" : undefined}>
          {status}
        </span>
      </div>
      <p>{comment.body}</p>
      {comment.target.text_quote ? (
        <blockquote>{comment.target.text_quote.exact}</blockquote>
      ) : null}
      {replies.length > 0 ? (
        <ul className="thread-replies">
          {replies.map((reply) => (
            <CommentCard
              key={reply.comment.feedback_id}
              comment={reply.comment}
              status={
                reply.anchor.status === "stale"
                  ? "Stale anchor"
                  : `Anchored · ${reply.anchor.component_id}`
              }
              stale={reply.anchor.status === "stale"}
              replies={[]}
            />
          ))}
        </ul>
      ) : null}
    </li>
  );
}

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
        const id = target.dataset.componentId;
        if (!id || target === question) continue;
        const radio = target.querySelector<HTMLElement>('[role="radio"]');
        const checkbox = target.querySelector<HTMLElement>('[role="checkbox"]');
        const input = target.querySelector<HTMLInputElement>("input");
        if (radio?.getAttribute("aria-checked") === "true") {
          values[id] = input?.value || stringAttr(radio, "value") || true;
          continue;
        }
        if (checkbox) {
          values[id] =
            checkbox.getAttribute("aria-checked") === "true" ||
            (input?.type === "checkbox" && input.checked);
          continue;
        }
        if (!input) continue;
        if (input.type === "radio" && input.checked) values[id] = input.value;
        else if (input.type === "checkbox") values[id] = input.checked;
        else if (input.type !== "hidden" && input.value.trim()) values[id] = input.value;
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

const stringAttr = (element: HTMLElement, name: string): string | undefined =>
  element.getAttribute(name) || undefined;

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
