import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type MouseEvent as ReactMouseEvent,
} from "react";

import { elementRect, quoteRects, type HighlightRect } from "../review/highlights";
import type { PresentationAnchor } from "../review/reanchor";
import {
  captureCommentTarget,
  captureElementTarget,
  inspectHit,
  selectedQuoteIn,
} from "../review/selection";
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

export type PendingComposer = {
  target: CommentTarget;
  quote: string;
};

const formatTime = (iso?: string): string => {
  if (!iso) return "";
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso.slice(0, 16).replace("T", " ");
  return date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false });
};

export function SelectionComposer({
  pending,
  value,
  onChange,
  onCancel,
  onAdd,
}: {
  pending: PendingComposer | undefined;
  value: string;
  onChange: (value: string) => void;
  onCancel: () => void;
  onAdd: () => void;
}) {
  const quote = pending?.quote || pending?.target.text_quote?.exact.trim() || "";
  if (!pending) return null;
  return (
    <div
      className="composer"
      role="dialog"
      aria-labelledby="composer-title"
      data-comment-ui=""
    >
      <label className="composer-title" id="composer-title" htmlFor="composer-body">
        New comment
      </label>
      {quote ? <blockquote className="quote">{quote}</blockquote> : null}
      <textarea
        id="composer-body"
        aria-label="Comment"
        value={value}
        onChange={(event) => onChange(event.target.value)}
        placeholder="Name the required change"
        autoFocus
      />
      <div className="row">
        <Button variant="ghost" onClick={onCancel}>
          Cancel
        </Button>
        <Button variant="primary" disabled={!value.trim()} onClick={onAdd}>
          Add draft
        </Button>
      </div>
    </div>
  );
}

