//
//  Zoba
//  player.js
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2027 Codecraft Solutions.
//
// Shows the screens of a page one at a time, as big as the window lets them be, and leads from one to the next.

{
  const PHONE = 600;
  const IN = 300;
  const OUT = 200;
  const HINT = 900;
  const LINK = "[data-go], [data-turn]";

  const flow = document.querySelector("[data-flow]");
  const sections = new Map([...flow.children].map((own) => [own.dataset.screen, own]));
  const screens = [...sections.values()].map((own) => ({
    id: own.dataset.screen,
    page: own.dataset.page,
    isInOrder: !("apart" in own.dataset),
  }));
  const wanted = location.hash.slice(1);
  const trip = journey(screens, sections.has(wanted) ? wanted : flow.dataset.start);

  // Each picture is in the file once, however often it is shown.
  const pictures = JSON.parse(document.querySelector("[data-pictures]").textContent);
  for (const own of flow.querySelectorAll("[data-picture]")) own.src = pictures[own.dataset.picture];

  const make = (name) => {
    const own = document.createElement("div");
    own.dataset[name] = "";
    return own;
  };
  const frame = make("frame");
  const stage = make("stage");
  frame.append(stage);
  document.body.append(frame);

  const sizeOf = (section) => [Number(section.dataset.w), Number(section.dataset.h)];
  const scrollOf = (section) => section.querySelector(":scope > [data-scroll]");
  const shown = () => [...stage.children].filter((own) => "screen" in own.dataset);
  const top = () => shown().at(-1);

  /** Puts the bars that stay where they belong while their screen scrolls. */
  const hold = (section) => {
    const seen = section.clientHeight;
    const down = scrollOf(section).scrollTop;
    for (const bar of section.querySelectorAll(":scope > [data-bar]")) {
      const [above, under, high] = ["above", "under", "high"].map((name) => Number(bar.dataset[name]));
      let at = Math.max(above - down, 0);
      if (above + high <= seen && above <= under) at = above;
      else if (under + high <= seen && under < above) at = seen - under - high;
      bar.style.top = `${at}px`;
    }
  };

  /** Makes everything as big as the window lets it be. */
  const fit = () => {
    const [w, h] = sizeOf(shown()[0]);
    const isPhone = w <= PHONE;
    const isLong = h > w * (isPhone ? 2.3 : 1.5);
    // A long page is as wide as the window, and a phone as high as phones are.
    const high = isLong ? (isPhone ? w * 2.17 : 0) : h;
    const zoom = Math.min(innerWidth / w, high ? innerHeight / high : Infinity);
    const seen = Math.min(h, innerHeight / zoom);
    frame.style.width = `${w * zoom}px`;
    frame.style.height = `${seen * zoom}px`;
    stage.style.width = `${w}px`;
    stage.style.height = `${seen}px`;
    stage.style.scale = zoom;
    for (const [at, section] of shown().entries()) {
      const [wide, tall] = sizeOf(section);
      const own = Math.min(tall, seen);
      const low = section.dataset.move === "up" ? seen - own : (seen - own) / 2;
      section.style.width = `${wide}px`;
      section.style.height = `${own}px`;
      section.style.left = `${(w - wide) / 2}px`;
      section.style.top = `${at ? low : 0}px`;
      hold(section);
    }
  };

  /** Puts on the stage what is shown now. */
  const set = () => {
    const { base, over } = trip.now();
    const used = new Set();
    const put = ({ id, down }) => {
      const own = sections.get(id);
      // The same screen can lie over itself.
      const section = used.has(id) ? own.cloneNode(true) : own;
      used.add(id);
      section.hidden = false;
      stage.append(section);
      return [section, down];
    };
    for (const own of shown()) {
      own.hidden = true;
      if (sections.get(own.dataset.screen) === own) flow.append(own);
    }
    stage.replaceChildren();
    const all = [put(base)];
    for (const own of over) {
      stage.append(make("shade"));
      const placed = put(own);
      placed[0].dataset.move = own.move;
      all.push(placed);
    }
    fit();
    for (const [section, down] of all) {
      scrollOf(section).scrollTop = down;
      section.inert = section !== top();
      hold(section);
    }
  };

  /** Remembers how far down every screen is. */
  const note = () => {
    const { base, over } = trip.now();
    for (const [at, section] of shown().entries()) (at ? over[at - 1] : base).down = scrollOf(section).scrollTop;
  };

  const moving = new Set();
  /** Has everything be where it is going to. */
  const settle = () => {
    for (const end of [...moving]) end();
  };
  const calm = matchMedia("(prefers-reduced-motion: reduce)");

  /** Shows what a click led to. */
  const change = (did) => {
    if (!did) return;
    settle();
    const { was, now, move, isBack } = did;
    const isStill = move === "none" || calm.matches;
    const [coming, under] = isBack ? [was, now] : [now, was];
    const isOver = coming.over.length === under.over.length + 1 && coming.base.id === under.base.id;
    // What was there goes away as a copy, so that a screen can lead to itself.
    const ghost = stage.cloneNode(true);
    ghost.inert = true;
    const marks = [...stage.querySelectorAll("[data-scroll]")].map((own) => own.scrollTop);
    set();
    try {
      history.replaceState(null, "", `#${now.base.id}`);
    } catch {
      // A page that is shown inside another one may not be allowed to.
    }
    top().focus({ preventScroll: true });
    if (isStill) return;

    const go = (own, frames, after) => {
      const options = { duration: isBack ? OUT : IN, easing: "cubic-bezier(0.33, 1, 0.68, 1)", fill: "both" };
      const run = own.animate(isBack ? frames.toReversed() : frames, options);
      const end = () => {
        moving.delete(end);
        run.cancel();
        after?.();
      };
      run.onfinish = end;
      moving.add(end);
    };
    const away = {
      fade: [{ opacity: 0 }, { opacity: 1 }],
      push: [{ translate: "100% 0" }, { translate: "0 0" }],
      up: [{ translate: "0 100%" }, { translate: "0 0" }],
    };
    if (isOver) {
      let [shade, sheet] = [...stage.children].slice(-2);
      let after;
      if (isBack) {
        [shade, sheet] = [...ghost.children].slice(-2);
        const own = [shade, sheet];
        stage.append(...own);
        after = () => own.forEach((each) => each.remove());
        scrollOf(sheet).scrollTop = marks.at(-1);
      }
      go(shade, away.fade);
      // It comes from the edge of the screen, and not from its own.
      const far = { push: `${stage.clientWidth}px 0`, up: `0 ${stage.clientHeight}px` }[move];
      go(sheet, far ? [{ translate: far }, { translate: "0 0" }] : away.fade, after);
      return;
    }
    const zoom = stage.style.scale;
    const wide = `${stage.clientWidth * zoom}px 0`;
    const high = `0 ${stage.clientHeight * zoom}px`;
    const frames = { fade: away.fade, push: [{ translate: wide }, { translate: "0 0" }], up: [{ translate: high }, { translate: "0 0" }] }[move];
    if (isBack) frame.append(ghost);
    else frame.prepend(ghost);
    for (const [at, own] of [...ghost.querySelectorAll("[data-scroll]")].entries()) own.scrollTop = marks[at];
    go(isBack ? ghost : stage, frames, () => ghost.remove());
    // What is pushed away goes as far as what pushes it comes.
    if (move === "push") go(isBack ? stage : ghost, [{ translate: "0 0" }, { translate: `-${wide}` }]);
  };

  /** Whether there is anything to click. Without that, a click goes on. */
  const hasLinks = () => {
    const all = [...trip.order().map((id) => sections.get(id)), ...shown()];
    return all.some((own) => own.querySelector(LINK));
  };

  let hint;
  const miss = () => {
    clearTimeout(hint);
    document.body.dataset.hint = "";
    hint = setTimeout(() => delete document.body.dataset.hint, HINT);
  };

  /** Shows another variant of the component that was clicked. */
  const turn = (link) => {
    const use = link.closest("[data-use]");
    const all = [...use.parentNode.children].filter((own) => own.dataset.use === use.dataset.use);
    const next = all.find((own) => own.dataset.state === link.dataset.turn);
    for (const own of all) own.hidden = own !== next;
    (next.matches(LINK) ? next : next.querySelector(LINK))?.focus({ preventScroll: true });
  };

  const step = (by) => {
    note();
    change(trip.step(by));
  };

  document.addEventListener("click", (event) => {
    if (event.target.closest("a[href]")) return;
    settle();
    note();
    const section = top();
    if (!section.contains(event.target)) {
      if (trip.now().over.length) change(trip.close());
      else if (hasLinks()) miss();
      else change(trip.step(1));
      return;
    }
    // A bar that stays is still in its screen.
    const whole = scrollOf(section).querySelector(":scope > :not([hidden])");
    const link = event.target.closest(LINK) ?? (whole?.matches(LINK) ? whole : null);
    if (!link) {
      if (hasLinks()) miss();
      else change(trip.step(1));
    } else if (link.dataset.turn) {
      turn(link);
    } else {
      change(trip.follow({ to: link.dataset.go, isOver: "over" in link.dataset, move: link.dataset.move ?? "none" }));
    }
  });

  /** Goes on reading: down the screen, and to the next one at its end. */
  const read = (by) => {
    const own = scrollOf(top());
    const isAtEnd = by < 0 ? own.scrollTop <= 0 : own.scrollTop >= own.scrollHeight - own.clientHeight - 1;
    if (isAtEnd) step(by);
    else own.scrollTop += by * own.clientHeight * 0.9;
  };

  const keys = {
    ArrowRight: () => step(1),
    ArrowLeft: () => step(-1),
    ArrowDown: () => read(1),
    ArrowUp: () => read(-1),
    PageDown: () => read(1),
    PageUp: () => read(-1),
    " ": (event) => read(event.shiftKey ? -1 : 1),
    Enter: () => step(1),
    Home: () => (note(), change(trip.goToEnd(false))),
    End: () => (note(), change(trip.goToEnd(true))),
    Backspace: () => (note(), change(trip.back())),
    Escape: () => (note(), change(trip.close())),
    f: () => (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen?.()),
  };
  document.addEventListener("keydown", (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const isPress = event.key === "Enter" || event.key === " ";
    const link = event.target.closest?.(`${LINK}, a[href]`);
    if (isPress && link) {
      // Buttons hear these by themselves.
      if (link.matches("button, a")) return;
      event.preventDefault();
      link.click();
      return;
    }
    const act = keys[event.key];
    if (!act) return;
    event.preventDefault();
    act(event);
  });
  flow.addEventListener("scroll", (event) => hold(event.target.parentNode), true);
  stage.addEventListener("scroll", (event) => hold(event.target.parentNode), true);
  addEventListener("resize", fit);
  set();
}
