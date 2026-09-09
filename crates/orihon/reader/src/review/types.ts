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

export type CommentTarget = {
  component_id: string;
  source_span?: SourceSpan;
  text_quote?: TextQuote;
  revision: SourceRevision;
};

export type DraftFeedbackItem =
  | { kind: "comment"; body: string; target: CommentTarget }
  | { kind: "response"; question_id: string; value: unknown };

export type SubmittedComment = {
  feedback_id: string;
  body: string;
  target: CommentTarget;
};

export type FeedbackEvent = {
  format: "orihon.feedback/v1";
  seq: number;
  type: "batch_submitted";
  items: Array<
    | ({ kind: "comment" } & SubmittedComment)
    | {
        kind: "response";
        feedback_id: string;
        question_id: string;
        value: unknown;
      }
  >;
};
