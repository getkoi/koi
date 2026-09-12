import {
  type FormEvent,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import type { Diagnostic, RenderNode } from "../mdx/types";
import { ReviewMarks } from "../review/marks";
import { reanchor } from "../review/reanchor";
import { captureCommentTarget, isEditableTarget } from "../review/selection";
import type { DraftFeedbackItem, SubmittedComment } from "../review/types";
import { Button } from "../ui";
import { HourMenu, useHour, useZen, ViewMenu } from "./chrome";
import {
  CommentHighlights,
  CommentRail,
  SelectionComposer,
  type DraftComment,
} from "./comments";
import { renderNodes } from "./render";

type Props = {
  document: RenderNode | undefined;
  artifactId: string;
  revision: string;
  assetVersion?: string;
  diagnostics?: Diagnostic[];
  submittedComments?: SubmittedComment[];
  onSubmit?: (items: DraftFeedbackItem[]) => Promise<void>;
  onResolve?: (feedbackId: string) => Promise<void>;
};

type PendingComposer = {
  target: NonNullable<ReturnType<typeof captureCommentTarget>>["target"];
  range: Range;
  rect: DOMRect;
  stage: "chip" | "compose";
};

export function Reader({
  document: artifactDocument,
  artifactId,
  revision,
  assetVersion = "",
  diagnostics = [],
  submittedComments = [],
  onSubmit,
  onResolve,
}: Props) {
  const [hour, setHour] = useHour();
  const [zen, setZen] = useZen();
  const form = useRef<HTMLFormElement>(null);
  const column = useRef<HTMLElement>(null);
  const [columnEl, setColumnEl] = useState<HTMLElement | null>(null);
  const [pending, setPending] = useState<PendingComposer | undefined>();
  const [comment, setComment] = useState("");
  const [drafts, setDrafts] = useState<DraftComment[]>([]);
  const [activeId, setActiveId] = useState<string | undefined>();
  const [sendState, setSendState] = useState<"idle" | "sending" | "sent" | "error">("idle");
  const outline = useMemo(
    () => (artifactDocument ? collectOutline(artifactDocument) : []),
    [artifactDocument],
  );
  const presentedComments = useMemo(
    () =>
      artifactDocument
        ? submittedComments.map((entry) => ({
            comment: entry,
            anchor: reanchor(entry.target, artifactDocument),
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
        [
          ...presentedComments.flatMap(({ comment, anchor }) =>
            anchor.status === "resolved" ? [anchor.component_id] : [],
          ),
          ...drafts.map((draft) => draft.target.component_id),
        ].filter(Boolean),
      ),
    [drafts, presentedComments],
  );
  const highlightMarks = useMemo(
    () => [
      ...drafts.map((draft) => ({
        id: draft.localId,
        componentId: draft.target.component_id,
        exact: draft.target.text_quote?.exact,
        draft: true,
      })),
      ...commentThreads.roots.map(({ comment, anchor }) => ({
        id: comment.feedback_id,
        componentId:
          anchor.status === "resolved" ? anchor.component_id : comment.target.component_id,
        exact: comment.target.text_quote?.exact,
      })),
    ],
    [commentThreads.roots, drafts],
  );

  useEffect(() => {
    if (zen) {
      setPending(undefined);
      setComment("");
    }
  }, [zen]);

  const pendingRef = useRef(pending);
  pendingRef.current = pending;

  const applySelection = () => {
    if (zen) return;
    if (pendingRef.current?.stage === "compose") return;
    if (
      document.activeElement instanceof Element &&
      document.activeElement.closest("[data-comment-ui]")
    ) {
      return;
    }
    const captured = column.current
      ? captureCommentTarget(column.current, revision)
      : undefined;
    if (!captured) {
      setPending((current) => (current?.stage === "chip" ? undefined : current));
      return;
    }
    setPending({
      target: captured.target,
      range: captured.range,
      rect: captured.rect,
      stage: "chip",
    });
    setComment("");
  };

  useEffect(() => {
    if (zen) return;
    let timer = 0;
    const schedule = (delay: number) => {
      window.clearTimeout(timer);
      timer = window.setTimeout(applySelection, delay);
    };
    const onSelectionChange = () => schedule(120);
    const onTouchEnd = (event: TouchEvent) => {
      if (event.target instanceof Element && event.target.closest("[data-comment-ui]")) {
        return;
      }
      schedule(180);
    };
    document.addEventListener("selectionchange", onSelectionChange);
    document.addEventListener("touchend", onTouchEnd, { passive: true });
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("selectionchange", onSelectionChange);
      document.removeEventListener("touchend", onTouchEnd);
    };
  }, [zen, revision]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (zen || isEditableTarget(event.target)) return;
      if (event.key === "c" && pending?.stage === "chip") {
        event.preventDefault();
        setPending({ ...pending, stage: "compose" });
      }
      if (event.key === "Escape") {
        setPending(undefined);
        setComment("");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pending, zen]);

  const selectText = () => {
    applySelection();
  };

  const addComment = () => {
    if (!pending || !comment.trim()) return;
    const localId =
      globalThis.crypto?.randomUUID?.() ?? `draft-${drafts.length}-${Date.now()}`;
    setDrafts((current) => [
      ...current,
      { localId, body: comment.trim(), target: pending.target },
    ]);
    setActiveId(localId);
    setComment("");
    setPending(undefined);
    window.getSelection()?.removeAllRanges();
    setSendState("idle");
  };

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!onSubmit || !form.current) return;
    const items = [
      ...drafts.map(({ body, target }) => ({ kind: "comment" as const, body, target })),
      ...collectResponses(form.current),
    ];
    if (items.length === 0) return;
    setSendState("sending");
    try {
      await onSubmit(items);
      setDrafts([]);
      setSendState("sent");
    } catch {
      setSendState("error");
    }
  };

  const resolve = async (feedbackId: string) => {
    if (!onResolve) return;
    await onResolve(feedbackId);
    if (activeId === feedbackId) setActiveId(undefined);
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
          {drafts.length > 0 ? (
            <Button
              type="button"
              size="sm"
              variant="accent"
              onClick={() => form.current?.requestSubmit()}
            >
              Send {drafts.length} draft{drafts.length === 1 ? "" : "s"}
            </Button>
          ) : null}
          <a href={`/gallery?artifact=${encodeURIComponent(artifactId)}`}>blocks</a>
          <ViewMenu zen={zen} onChange={setZen} />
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

        <main
          id="artifact-content"
          ref={(node) => {
            column.current = node;
            setColumnEl(node);
          }}
          className="reading-column"
          data-component-id="artifact"
          onMouseUp={selectText}
        >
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
          {zen ? null : (
            <CommentHighlights
              root={columnEl}
              marks={highlightMarks}
              activeId={activeId}
              onSelect={setActiveId}
            />
          )}
        </main>

        {zen ? null : (
          <CommentRail
            drafts={drafts}
            threads={commentThreads.roots}
            replies={commentThreads.replies}
            activeId={activeId}
            sendState={sendState}
            onSelect={setActiveId}
            onDiscard={(localId) =>
              setDrafts((current) => current.filter((draft) => draft.localId !== localId))
            }
            onResolve={onResolve ? resolve : undefined}
            onSend={() => form.current?.requestSubmit()}
          />
        )}
      </div>
      {zen ? null : (
        <SelectionComposer
          pending={pending}
          value={comment}
          onChange={setComment}
          onOpen={() => pending && setPending({ ...pending, stage: "compose" })}
          onCancel={() => {
            setPending(undefined);
            setComment("");
          }}
          onAdd={addComment}
        />
      )}
    </div>
  );
}

