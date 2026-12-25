//
//  Zoba
//  usePicked.test.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

import { act, renderHook } from "@testing-library/react";
import { type Look, loadLook } from "../lib/looks";
import { usePicked } from "./usePicked";

vi.mock("../lib/looks", async (own) => ({ ...(await own<typeof import("../lib/looks")>()), loadLook: vi.fn() }));

/** Looks that arrive when a test says so. */
function slowly() {
  const coming = new Map<string, { readonly come: () => void; readonly fail: () => void }>();
  vi.mocked(loadLook).mockImplementation(
    (name) =>
      new Promise((done, failed) => {
        coming.set(name, { come: () => done({} as Look), fail: () => failed(new Error("offline")) });
      }),
  );
  return (name: string, how: "come" | "fail") => act(async () => coming.get(name)?.[how]());
}

describe("picking a look", () => {
  it("shows it once it is there", async () => {
    const [arrive, show] = [slowly(), vi.fn(async () => {})];
    const { result } = renderHook(() => usePicked("current", show));
    act(() => void result.current.pick("velvet"));
    expect(result.current.wanted).toBe("velvet");
    expect(show).not.toHaveBeenCalled();
    await arrive("velvet", "come");
    expect(show).toHaveBeenCalledExactlyOnceWith("velvet");
    expect(result.current.hasFailed).toBe(false);
  });

  it("shows only the last one, whatever arrives after it", async () => {
    const [arrive, show] = [slowly(), vi.fn(async () => {})];
    const { result } = renderHook(() => usePicked("current", show));
    act(() => void result.current.pick("velvet"));
    act(() => void result.current.pick("poster"));
    await arrive("poster", "come");
    await arrive("velvet", "come");
    expect(show.mock.calls).toEqual([["poster"]]);
    expect(result.current.wanted).toBe("poster");
  });

  it("says when the last one couldn't be loaded, until another one is there", async () => {
    const [arrive, show] = [slowly(), vi.fn(async () => {})];
    const { result } = renderHook(() => usePicked("current", show));
    act(() => void result.current.pick("chalk"));
    act(() => void result.current.pick("velvet"));
    await arrive("chalk", "fail");
    expect(result.current.hasFailed).toBe(false);
    await arrive("velvet", "fail");
    expect(result.current.hasFailed).toBe(true);
    expect(show).not.toHaveBeenCalled();
    act(() => void result.current.pick("poster"));
    await arrive("poster", "come");
    expect(result.current.hasFailed).toBe(false);
  });

  it("follows the address when that changes by itself, as with a link or the Back button", async () => {
    const [arrive, show] = [slowly(), vi.fn(async () => {})];
    const { result, rerender } = renderHook(({ shown }) => usePicked(shown, show), { initialProps: { shown: "velvet" } });
    act(() => void result.current.pick("chalk"));
    await arrive("chalk", "fail");
    expect(result.current).toMatchObject({ wanted: "chalk", hasFailed: true });
    rerender({ shown: "current" });
    expect(result.current).toMatchObject({ wanted: "current", hasFailed: false });
    // One that was on its way before that comes too late.
    act(() => void result.current.pick("poster"));
    rerender({ shown: "velvet" });
    await arrive("poster", "come");
    expect(show).not.toHaveBeenCalled();
    expect(result.current.wanted).toBe("velvet");
  });

  it("isn't misled by the address of the one before, which may arrive late", async () => {
    const [arrive, show] = [slowly(), vi.fn(async () => {})];
    const { result, rerender } = renderHook(({ shown }) => usePicked(shown, show), { initialProps: { shown: "current" } });
    act(() => void result.current.pick("velvet"));
    await arrive("velvet", "come");
    act(() => void result.current.pick("poster"));
    rerender({ shown: "velvet" });
    expect(result.current.wanted).toBe("poster");
    await arrive("poster", "come");
    rerender({ shown: "poster" });
    expect(show.mock.calls).toEqual([["velvet"], ["poster"]]);
    expect(result.current.wanted).toBe("poster");
  });
});
