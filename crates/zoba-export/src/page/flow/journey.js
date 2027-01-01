//
//  Zoba
//  journey.js
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2027 Codecraft Solutions.
//
// Where one is among the screens, and how one got there. The same as `Play` in zoba-hand does it, which a test
// holds it against. It knows nothing about the page it is in.

function journey(screens, start) {
  const spotAt = (id) => ({ base: { id, down: 0 }, over: [], came: "none" });
  const copy = (spot) => ({
    base: { ...spot.base },
    over: spot.over.map((own) => ({ ...own })),
    came: spot.came,
  });
  const ids = (spot) => [spot.base.id, ...spot.over.map((own) => own.id)].join(" ");
  const pageOf = (id) => screens.find((own) => own.id === id)?.page;
  let now = spotAt(start);
  const past = [];

  const order = () => {
    const page = pageOf(now.base.id);
    return screens.filter((own) => own.page === page && own.isInOrder).map((own) => own.id);
  };
  const show = (next, move, isBack) => {
    const was = now;
    now = next;
    return { was, now, move, isBack };
  };
  const goTo = (next, move) => {
    if (ids(next) === ids(now)) return null;
    next.came = move;
    past.push(copy(now));
    return show(next, move, false);
  };

  return {
    /** What is shown now: a screen, and those that lie over it. */
    now: () => now,
    order,
    /** Goes so many screens on or back. After the last there is nothing more. */
    step(by, move = "none") {
      const all = order();
      const at = all.indexOf(now.base.id);
      const to = Math.min(at < 0 ? 0 : Math.max(at + by, 0), all.length - 1);
      return to < 0 || to === at ? null : goTo(spotAt(all[to]), move);
    },
    goToEnd(isLast) {
      const all = order();
      return all.length ? goTo(spotAt(all[isLast ? all.length - 1 : 0]), "none") : null;
    },
    /** Goes back to where one came from. */
    back() {
      const before = past.pop();
      return before ? show(before, now.came, true) : null;
    },
    /** Takes away the screen that lies over the others. */
    close() {
      if (!now.over.length) return null;
      const under = copy(now);
      const { move } = under.over.pop();
      if (past.length && ids(past[past.length - 1]) === ids(under)) past.pop();
      return show(under, move, true);
    },
    /** Does what a link says. */
    follow({ to, isOver, move }) {
      if (to === "back") return this.back();
      if (to === "next") return this.step(1, move);
      if (!isOver) return goTo(spotAt(to), move);
      const next = copy(now);
      next.over.push({ id: to, down: 0, move });
      return goTo(next, move);
    },
  };
}
