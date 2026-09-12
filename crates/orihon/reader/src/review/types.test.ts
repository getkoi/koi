import { describe, expect, it } from "vitest";

import { commentsFromEvents } from "./types";

describe("commentsFromEvents", () => {
  it("labels human comments You and threads agent replies", () => {
    const comments = commentsFromEvents([
      {
        format: "orihon.feedback/v1",
        seq: 1,
        type: "batch_submitted",
        at: "2026-09-10T20:00:00Z",
        items: [
          {
            kind: "comment",
            feedback_id: "comment-1",
            body: "Show the crash-recovery case.",
            author: "you",
            target: { component_id: "risk", revision: "sha256:old" },
          },
        ],
      },
      {
        format: "orihon.feedback/v1",
        seq: 2,
        type: "agent_replied",
        at: "2026-09-10T20:01:00Z",
        comment_id: "comment-1",
        reply_id: "reply-1",
        body: "Recovery is a stale PID descriptor.",
      },
    ]);

    expect(comments[0]?.author).toBe("you");
    expect(comments[1]).toMatchObject({
      author: "agent",
      in_reply_to: "comment-1",
      body: "Recovery is a stale PID descriptor.",
    });
  });

  it("hides comments after a comment_resolved event", () => {
    const comments = commentsFromEvents([
      {
        format: "orihon.feedback/v1",
        seq: 1,
        type: "batch_submitted",
        at: "2026-09-10T20:00:00Z",
        items: [
          {
            kind: "comment",
            feedback_id: "comment-1",
            body: "Show the crash-recovery case.",
            author: "you",
            target: { component_id: "risk", revision: "sha256:old" },
          },
        ],
      },
      {
        format: "orihon.feedback/v1",
        seq: 2,
        type: "comment_resolved",
        feedback_id: "comment-1",
      },
    ]);

    expect(comments).toEqual([]);
  });
});
