import { useCallback, useEffect, useState } from "react";

import { catalog } from "./catalog/catalog";
import { Gallery } from "./gallery/Gallery";
import { parseArtifact } from "./mdx/parse";
import type { Diagnostic, RenderNode } from "./mdx/types";
import { Reader } from "./reader/Reader";
import { commentsFromEvents, type DraftFeedbackItem, type FeedbackEvent, type SubmittedComment } from "./review/types";

type LoadedArtifact = {
  document?: RenderNode;
  diagnostics: Diagnostic[];
  revision: string;
};

export function App() {
  const params = new URLSearchParams(window.location.search);
  const artifactId = params.get("artifact");
  const gallery =
    window.location.pathname === "/gallery" || params.get("gallery") === "1";
  const [artifact, setArtifact] = useState<LoadedArtifact | undefined>();
  const [failure, setFailure] = useState<string | undefined>();
  const [submittedComments, setSubmittedComments] = useState<SubmittedComment[]>([]);
  const [assetVersion, setAssetVersion] = useState(0);

  const loadSource = useCallback(
    async (signal?: AbortSignal) => {
      if (!artifactId) return;
      const response = await fetch(
        `/v1/artifacts/${encodeURIComponent(artifactId)}/source`,
        { signal },
      );
      if (!response.ok) {
        throw new Error(`Source request failed with HTTP ${response.status}`);
      }
      const source = await response.text();
      const parsed = parseArtifact(source, "artifact.mdx", undefined, catalog);
      setArtifact((current) => ({
        document: parsed.root ?? current?.document,
        diagnostics: parsed.diagnostics,
        revision:
          response.headers.get("x-orihon-revision") ??
          current?.revision ??
          "unknown revision",
      }));
    },
    [artifactId],
  );

  const loadFeedback = useCallback(async () => {
    if (!artifactId) return;
    const response = await fetch(
      `/v1/artifacts/${encodeURIComponent(artifactId)}/feedback?since=0`,
    );
    if (!response.ok) return;
    const events = (await response.json()) as FeedbackEvent[];
    setSubmittedComments(commentsFromEvents(events));
  }, [artifactId]);

  useEffect(() => {
    if (!artifactId) {
      if (!gallery) {
        setFailure("The reader URL does not identify an artifact.");
      }
      return;
    }
    const controller = new AbortController();
    void loadSource(controller.signal)
      .catch((error: unknown) => {
        if (!controller.signal.aborted) setFailure(String(error));
      });
    return () => controller.abort();
  }, [artifactId, gallery, loadSource]);

  useEffect(() => {
    void loadFeedback();
  }, [loadFeedback]);

  useEffect(() => {
    if (!artifactId) return;
    const interval = window.setInterval(() => {
      void fetch(`/v1/artifacts/${encodeURIComponent(artifactId)}/diagnostics`)
        .then(async (response) => {
          if (!response.ok) return;
          const diagnostics = (await response.json()) as Diagnostic[];
          setArtifact((current) =>
            current ? { ...current, diagnostics } : current,
          );
        })
        .catch(() => undefined);
    }, 750);
    return () => window.clearInterval(interval);
  }, [artifactId]);

  useEffect(() => {
    if (!artifactId || typeof EventSource === "undefined") return;
    const events = new EventSource(
      `/v1/artifacts/${encodeURIComponent(artifactId)}/events`,
    );
    events.addEventListener("revision_changed", () => {
      setAssetVersion((version) => version + 1);
      void loadSource().catch((error: unknown) => setFailure(String(error)));
    });
    events.addEventListener("feedback_submitted", () => {
      void loadFeedback();
    });
    events.addEventListener("agent_replied", () => {
      void loadFeedback();
    });
    events.addEventListener("comment_resolved", () => {
      void loadFeedback();
    });
    return () => events.close();
  }, [artifactId, loadFeedback, loadSource]);

  const submit = async (items: DraftFeedbackItem[]) => {
    if (!artifactId) return;
    const response = await fetch(
      `/v1/artifacts/${encodeURIComponent(artifactId)}/batches`,
      {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ items }),
      },
    );
    if (!response.ok) {
      throw new Error(`Feedback submission failed with HTTP ${response.status}`);
    }
    await loadFeedback();
  };

  const resolve = async (feedbackId: string) => {
    if (!artifactId) return;
    const response = await fetch(
      `/v1/artifacts/${encodeURIComponent(artifactId)}/resolutions`,
      {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ feedback_id: feedbackId }),
      },
    );
    if (!response.ok) {
      throw new Error(`Comment resolve failed with HTTP ${response.status}`);
    }
    await loadFeedback();
  };

  if (gallery) {
    return <Gallery artifactId={artifactId} />;
  }
  if (failure) {
    return <Failure message={failure} />;
  }
  if (!artifact) {
    return (
      <main className="reader-loading" aria-live="polite">
        Opening artifact…
      </main>
    );
  }
  if (!artifact.document) {
    return (
      <main className="reader-error">
        <h1>This artifact could not be rendered</h1>
        <p>Run <code>orihon check</code> and repair these diagnostics:</p>
        <ul>
          {artifact.diagnostics.map((diagnostic) => (
            <li key={`${diagnostic.line}:${diagnostic.column}:${diagnostic.rule}`}>
              <code>{diagnostic.rule}</code> at {diagnostic.line}:{diagnostic.column} —{" "}
              {diagnostic.message}
            </li>
          ))}
        </ul>
      </main>
    );
  }
  return (
    <Reader
      document={artifact.document}
      artifactId={artifactId ?? "unknown"}
      revision={artifact.revision}
      assetVersion={String(assetVersion)}
      diagnostics={artifact.diagnostics}
      submittedComments={submittedComments}
      onSubmit={submit}
      onResolve={resolve}
    />
  );
}

function Failure({ message }: { message: string }) {
  return (
    <main className="reader-error" role="alert">
      <h1>Orihon could not open this artifact</h1>
      <p>{message}</p>
    </main>
  );
}
