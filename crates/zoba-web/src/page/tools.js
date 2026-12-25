// What Zoba does on pages, in a world of its own that pages can't see.
globalThis.zoba = (() => {
  // Everything on the page, also in what custom elements keep to themselves.
  const everything = function* (root) {
    for (const own of root.querySelectorAll("*")) {
      yield own;
      if (own.shadowRoot) yield* everything(own.shadowRoot);
    }
  };

  // What a selector means, also in what custom elements keep to themselves.
  // Something that can be seen comes first.
  const find = (what) => {
    const roots = [document];
    for (const own of everything(document)) if (own.shadowRoot) roots.push(own.shadowRoot);
    let found = [];
    try {
      found = roots.flatMap((root) => [...root.querySelectorAll(what)]);
    } catch {
      return [];
    }
    const isSeen = (own) => own.checkVisibility() && own.getClientRects().length > 0;
    return [...found.filter(isSeen), ...found.filter((own) => !isSeen(own))];
  };

  // Where something is on the page, which moves until it can be seen.
  const place = (what) => {
    const [own] = find(what);
    if (!own) return null;
    own.scrollIntoView({ block: "center", inline: "center", behavior: "instant" });
    const { x, y, width, height } = own.getBoundingClientRect();
    return [x + scrollX, y + scrollY, width, height];
  };

  const pause = (ms) => new Promise((done) => setTimeout(done, ms));

  // When something was last added to the page, or came for it.
  let latest = performance.now();
  const isNew = (one) => [...one.addedNodes].some((own) => own.nodeType === 1);
  new MutationObserver((all) => {
    if (all.some(isNew)) latest = performance.now();
  }).observe(document, { childList: true, subtree: true });
  new PerformanceObserver(() => {
    latest = performance.now();
  }).observe({ type: "resource" });

  // Nothing new has come for a while, or it has taken long enough.
  const calm = async (quiet, most) => {
    const until = performance.now() + most;
    const left = () => Math.min(latest + quiet, until) - performance.now();
    while (left() > 0) await pause(left());
  };

  // What has changed is drawn, and whoever watches what is seen has been told.
  const drawn = (most) => {
    const own = new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
    return Promise.race([own, pause(most)]);
  };

  // How long to wait for the next picture. Slow lines get one at a time.
  const NEXT = 4000;

  // Fonts and pictures are there and what changed is drawn, or it has taken
  // long enough. With `quiet`, nothing new has come for so long either, from
  // now on when `anew` is set.
  const settle = async (most, quiet = 0, anew = false) => {
    const until = performance.now() + most;
    if (anew) latest = performance.now();
    if (quiet) await calm(quiet, most * 0.8);
    await Promise.race([document.fonts.ready, pause(until - performance.now())]);
    const from = performance.now();
    const isLate = () => performance.now() > Math.min(until, Math.max(latest, from) + NEXT);
    const isComing = (own) => own.localName === "img" && !own.complete && own.loading !== "lazy" && own.currentSrc;
    while (!isLate() && [...everything(document)].some(isComing)) await pause(50);
    await drawn(200);
  };

  // Browsers leave out how a part of a page looks for as long as nobody gets
  // there, if it lets them, and only guess how high it is.
  const unfold = () => {
    for (const own of everything(document)) {
      if (getComputedStyle(own).contentVisibility !== "auto") continue;
      own.style.setProperty("content-visibility", "visible", "important");
    }
  };

  // Whether nobody can move the page to the side, whatever sticks out there.
  // What a page says about that for its window can be said for its body.
  const isHeld = () => {
    const both = [document.documentElement, document.body].filter(Boolean);
    const told = both.map((own) => getComputedStyle(own).overflowX);
    return /hidden|clip/.test(told.find((own) => own !== "visible") ?? "");
  };

  const size = () => {
    const own = document.documentElement;
    const body = document.body;
    return [
      isHeld() ? own.clientWidth : Math.max(own.scrollWidth, own.clientWidth),
      Math.max(own.scrollHeight, body?.scrollHeight ?? 0, own.clientHeight),
    ];
  };

  // What is seen now: where it starts on the page, and how large it is.
  const seen = () => {
    const own = globalThis.visualViewport;
    return [own.pageLeft, own.pageTop, own.width, own.height];
  };

  const go = (left, top) => {
    scrollTo({ left, top, behavior: "instant" });
    return seen();
  };

  // While pictures of one part after the other are taken, a page mustn't stop
  // anywhere by itself. In one of all of it, what sticks to a side is where it
  // belongs, and what is fixed to the window is there once and not in every
  // part. Pages change the styles of such things while they go by, but not a
  // mark they don't know. And their rules may keep new sheets of styles out,
  // but not one that is only made.
  const [STICKY, FIXED] = ["data-zoba-sticky", "data-zoba-fixed"];
  const POSED =
    "html{scroll-snap-type:none!important;scroll-behavior:auto!important}" +
    `[${STICKY}]{position:relative!important;inset:auto!important}` +
    `[${FIXED}]{opacity:0!important;transition:none!important}`;
  let sheet;
  let rooms = [];
  const dress = (room) => {
    sheet ??= new CSSStyleSheet();
    sheet.replaceSync(POSED);
    if (rooms.includes(room)) return;
    room.adoptedStyleSheets = [...room.adoptedStyleSheets, sheet];
    rooms.push(room);
  };

  const pose = () => dress(document);

  // Holds what would move along with the window, and hides what doesn't belong
  // to any part of the page but the first.
  const hold = (isFirst) => {
    for (const own of everything(document)) {
      const { position } = getComputedStyle(own);
      const mark = position === "sticky" ? STICKY : position === "fixed" && !isFirst ? FIXED : null;
      // A section that a script holds for a while is no bar.
      if (!mark || own.parentElement?.classList.contains("pin-spacer")) continue;
      own.setAttribute(mark, "");
      dress(own.getRootNode());
    }
  };

  const relax = () => {
    for (const own of everything(document)) for (const mark of [STICKY, FIXED]) own.removeAttribute(mark);
    for (const room of rooms) room.adoptedStyleSheets = room.adoptedStyleSheets.filter((own) => own !== sheet);
    rooms = [];
  };

  // A file the page can read, as base64.
  const file = async (address) => {
    const answer = await fetch(address, { cache: "force-cache" }).catch(() => null);
    if (!answer?.ok) return null;
    const bytes = new Uint8Array(await answer.arrayBuffer());
    let text = "";
    for (let at = 0; at < bytes.length; at += 0x8000) text += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
    return btoa(text);
  };

  const status = () => performance.getEntriesByType("navigation")[0]?.responseStatus ?? 0;

  return { everything, find, place, pause, drawn, settle, unfold, size, status, file, seen, go, pose, hold, relax };
})();