export function CommentInspect({
  root,
  enabled,
  revision,
  onElement,
}: {
  root: HTMLElement | null;
  enabled: boolean;
  revision: string;
  onElement: (target: CommentTarget, quote: string) => void;
}) {
  const [hover, setHover] = useState<HTMLElement | null>(null);
  const hoverRef = useRef<HTMLElement | null>(null);
  hoverRef.current = hover;

  useEffect(() => {
    if (!enabled || !root) {
      hoverRef.current?.classList.remove("is-inspect");
      setHover(null);
      return;
    }
    const setInspect = (el: HTMLElement | null) => {
      if (hoverRef.current === el) return;
      hoverRef.current?.classList.remove("is-inspect");
      hoverRef.current = el;
      setHover(el);
      if (el) el.classList.add("is-inspect");
    };
    const onMove = (event: PointerEvent) => {
      setInspect(inspectHit(root, event.target));
    };
    const onLeave = () => setInspect(null);
    const onClick = (event: MouseEvent) => {
      if (selectedQuoteIn(root).length >= 2) return;
      const hit = inspectHit(root, event.target);
      if (!hit) return;
      const captured = captureElementTarget(root, hit, revision);
      if (!captured) return;
      event.preventDefault();
      event.stopPropagation();
      onElement(captured.target, captured.target.text_quote?.exact ?? "");
    };
    root.addEventListener("pointermove", onMove);
    root.addEventListener("pointerleave", onLeave);
    root.addEventListener("click", onClick, true);
    return () => {
      root.removeEventListener("pointermove", onMove);
      root.removeEventListener("pointerleave", onLeave);
      root.removeEventListener("click", onClick, true);
      hoverRef.current?.classList.remove("is-inspect");
    };
  }, [enabled, root, revision, onElement]);

  if (!enabled || !hover) return null;
  const box = hover.getBoundingClientRect();
  return (
    <div
      className="inspect-tag"
      style={{
        left: `${Math.max(8, box.left)}px`,
        top: `${Math.max(8, box.top - 24)}px`,
      }}
    >
      Comment
    </div>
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
    origin?: "selection" | "element";
  }>;
  activeId?: string;
  onSelect: (id: string) => void;
}) {
  const [rects, setRects] = useState<
    Array<HighlightRect & { id: string; draft?: boolean; origin?: string }>
  >([]);
  useLayoutEffect(() => {
    if (!root) {
      setRects([]);
      return;
    }
    const measure = () => {
      setRects(
        marks.flatMap((mark) => {
          if (mark.origin === "element" || !mark.exact) {
            const rect = elementRect(root, mark.componentId);
            return rect ? [{ ...rect, id: mark.id, draft: mark.draft, origin: "element" }] : [];
          }
          return quoteRects(root, mark.componentId, mark.exact).map((rect) => ({
            ...rect,
            id: mark.id,
            draft: mark.draft,
            origin: "selection",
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

  const select = (event: ReactMouseEvent<HTMLButtonElement>, id: string) => {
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
          data-origin={rect.origin}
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
  draftCount,
  onSelect,
  onDiscard,
  onResolve,
  onReply,
}: {
  drafts: DraftComment[];
  threads: PresentedComment[];
  replies: Map<string, PresentedComment[]>;
  activeId?: string;
  sendState: "idle" | "sending" | "sent" | "error";
  draftCount: number;
  onSelect: (id: string) => void;
  onDiscard: (localId: string) => void;
  onResolve?: (feedbackId: string) => void;
  onReply: (target: CommentTarget, quote: string) => void;
}) {
  return (
    <aside className="rail" aria-label="Review comments">
      <div className="rail-sticky">
        <h2>Review</h2>
        <p className="hint">
          {sendState === "sent"
            ? "On disk. No drafts."
            : sendState === "error"
              ? "Batch could not be submitted."
              : draftCount > 0
                ? `${draftCount} draft${draftCount === 1 ? " stays" : "s stay"} in this browser until Send batch.`
                : "Drafts stay in this browser until Send batch. Submitted lines are already on disk."}
        </p>
      </div>
      <div className="thread">
        {drafts.map((draft) => (
          <div
            key={draft.localId}
            className="comment"
            data-active={activeId === draft.localId ? "" : undefined}
          >
            <div className="author">
              <span className="who">You</span>
              <span className="pill draft">draft</span>
            </div>
            {draft.target.text_quote ? (
              <blockquote className="quote">{draft.target.text_quote.exact}</blockquote>
            ) : null}
            <button
              type="button"
              className="comment-focus"
              aria-label="Focus this draft"
              onClick={() => onSelect(draft.localId)}
            >
              <p className="text">{draft.body}</p>
            </button>
            <button type="button" className="discard" onClick={() => onDiscard(draft.localId)}>
              Discard
            </button>
          </div>
        ))}
        {threads.map(({ comment, anchor }) => (
          <CommentCard
            key={comment.feedback_id}
            comment={comment}
            stale={anchor.status === "stale"}
            active={activeId === comment.feedback_id}
            replies={replies.get(comment.feedback_id) ?? []}
            onSelect={() => onSelect(comment.feedback_id)}
            onResolve={onResolve}
            onReply={onReply}
          />
        ))}
      </div>
    </aside>
  );
}

function CommentCard({
  comment,
  stale,
  active,
  replies,
  nested = false,
  onSelect,
  onResolve,
  onReply,
}: {
  comment: SubmittedComment;
  stale: boolean;
  active: boolean;
  replies: PresentedComment[];
  nested?: boolean;
  onSelect: () => void;
  onResolve?: (feedbackId: string) => void;
  onReply: (target: CommentTarget, quote: string) => void;
}) {
  const author = comment.author === "agent" ? "Agent" : "You";
  const pill =
    comment.author === "agent" ? "on disk" : stale ? "stale target" : "submitted";
  return (
    <>
      <div className={nested ? "comment nested" : "comment"} data-active={active ? "" : undefined}>
        <div className="author">
          <span className="who">{author}</span>
          {comment.at ? <time dateTime={comment.at}>{formatTime(comment.at)}</time> : null}
          <span className={stale ? "pill stale" : "pill"}>{pill}</span>
        </div>
        {comment.author !== "agent" && comment.target.text_quote ? (
          <blockquote className="quote">{comment.target.text_quote.exact}</blockquote>
        ) : null}
        <button
          type="button"
          className="comment-focus"
          aria-label={comment.author === "agent" ? "Focus this agent reply" : "Focus this comment"}
          onClick={onSelect}
        >
          <p className="text">{comment.body}</p>
        </button>
        {comment.author !== "agent" && !comment.in_reply_to ? (
          <button
            type="button"
            className="reply"
            onClick={() =>
              onReply(comment.target, comment.target.text_quote?.exact ?? "")
            }
          >
            Reply
          </button>
        ) : null}
        {onResolve && !comment.in_reply_to ? (
          <button type="button" className="discard" onClick={() => onResolve(comment.feedback_id)}>
            Resolve
          </button>
        ) : null}
      </div>
      {replies.map((reply) => (
        <CommentCard
          key={reply.comment.feedback_id}
          comment={reply.comment}
          stale={reply.anchor.status === "stale"}
          active={false}
          replies={[]}
          nested
          onSelect={onSelect}
          onReply={onReply}
        />
      ))}
    </>
  );
}

export function useCommentCapture(
  root: HTMLElement | null,
  revision: string,
  enabled: boolean,
  composing: boolean,
  onCapture: (target: CommentTarget, quote: string) => void,
) {
  useEffect(() => {
    if (!enabled || composing) return;
    const apply = () => {
      if (!root) return;
      const captured = captureCommentTarget(root, revision);
      if (!captured) return;
      onCapture(captured.target, captured.target.text_quote?.exact.trim() ?? "");
    };
    let timer = 0;
    const schedule = (delay: number) => {
      window.clearTimeout(timer);
      timer = window.setTimeout(apply, delay);
    };
    const onMouseUp = (event: Event) => {
      if (event.target instanceof Element && event.target.closest("[data-comment-ui]")) return;
      if (selectedQuoteIn(root ?? document.body).length < 2) return;
      apply();
    };
    const onSelectionChange = () => {
      if (selectedQuoteIn(root ?? document.body).length < 2) return;
      schedule(120);
    };
    document.addEventListener("selectionchange", onSelectionChange);
    root?.addEventListener("mouseup", onMouseUp);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("selectionchange", onSelectionChange);
      root?.removeEventListener("mouseup", onMouseUp);
    };
  }, [enabled, composing, root, revision, onCapture]);
}