const collectResponses = (form: HTMLFormElement): DraftFeedbackItem[] =>
  [...form.querySelectorAll<HTMLFieldSetElement>("fieldset.question")].flatMap(
    (question) => {
      const values: Record<string, unknown> = {};
      for (const target of question.querySelectorAll<HTMLElement>("[data-component-id]")) {
        const id = target.dataset.componentId;
        if (!id || target === question) continue;
        const radioInput = target.querySelector<HTMLInputElement>('input[type="radio"]');
        const radio = target.querySelector<HTMLElement>('[role="radio"]');
        const checkbox = target.querySelector<HTMLElement>('[role="checkbox"]');
        const input = target.querySelector<HTMLInputElement>("input, textarea");
        if (radioInput || radio) {
          const checked =
            Boolean(radioInput?.checked) || radio?.getAttribute("aria-checked") === "true";
          if (checked) {
            values[id] = radioInput?.value || (radio ? stringAttr(radio, "value") : undefined) || true;
          }
          continue;
        }
        if (checkbox) {
          const checked =
            checkbox.getAttribute("aria-checked") === "true" ||
            (input?.type === "checkbox" && input.checked);
          if (checked) values[id] = input?.value || true;
          continue;
        }
        if (!input || input.type === "hidden" || input.type === "radio") continue;
        if (input.type === "checkbox") {
          if (input.checked) values[id] = true;
          continue;
        }
        const text = input.value.trim();
        if (text) values[id] = text;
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
