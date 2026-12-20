import { expect, mock, test } from "bun:test";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { createRef } from "react";
import { DEFAULT_APP_SETTINGS } from "../app-settings";
import { ShellPromptNotReadyError } from "../terminal-command-bar";
import TerminalCommandBar from "./TerminalCommandBar";

test("completes remote names and paths, then sends only on explicit submission", async () => {
  let finishSend!: () => void;
  const submit = mock(
    (_command: string) =>
      new Promise<void>((resolve) => {
        finishSend = resolve;
      }),
  );
  mockIPC((command) => {
    if (command === "ssh_command_names") return ["/home/test", ["docker"]];
    if (command === "sftp_list")
      return { path: "/home/test", entries: [{ name: "test dir", kind: "directory" }] };
    throw new Error(command);
  });
  const view = render(
    <TerminalCommandBar
      connected
      getDirectory={() => "/home/test"}
      getHistory={() => []}
      hostId="test-host"
      inputRef={createRef<HTMLInputElement>()}
      onFocusTerminal={() => undefined}
      onReattachShell={async () => undefined}
      onSubmit={submit}
      sessionId="test-session"
      settings={DEFAULT_APP_SETTINGS}
    />,
  );
  try {
    const input = screen.getByRole("textbox", { name: "命令输入框" }) as HTMLInputElement;
    fireEvent.change(input, { target: { value: "doc" } });
    input.setSelectionRange(3, 3);
    fireEvent.keyDown(input, { key: "Tab" });
    await waitFor(() => expect(input.value).toBe("docker "));
    expect(submit).toHaveBeenCalledTimes(0);

    fireEvent.change(input, { target: { value: "cd t" } });
    input.setSelectionRange(4, 4);
    fireEvent.keyDown(input, { key: "Tab" });
    await waitFor(() => expect(input.value).toBe("cd 'test dir/'"));
    expect(submit).toHaveBeenCalledTimes(0);
    input.focus();
    fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(submit).toHaveBeenCalledWith("cd 'test dir/'"));
    expect(input.disabled).toBe(false);
    expect(input.readOnly).toBe(true);
    expect(document.activeElement).toBe(input);
    fireEvent.keyDown(input, { key: "Enter" });
    expect(submit).toHaveBeenCalledTimes(1);
    finishSend();
    await waitFor(() => expect(input.value).toBe(""));
    expect(document.activeElement).toBe(input);
  } finally {
    view.unmount();
    clearMocks();
  }
});

test("reconnects a new shell before resending a prompt-blocked command", async () => {
  let attempts = 0;
  const submit = mock(async (_command: string) => {
    attempts += 1;
    if (attempts === 1) throw new ShellPromptNotReadyError();
  });
  let finishReattach!: () => void;
  const reattach = mock(
    () =>
      new Promise<void>((resolve) => {
        finishReattach = resolve;
      }),
  );
  const view = render(
    <TerminalCommandBar
      connected
      getDirectory={() => "/home/test"}
      getHistory={() => []}
      hostId="test-host"
      inputRef={createRef<HTMLInputElement>()}
      onFocusTerminal={() => undefined}
      onReattachShell={reattach}
      onSubmit={submit}
      sessionId="test-session"
      settings={DEFAULT_APP_SETTINGS}
    />,
  );
  try {
    const input = screen.getByRole("textbox", { name: "命令输入框" }) as HTMLInputElement;
    fireEvent.change(input, { target: { value: "cd /srv/app" } });
    fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() =>
      expect(screen.getByRole("status").textContent).toContain("请等待终端回到 Shell 提示符再发送"),
    );
    expect(submit).toHaveBeenCalledTimes(1);
    expect(input.value).toBe("cd /srv/app");

    fireEvent.click(screen.getByRole("button", { name: "重新接入当前 Shell" }));
    expect(reattach).toHaveBeenCalledTimes(1);
    await waitFor(() =>
      expect(screen.getByRole("status").textContent).toContain("正在重新接入当前 Shell"),
    );
    expect(input.readOnly).toBe(true);

    finishReattach();
    await waitFor(() => expect(submit).toHaveBeenCalledTimes(2));
    expect(submit).toHaveBeenLastCalledWith("cd /srv/app");
    await waitFor(() => expect(input.value).toBe(""));
    expect(input.readOnly).toBe(false);
    expect(screen.queryByRole("status")).toBeNull();
  } finally {
    view.unmount();
    clearMocks();
  }
});
