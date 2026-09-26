import {
  type FormEvent,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import type { Diagnostic, RenderNode } from "../mdx/types";
import { reanchor } from "../review/reanchor";
import type { CommentTarget, DraftFeedbackItem, SubmittedComment } from "../review/types";
import { Button } from "../ui";
import {
  ReaderChrome,
  Statusline,
  useCommentMode,
  useLightTheme,
  useZen,
} from "./chrome";
import {
  CommentHighlights,
  CommentInspect,
  CommentRail,
  SelectionComposer,
  useCommentCapture,
  type DraftComment,
  type PendingComposer,
} from "./comments";
import { renderNodes } from "./render";
import { CourseMap, type OutlineItem } from "./toc";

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

function shortRevision(revision: string): string {
  const digest = /^sha256:([0-9a-f]+)$/i.exec(revision)?.[1];
  if (!digest || digest.length < 16) return revision;
  return `sha256:${digest.slice(0, 4)}…${digest.slice(-4)}`;
}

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
  useLightTheme();
  const [zen, setZen] = useZen();
  const [commentMode, setCommentMode] = useCommentMode();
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
  const highlightMarks = useMemo(
    () => [
      ...drafts.map((draft) => ({
        id: draft.localId,
        componentId: draft.target.component_id,
        exact: draft.target.text_quote?.exact,
        draft: true,
        origin: draft.target.origin,
      })),
      ...commentThreads.roots.map(({ comment: entry, anchor }) => ({
        id: entry.feedback_id,
        componentId:
          anchor.status === "resolved" ? anchor.component_id : entry.target.component_id,
        exact: entry.target.text_quote?.exact,
        origin: entry.target.origin,
      })),
    ],
    [commentThreads.roots, drafts],
  );

  const openComposer = useCallback((target: CommentTarget, quote: string) => {
    setPending({ target, quote });
    setComment("");
    setSendState("idle");
  }, []);

  useCommentCapture(columnEl, revision, commentMode, Boolean(pending), openComposer);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      setPending(undefined);
      setComment("");
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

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

  const sendLabel =
    drafts.length > 0
      ? `Send ${drafts.length} draft${drafts.length === 1 ? "" : "s"}`
      : "Send batch";

  const statusCopy = zen
    ? "Reading"
    : commentMode
      ? "Comment · hover a block, or select text"
      : sendState === "sent" && drafts.length === 0
        ? "On disk. No drafts."
        : drafts.length > 0
          ? `${drafts.length} draft${drafts.length === 1 ? "" : "s"} until Send batch`
          : "Ready";

  const liveCopy =
    sendState === "sending"
      ? "Sending…"
      : sendState === "sent"
        ? "Batch submitted."
        : sendState === "error"
          ? "Batch could not be submitted."
          : "";

  return (
    <div className="reader-shell">
      <a className="skip-link" href="#artifact-content">
        Skip to artifact
      </a>
      <ReaderChrome
        identity={
          <>
            <span>{artifactId}</span>
            <span aria-hidden="true"> · </span>
            <span title={revision}>{shortRevision(revision)}</span>
          </>
        }
        extra={
          <Button
            variant="primary"
            onClick={() => form.current?.requestSubmit()}
            disabled={sendState === "sending" || sendState === "sent"}
          >
            {sendState === "sending" ? "Sending…" : sendLabel}
          </Button>
        }
      />

      <div className="layout">
        <main
          id="artifact-content"
          ref={(node) => {
            column.current = node;
            setColumnEl(node);
          }}
          className="column"
          data-component-id="artifact"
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
            {artifactDocument ? (
              <>
                {renderLeading(bodyNodes(artifactDocument), assetVersion)}
                <CourseMap items={outline} />
                {renderRest(bodyNodes(artifactDocument), assetVersion)}
              </>
            ) : (
              <section className="reader-error" role="alert">
                <h1>This artifact could not be rendered</h1>
                <p>Run orihon check for source diagnostics.</p>
              </section>
            )}
          </form>
          {zen ? null : (
            <CommentHighlights
              root={columnEl}
              marks={highlightMarks}
              activeId={activeId}
              onSelect={setActiveId}
            />
          )}
          <CommentInspect
            root={columnEl}
            enabled={commentMode}
            revision={revision}
            onElement={openComposer}
          />
        </main>

        {zen ? null : (
          <CommentRail
            drafts={drafts}
            threads={commentThreads.roots}
            replies={commentThreads.replies}
            activeId={activeId}
            sendState={sendState}
            draftCount={drafts.length}
            onSelect={setActiveId}
            onDiscard={(localId) =>
              setDrafts((current) => current.filter((draft) => draft.localId !== localId))
            }
            onResolve={onResolve ? resolve : undefined}
            onReply={openComposer}
          />
        )}
      </div>
      <Statusline
        copy={statusCopy}
        commentMode={commentMode}
        onCommentMode={setCommentMode}
        zen={zen}
        onZen={setZen}
      />
      {zen && !commentMode ? null : (
        <SelectionComposer
          pending={pending}
          value={comment}
          onChange={setComment}
          onCancel={() => {
            setPending(undefined);
            setComment("");
          }}
          onAdd={addComment}
        />
      )}
      <p className="live" role="status">
        {liveCopy}
      </p>
    </div>
  );
}

const isLeading = (node: RenderNode): boolean =>
  node.type === "component" && (node.name === "ArtifactHeader" || node.name === "Summary");

const bodyNodes = (root: RenderNode): RenderNode[] => {
  const nodes = root.type === "root" ? root.children : [root];
  return nodes.flatMap((node) =>
    node.type === "root" ? node.children : [node],
  );
};

const renderLeading = (nodes: RenderNode[], assetVersion: string) =>
  renderNodes(nodes.filter(isLeading), assetVersion);

const renderRest = (nodes: RenderNode[], assetVersion: string) =>
  renderNodes(nodes.filter((node) => !isLeading(node)), assetVersion);

const collectResponses = (form: HTMLFormElement): DraftFeedbackItem[] =>
  [...form.querySelectorAll<HTMLFieldSetElement>("fieldset.question")].flatMap((question) => {
    const values: Record<string, unknown> = {};
    for (const target of question.querySelectorAll<HTMLElement>("[data-component-id]")) {
      const id = target.dataset.componentId;
      if (!id || target === question) continue;
      const radioInput = target.querySelector<HTMLInputElement>('input[type="radio"]');
      const checkbox = target.querySelector<HTMLInputElement>('input[type="checkbox"]');
      const input = target.querySelector<HTMLInputElement>("input, textarea");
      if (radioInput) {
        if (radioInput.checked) values[id] = radioInput.value || true;
        continue;
      }
      if (checkbox) {
        if (checkbox.checked) values[id] = checkbox.value || true;
        continue;
      }
      if (!input || input.type === "hidden") continue;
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
  });

const collectOutline = (root: RenderNode): OutlineItem[] => {
  const items: OutlineItem[] = [];
  const visit = (node: RenderNode): void => {
    if (node.type === "component") {
      if (node.name === "Section" || node.name === "Decision" || node.name === "Question") {
        const id = String(node.props.id ?? "");
        const title = String(
          node.props.title ?? node.props.question ?? node.props.prompt ?? "",
        );
        const kind =
          node.name === "Decision" ? "decision" : node.name === "Question" ? "question" : "section";
        if (id && title) items.push({ id, title, kind });
      }
    }
    if ("children" in node) node.children.forEach(visit);
  };
  visit(root);
  return items;
};
