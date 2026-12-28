import { afterEach, it, expect, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { Setup } from "./Setup";
import { MemoryView } from "./SecondaryViews";
import { api } from "../api";
import type { Agent } from "../types";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

it("leaves the workspace empty until explicit creation and submits the chosen identity", async () => {
  const create = vi
    .spyOn(api, "createAgent")
    .mockResolvedValue({ id: "new" } as Agent);
  const done = vi.fn();
  render(
    <Setup
      first
      runtime={null}
      onRefresh={vi.fn()}
      onCreated={done}
      onCancel={vi.fn()}
    />,
  );
  const click = (name: string) =>
    fireEvent.click(screen.getByRole("button", { name }));
  click("Continue");
  click("Continue offline");
  click("Choose avatar");
  expect(
    within(screen.getByRole("group", { name: "Avatars" })).getAllByRole(
      "button",
    ),
  ).toHaveLength(24);
  expect(
    within(screen.getByRole("group", { name: "Colors" })).getAllByRole(
      "button",
    ),
  ).toHaveLength(12);
  click("Miso");
  click("Honey");
  fireEvent.change(screen.getByLabelText("Name"), {
    target: { value: "June" },
  });
  fireEvent.change(screen.getByLabelText("Role or goal"), {
    target: { value: "Help me plan" },
  });
  expect(create).not.toHaveBeenCalled();
  click("Create Bud");
  await waitFor(() => expect(done).toHaveBeenCalledWith({ id: "new" }, ""));
  expect(create).toHaveBeenCalledTimes(1);
  expect(create).toHaveBeenCalledWith(
    expect.objectContaining({
      name: "June",
      role: "Help me plan",
      avatarEmoji: "bud:Miso",
      avatarColor: "#ffce58",
    }),
  );
});

it("loads saved memory and keeps draft text separate across scopes", () => {
  const file = {
    name: "profile.md",
    agentId: "new",
    scope: "agent",
    updatedAt: "now",
    content: "Private",
  };
  render(
    <MemoryView
      userFiles={[{ ...file, scope: "user", agentId: null, content: "Shared" }]}
      agentFiles={[file]}
      agentName="June"
      agentId="new"
      onSaveFile={vi.fn()}
      onTriggerDream={vi.fn()}
    />,
  );
  const box = screen.getByLabelText("Edit profile.md") as HTMLTextAreaElement;
  expect(box.value).toBe("Private");
  fireEvent.change(box, { target: { value: "Unpublished" } });
  fireEvent.click(screen.getByRole("tab", { name: /Shared/ }));
  expect(box.value).toBe("Shared");
  fireEvent.click(screen.getByRole("tab", { name: /June/ }));
  expect(box.value).toBe("Unpublished");
});
