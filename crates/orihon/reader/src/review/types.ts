export type SourceRevision = `sha256:${string}` | string;

export type SourceSpan = {
  start: number;
  end: number;
  line: number;
  column: number;
};

export type TextQuote = {
  exact: string;
  prefix: string;
  suffix: string;
};

export type CommentOrigin = "selection" | "element";

export type CommentTarget = {
  component_id: string;
  source_span?: SourceSpan;
  text_quote?: TextQuote;
  origin?: CommentOrigin;
  revision: SourceRevision;
};

export type DraftFeedbackItem =
  | { kind: "comment"; body: string; target: CommentTarget }
  | { kind: "response"; question_id: string; value: unknown };

export type CommentAuthor = "you" | "agent";

export type SubmittedComment = {
  feedback_id: string;
  body: string;
  target: CommentTarget;
  author?: CommentAuthor;
  at?: string;
  in_reply_to?: string;
};

export type FeedbackEvent =
  | {
      format: "orihon.feedback/v1";
      seq: number;
      type: "batch_submitted";
      at?: string;
      items: Array<
        | ({ kind: "comment" } & SubmittedComment)
        | {
            kind: "response";
            feedback_id: string;
            question_id: string;
            value: unknown;
          }
      >;
    }
  | {
      format: "orihon.feedback/v1";
      seq: number;
      type: "agent_replied";
      at?: string;
      comment_id: string;
      reply_id: string;
      body: string;
    }
  | {
      format: "orihon.feedback/v1";
      seq: number;
      type: "agent_acknowledged";
      at?: string;
    }
  | {
      format: "orihon.feedback/v1";
      seq: number;
      type: "comment_resolved";
      at?: string;
      feedback_id: string;
    };

export const commentsFromEvents = (events: FeedbackEvent[]): SubmittedComment[] => {
  const comments: SubmittedComment[] = [];
  const resolved = new Set<string>();
  for (const event of events) {
    if (event.type === "batch_submitted") {
      for (const item of event.items) {
        if (item.kind !== "comment") continue;
        comments.push({
          ...item,
          author: "you",
          at: event.at,
        });
      }
    }
    if (event.type === "agent_replied") {
      const parent = comments.find((comment) => comment.feedback_id === event.comment_id);
      comments.push({
        feedback_id: event.reply_id,
        body: event.body,
        author: "agent",
        at: event.at,
        in_reply_to: event.comment_id,
        target: parent?.target ?? {
          component_id: "unknown",
          revision: "unknown revision",
        },
      });
    }
    if (event.type === "comment_resolved") {
      resolved.add(event.feedback_id);
    }
  }
  return comments.filter(
    (comment) =>
      !resolved.has(comment.feedback_id) &&
      !resolved.has(comment.in_reply_to ?? ""),
  );
};
