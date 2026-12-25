//
//  Zoba
//  browser.ts
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

// What jsdom leaves out of a browser: what a visitor's computer prefers, and
// what tells when something can be seen.
import { vi } from "vitest";

interface Likes {
  readonly dark?: boolean;
  readonly still?: boolean;
  /** Whether the screen is a phone's. */
  readonly narrow?: boolean;
}

/** Sets what the visitor’s computer prefers. `turnDark` changes it later, as an evening does. */
export function prefers(likes: Likes): { readonly turnDark: () => void } {
  let { dark = false } = likes;
  const listeners = new Set<() => void>();
  vi.stubGlobal("matchMedia", (query: string) => ({
    get matches() {
      if (query.includes("max-width")) return likes.narrow === true;
      return (query.includes("dark") && dark) || (query.includes("reduced-motion") && likes.still === true);
    },
    addEventListener: (_: string, own: () => void) => listeners.add(own),
    removeEventListener: (_: string, own: () => void) => listeners.delete(own),
  }));
  return {
    turnDark: () => {
      dark = true;
      for (const own of listeners) own();
    },
  };
}

interface Watched {
  /** Says how much of what is watched is in view now, from 0 to 1. */
  readonly see: (part: number) => void;
  readonly isWatched: () => boolean;
}

/** Stands in for the browser that tells when something comes into view. */
export function watchView(): Watched {
  let tell: ((all: readonly { readonly isIntersecting: boolean; readonly intersectionRatio: number }[]) => void) | null = null;
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      constructor(own: typeof tell) {
        tell = own;
      }
      observe() {}
      disconnect() {
        tell = null;
      }
    },
  );
  return {
    see: (part) => tell?.([{ isIntersecting: part > 0, intersectionRatio: part }]),
    isWatched: () => tell !== null,
  };
}

/** Stands in for the browser that tells when something changes its size. */
export function watchSize(): { readonly change: () => void } {
  const all = new Set<() => void>();
  vi.stubGlobal(
    "ResizeObserver",
    class {
      readonly own: () => void;
      constructor(own: () => void) {
        this.own = own;
      }
      observe() {
        all.add(this.own);
      }
      disconnect() {
        all.delete(this.own);
      }
    },
  );
  return { change: () => all.forEach((own) => own()) };
}

/** Puts an element at a place on the screen, which jsdom doesn't work out. */
export function putAt(element: Element, box: { readonly x: number; readonly y: number; readonly w: number; readonly h: number }): void {
  element.getBoundingClientRect = () => new DOMRect(box.x, box.y, box.w, box.h);
}

/** Lets things be copied, or refuses it. The answer has all that was copied. */
export function clipboard(works: boolean): readonly string[] {
  const copied: string[] = [];
  const writeText = async (text: string) => {
    if (!works) throw new Error("not allowed");
    copied.push(text);
  };
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
  return copied;
}
