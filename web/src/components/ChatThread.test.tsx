import { afterEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  render,
  screen,
  fireEvent,
  waitFor,
} from "@testing-library/react";

afterEach(() => cleanup());
import { ChatThread } from "./ChatThread";
import type { Agent, RuntimeStatus } from "../types";

// jsdom does not implement scrollIntoView (ChatThread auto-scrolls on new messages).
Element.prototype.scrollIntoView = vi.fn();

const agent: Agent = {
  id: "a1",
  name: "Chief of Staff",
  role: "Coordinates",
  avatarEmoji: "🟣",
  avatarColor: "#7C5CFF",
  systemPrompt: "sys",
  workspacePath: ".",
  model: null,
  opencodeSessionId: null,
  status: "idle",
  unreadCount: 0,
  lastMessagePreview: "",
  lastActiveAt: "2026-01-01T00:00:00Z",
  createdAt: "2026-01-01T00:00:00Z",
};

const runtime: RuntimeStatus = {
  opencodeConnected: true,
  opencodeUrl: "http://127.0.0.1:4096",
  opencodeVersion: "2.5.1",
  lastError: null,
  killSwitchPaused: false,
  workspaceDir: ".",
  dataDir: ".",
};

function renderThread(onSendMessage: (content: string) => Promise<void>) {
  return render(
    <ChatThread
      agent={agent}
      messages={[]}
      runtime={runtime}
      inspectorOpen={true}
      onToggleInspector={vi.fn()}
      onSendMessage={onSendMessage}
      onResolveApproval={vi.fn().mockResolvedValue(undefined)}
      onTriggerDream={vi.fn().mockResolvedValue(undefined)}
      activeRun={null}
      streamingText=""
      activityNotes={[]}
      onCancelRun={vi.fn().mockResolvedValue(undefined)}
    />,
  );
}

describe("ChatThread composer reliability", () => {
  it("preserves the draft and shows an error when sending fails", async () => {
    const onSend = vi.fn().mockRejectedValue(new Error("OpenCode unreachable"));
    renderThread(onSend);
    const box = screen.getByLabelText(
      "Message Chief of Staff",
    ) as HTMLTextAreaElement;
    fireEvent.change(box, { target: { value: "hello needs a reply" } });
    fireEvent.click(screen.getByLabelText("Send message"));
    await waitFor(() => expect(screen.getByRole("alert")).toBeTruthy());
    expect(screen.getByRole("alert").textContent).toContain(
      "OpenCode unreachable",
    );
    expect(box.value).toBe("hello needs a reply");
    expect(onSend).toHaveBeenCalledWith("hello needs a reply");
  });

  it("clears the composer only after a successful send", async () => {
    const onSend = vi.fn().mockResolvedValue(undefined);
    renderThread(onSend);
    const box = screen.getByLabelText(
      "Message Chief of Staff",
    ) as HTMLTextAreaElement;
    fireEvent.change(box, { target: { value: "all good" } });
    fireEvent.click(screen.getByLabelText("Send message"));
    await waitFor(() => expect(box.value).toBe(""));
    expect(onSend).toHaveBeenCalledWith("all good");
  });

  it("shows the stop control while a run is active", () => {
    render(
      <ChatThread
        agent={agent}
        messages={[]}
        runtime={runtime}
        inspectorOpen={true}
        onToggleInspector={vi.fn()}
        onSendMessage={vi.fn().mockResolvedValue(undefined)}
        onResolveApproval={vi.fn().mockResolvedValue(undefined)}
        onTriggerDream={vi.fn().mockResolvedValue(undefined)}
        activeRun={{
          id: "run-1",
          agentId: "a1",
          kind: "chat",
          status: "running",
          title: "t",
          routineId: null,
          opencodeSessionId: "s1",
          promptPreview: "",
          resultPreview: "",
          error: null,
          createdAt: "2026-01-01T00:00:00Z",
          startedAt: null,
          finishedAt: null,
        }}
        streamingText="partial answer"
        activityNotes={["tool bash"]}
        onCancelRun={vi.fn().mockResolvedValue(undefined)}
      />,
    );
    expect(screen.getByLabelText("Stop the running turn")).toBeTruthy();
    expect(screen.getByText("Working")).toBeTruthy();
    expect(screen.getByText("partial answer")).toBeTruthy();
  });
});

it("preserves edits made while a turn is being queued", async () => {
  let resolve!: () => void;
  renderThread(
    () =>
      new Promise<void>((done) => {
        resolve = done;
      }),
  );
  const box = screen.getByLabelText(
    "Message Chief of Staff",
  ) as HTMLTextAreaElement;
  fireEvent.change(box, { target: { value: "one" } });
  fireEvent.click(screen.getByLabelText("Send message"));
  fireEvent.change(box, { target: { value: "two" } });
  resolve();
  await waitFor(() =>
    expect(
      (screen.getByLabelText("Send message") as HTMLButtonElement).disabled,
    ).toBe(false),
  );
  expect(box.value).toBe("two");
});
