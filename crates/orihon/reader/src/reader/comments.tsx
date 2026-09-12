import { Popover } from "@base-ui/react/popover";
import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useState,
  type MouseEvent,
} from "react";

import { quoteRects, type HighlightRect } from "../review/highlights";
import type { PresentationAnchor } from "../review/reanchor";
import type { CommentTarget, SubmittedComment } from "../review/types";
import { Button } from "../ui";

export type DraftComment = {
  localId: string;
  body: string;
  target: CommentTarget;
};

export type PresentedComment = {
  comment: SubmittedComment;
  anchor: PresentationAnchor;
};

type PendingComposer = {
  target: CommentTarget;
  range: Range;
  rect: DOMRect;
  stage: "chip" | "compose";
};

export function SelectionComposer({
  pending,
  value,
  onChange,
  onOpen,
  onCancel,
  onAdd,
}: {
  pending: PendingComposer | undefined;
  value: string;
  onChange: (value: string) => void;
  onOpen: () => void;
  onCancel: () => void;
  onAdd: () => void;
}) {
  const [anchorVersion, setAnchorVersion] = useState(0);
  useEffect(() => {
    if (!pending) return;
    const refresh = () => setAnchorVersion((version) => version + 1);
    window.addEventListener("scroll", refresh, true);
    window.addEventListener("resize", refresh);
    return () => {
      window.removeEventListener("scroll", refresh, true);
      window.removeEventListener("resize", refresh);
    };
  }, [pending]);
  const anchor = useMemo(() => {
    if (!pending) return null;
    return {
      getBoundingClientRect: () => {
        if (pending.stage === "compose") return pending.rect;
        if (typeof pending.range.getClientRects === "function") {
          const rects = pending.range.getClientRects();
          const last = rects.item(rects.length - 1);
          if (last && last.width > 1 && last.height > 0) return last;
        }
        return pending.rect;
      },
      contextElement:
        pending.range.commonAncestorContainer instanceof Element
          ? pending.range.commonAncestorContainer
          : pending.range.commonAncestorContainer.parentElement ?? undefined,
    };
  }, [pending, anchorVersion]);
  const quote = pending?.target.text_quote?.exact.trim() ?? "";

  return (
    <Popover.Root
      open={Boolean(pending)}
      onOpenChange={(open) => {
        if (!open) onCancel();
      }}
    >
      <Popover.Portal>
        <Popover.Positioner
          anchor={anchor}
          side={pending?.stage === "compose" ? "right" : "bottom"}
          align="start"
          sideOffset={8}
          positionMethod="fixed"
        >
          <Popover.Popup
            className="comment-composer"
            data-comment-ui=""
            data-stage={pending?.stage}
          >
            {pending?.stage === "chip" ? (
              <Button
                type="button"
                size="sm"
                variant="accent"
                onPointerDown={(event) => event.preventDefault()}
                onClick={onOpen}
              >
                Comment
              </Button>
            ) : (
              <form
                onSubmit={(event) => {
                  event.preventDefault();
                  onAdd();
                }}
              >
                <Popover.Title className="chrome-label">New comment</Popover.Title>
                {quote ? <blockquote className="selection-quote">“{quote}”</blockquote> : null}
                <label data-slot="field">
                  <span data-slot="field-label">Comment</span>
                  <textarea
                    data-slot="input"
                    value={value}
                    onChange={(event) => onChange(event.target.value)}
                    placeholder="Name the required change"
                    autoFocus
                  />
                </label>
                <div className="comment-composer-actions">
                  <Button type="submit" size="sm" variant="accent" disabled={!value.trim()}>
                    Add
                  </Button>
                  <Button type="button" size="sm" variant="ghost" onClick={onCancel}>
                    Cancel
                  </Button>
                </div>
              </form>
            )}
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}

export function CommentHighlights({
  root,
  marks,
  activeId,
  onSelect,
}: {
  root: HTMLElement | null;
  marks: Array<{
    id: string;
    componentId: string;
    exact?: string;
    draft?: boolean;
  }>;
  activeId?: string;
  onSelect: (id: string) => void;
}) {
  const [rects, setRects] = useState<Array<HighlightRect & { id: string; draft?: boolean }>>(
    [],
  );
  useLayoutEffect(() => {
    if (!root) {
      setRects([]);
      return;
    }
    const measure = () => {
      setRects(
        marks.flatMap((mark) => {
          if (!mark.exact) return [];
          return quoteRects(root, mark.componentId, mark.exact).map((rect) => ({
            ...rect,
            id: mark.id,
            draft: mark.draft,
          }));
        }),
      );
    };
    measure();
    const observer =
      typeof ResizeObserver === "undefined" ? undefined : new ResizeObserver(measure);
    observer?.observe(root);
    window.addEventListener("scroll", measure, true);
    window.addEventListener("resize", measure);
    return () => {
      observer?.disconnect();
      window.removeEventListener("scroll", measure, true);
      window.removeEventListener("resize", measure);
    };
  }, [root, marks]);

  const select = (event: MouseEvent<HTMLButtonElement>, id: string) => {
    event.preventDefault();
    event.stopPropagation();
    onSelect(id);
  };

  return (
    <div className="comment-highlights" aria-hidden="true">
      {rects.map((rect, index) => (
        <button
          key={`${rect.id}-${index}`}
          type="button"
          className="comment-highlight"
          data-active={activeId === rect.id ? "" : undefined}
          data-draft={rect.draft ? "" : undefined}
          style={{
            top: rect.top,
            left: rect.left,
            width: rect.width,
            height: rect.height,
          }}
          onMouseDown={(event) => event.preventDefault()}
          onClick={(event) => select(event, rect.id)}
          tabIndex={-1}
        />
      ))}
    </div>
  );
}

export function CommentRail({
  drafts,
  threads,
  replies,
  activeId,
  sendState,
  onSelect,
  onDiscard,
  onResolve,
  onSend,
}: {
  drafts: DraftComment[];
  threads: PresentedComment[];
  replies: Map<string, PresentedComment[]>;
  activeId?: string;
  sendState: "idle" | "sending" | "sent" | "error";
  onSelect: (id: string) => void;
  onDiscard: (localId: string) => void;
  onResolve?: (feedbackId: string) => void;
  onSend: () => void;
}) {
  return (
    <aside className="reader-action" aria-label="Review comments">
      <p className="chrome-label">Comments</p>
      <p className="comment-hint">Select text in the artifact to comment.</p>
      <Button type="button" variant="accent" surface="notch" onClick={onSend}>
        {sendState === "sending" ? "Sending…" : "Send batch"}
      </Button>
      <p aria-live="polite">
        {sendState === "sent"
          ? "Batch submitted."
          : sendState === "error"
            ? "Batch could not be submitted."
            : drafts.length > 0
              ? `${drafts.length} draft${drafts.length === 1 ? "" : "s"} stay in this browser until Send batch.`
              : "Drafts stay in this browser until Send batch."}
      </p>
      {drafts.length > 0 ? (
        <ul className="comment-list">
          {drafts.map((draft) => (
            <li
              key={draft.localId}
              className="comment-card"
              data-slot="panel"
              data-active={activeId === draft.localId ? "" : undefined}
            >
              <div className="comment-meta">
                <span data-slot="badge" data-status="amber">
                  Draft
                </span>
              </div>
              <button
                type="button"
                className="comment-focus"
                aria-label="Focus this draft"
                onClick={() => onSelect(draft.localId)}
              >
                <p>{draft.body}</p>
                {draft.target.text_quote ? (
                  <blockquote>{draft.target.text_quote.exact}</blockquote>
                ) : null}
              </button>
              <div className="comment-actions">
                <Button type="button" size="sm" variant="ghost" onClick={() => onDiscard(draft.localId)}>
                  Discard
                </Button>
              </div>
            </li>
          ))}
        </ul>
      ) : null}
      {threads.length > 0 ? (
        <section className="submitted-comments" aria-labelledby="submitted-comments-title">
          <h2 id="submitted-comments-title">Submitted</h2>
          <ul className="comment-list">
            {threads.map(({ comment, anchor }) => (
              <CommentCard
                key={comment.feedback_id}
                comment={comment}
                status={
                  anchor.status === "stale"
                    ? "Stale anchor"
                    : `Anchored · ${anchor.component_id}`
                }
                stale={anchor.status === "stale"}
                active={activeId === comment.feedback_id}
                replies={replies.get(comment.feedback_id) ?? []}
                onSelect={() => onSelect(comment.feedback_id)}
                onResolve={onResolve}
              />
            ))}
          </ul>
        </section>
      ) : null}
    </aside>
  );
}

function CommentCard({
  comment,
  status,
  stale,
  active,
  replies,
  onSelect,
  onResolve,
}: {
  comment: SubmittedComment;
  status: string;
  stale: boolean;
  active: boolean;
  replies: PresentedComment[];
  onSelect: () => void;
  onResolve?: (feedbackId: string) => void;
}) {
  const author = comment.author === "agent" ? "Agent" : "You";
  return (
    <li className="comment-card" data-slot="panel" data-active={active ? "" : undefined}>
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
      <button
        type="button"
        className="comment-focus"
        aria-label={comment.author === "agent" ? "Focus this agent reply" : "Focus this comment"}
        onClick={onSelect}
      >
        <p>{comment.body}</p>
        {comment.target.text_quote ? (
          <blockquote>{comment.target.text_quote.exact}</blockquote>
        ) : null}
      </button>
      {onResolve && !comment.in_reply_to ? (
        <div className="comment-actions">
          <Button
            type="button"
            size="sm"
            variant="ghost"
            onClick={() => onResolve(comment.feedback_id)}
          >
            Resolve
          </Button>
        </div>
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
              active={false}
              replies={[]}
              onSelect={onSelect}
            />
          ))}
        </ul>
      ) : null}
    </li>
  );
}
