// What Zoba does on pages, in a world of its own that pages can't see.
globalThis.zoba = (() => {
  const text = (words) => (words ?? "").replace(/\s+/g, " ").trim();

  // Everything on the page, also in what custom elements keep to themselves.
  const everything = function* (root) {
    for (const own of root.querySelectorAll("*")) {
      yield own;
      if (own.shadowRoot) yield* everything(own.shadowRoot);
    }
  };

  // What is folded away has a size too, once somebody asks for it.
  const isSeen = (own) => {
    if (!own.checkVisibility() || !own.getClientRects().length) return false;
    const { width, height } = own.getBoundingClientRect();
    return width > 0 && height > 0 && getComputedStyle(own).visibility === "visible";
  };

  const label = (own) => {
    const named = own.getAttribute("aria-label");
    const by = own.getAttribute("aria-labelledby");
    const other = by && own.getRootNode().getElementById?.(by.split(/\s+/)[0]);
    const isField = /^(INPUT|TEXTAREA|SELECT)$/.test(own.tagName);
    const own_words = isField
      ? own.labels?.[0]?.innerText || own.placeholder || (own.type === "submit" ? own.value : "")
      : own.innerText;
    return text(named || other?.innerText || own_words || own.alt || own.title);
  };

  const ACTS =
    "a[href],button,input,select,textarea,label,summary,option,[role=button],[role=link],[role=tab]," +
    "[role=menuitem],[role=option],[role=checkbox],[role=switch],[role=radio],[onclick],[tabindex]";

  const bySelector = (what) => {
    const found = [];
    const look = (root) => {
      found.push(...root.querySelectorAll(what));
      for (const own of everything(root)) if (own.shadowRoot) look(own.shadowRoot);
    };
    try {
      document.querySelector(what);
    } catch {
      return [];
    }
    try {
      look(document);
    } catch {
      return [];
    }
    return [...new Set(found)];
  };

  // The best fit for some words: what can be pressed before what can't, the
  // very words before some of them, and the smallest of what says the same.
  const byWords = (what) => {
    const wanted = text(what).toLowerCase();
    if (!wanted) return [];
    let best = [];
    let least = Infinity;
    for (const own of everything(document)) {
      if (/^(SCRIPT|STYLE|NOSCRIPT|TEMPLATE|HEAD|TITLE|HTML|BODY)$/.test(own.tagName)) continue;
      const words = label(own).toLowerCase();
      if (!words.includes(wanted) || !isSeen(own)) continue;
      const acts = own.matches(ACTS);
      if (words.length > wanted.length * 8 + 80) continue;
      const rank = (words === wanted ? 0 : words.startsWith(wanted) ? 20 : 40) + (acts ? 0 : 10);
      if (rank < least) {
        least = rank;
        best = [own];
      } else if (rank === least) {
        // One inside another says the same: the inner one is meant.
        best = best.filter((other) => !other.contains(own));
        best.push(own);
      }
    }
    return best;
  };

  const find = (what) => {
    const all = bySelector(what);
    const seen = all.filter(isSeen);
    if (seen.length) return seen;
    const spoken = byWords(what);
    return spoken.length ? spoken : all;
  };

  const called = (own) => {
    const id = own.id ? `#${own.id}` : "";
    const classes = [...own.classList].slice(0, 3).map((name) => `.${name}`);
    const words = label(own);
    const short = words.length > 60 ? `${words.slice(0, 57)}…` : words;
    return `<${own.tagName.toLowerCase()}${id}${classes.join("")}>${short ? ` "${short}"` : ""}`;
  };

  const parent = (own) => own.assignedSlot ?? own.parentElement ?? own.getRootNode().host ?? null;
  const holds = (outer, own) => {
    for (let at = own; at; at = parent(at)) if (at === outer) return true;
    return false;
  };

  const topmost = (x, y) => {
    let own = document.elementFromPoint(x, y);
    while (own?.shadowRoot) {
      const inner = own.shadowRoot.elementFromPoint(x, y);
      if (!inner || inner === own) break;
      own = inner;
    }
    return own;
  };

  const box = (own) => {
    const { x, y, width, height } = own.getBoundingClientRect();
    return [x, y, width, height];
  };

  // Where something is on the screen, which moves until it can be seen when
  // `comes`.
  const place = (what, comes) => {
    const all = find(what);
    if (!all.length) return null;
    const own = all[0];
    if (comes) own.scrollIntoView({ block: "center", inline: "center", behavior: "instant" });
    const [x, y, w, h] = box(own);
    // Long links go over several lines, and their middle may be beside them.
    const first = own.getClientRects()[0] ?? { x, y, width: w, height: h };
    const at = [first.x + first.width / 2, first.y + first.height / 2];
    const over = topmost(...at);
    const isFree = !over || holds(own, over) || holds(over, own);
    return {
      box: [x, y, w, h],
      at,
      name: called(own),
      count: all.length,
      over: isFree ? null : called(over),
      isSeen: isSeen(own),
      tag: own.tagName.toLowerCase(),
      kind: own.type ?? null,
    };
  };

  const scroller = () => {
    const page = document.scrollingElement ?? document.documentElement;
    if (page.scrollHeight > page.clientHeight + 1) return page;
    // Many tools scroll inside of a page that stands still.
    let best = page;
    let most = 0;
    for (const own of everything(document)) {
      if (own.scrollHeight <= own.clientHeight + 1 || !own.clientHeight) continue;
      if (!/auto|scroll/.test(getComputedStyle(own).overflowY)) continue;
      const size = own.clientWidth * own.clientHeight;
      if (size > most) [best, most] = [own, size];
    }
    return best;
  };

  const scroll = (to) => {
    const own = scroller();
    const behavior = "instant";
    if (typeof to === "number") own.scrollBy({ top: to, behavior });
    else if (Array.isArray(to)) own.scrollTo({ left: to[0], top: to[1], behavior });
    else if (to === "top") own.scrollTo({ top: 0, behavior });
    else if (to === "bottom") own.scrollTo({ top: own.scrollHeight, behavior });
    else {
      const [found] = find(to);
      if (!found) return null;
      found.scrollIntoView({ block: "start", behavior });
    }
    return [own.scrollLeft, own.scrollTop, own.scrollWidth, own.scrollHeight, own.clientHeight];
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

  // Fonts and pictures are there and what changed is drawn, or it has taken
  // long enough. With `quiet`, nothing new has come for so long either.
  const settle = async (most, quiet = 0) => {
    const until = performance.now() + most;
    if (quiet) await calm(quiet, most * 0.8);
    await Promise.race([document.fonts.ready, pause(most)]);
    const isComing = (own) => !own.complete && own.loading !== "lazy" && own.currentSrc;
    while (performance.now() < until && [...document.images].some(isComing)) await pause(50);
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

  // Goes down the page, because much only comes when somebody gets there. Some
  // of that waits for somebody to come again before it shows itself.
  const unroll = async (most) => {
    const own = scroller();
    const until = performance.now() + most;
    const start = own.scrollTop;
    const count = () => [...everything(document)].length;
    // Pictures beside what is seen, as in the next cards of a row, would never
    // come otherwise.
    const hurry = () => {
      for (const one of everything(document)) {
        if (one.localName === "img" && one.loading === "lazy") one.loading = "eager";
        if (one.localName === "video" && one.preload !== "auto") one.preload = "auto";
      }
      unfold();
    };
    let before = count();
    for (let nth = 0; nth < 2; nth++) {
      hurry();
      // Some of it has to be seen as a whole.
      const step = Math.max(200, own.clientHeight * 0.4);
      for (let at = 0; at < own.scrollHeight && performance.now() < until; at += step) {
        own.scrollTo({ top: at, behavior: "instant" });
        await drawn(500);
      }
      own.scrollTo({ top: start, behavior: "instant" });
      // What was seen may have asked for more.
      latest = performance.now();
      await settle(Math.max(200, Math.min(2500, until - performance.now())), 400);
      const now = count();
      if (now === before) break;
      before = now;
    }
    // The first picture of a video is there.
    const LOADING = 2;
    const isBlank = (one) => one.networkState === LOADING && one.readyState < 2 && !one.error;
    const videos = [...everything(document)].filter((one) => one.localName === "video");
    const end = Math.min(until, performance.now() + 2500);
    while (performance.now() < end && videos.some(isBlank)) await pause(50);
  };

  // Chooses in a list, by what it says or by its value.
  const choose = (what, wanted) => {
    const [own] = find(what);
    if (own?.tagName !== "SELECT") return false;
    const is = (words) => text(words).toLowerCase() === text(wanted).toLowerCase();
    const option = [...own.options].find((one) => is(one.text) || is(one.value));
    if (!option) return [...own.options].map((one) => text(one.text));
    own.value = option.value;
    for (const kind of ["input", "change"]) own.dispatchEvent(new Event(kind, { bubbles: true }));
    return true;
  };

  const HIDDEN = /^(SCRIPT|STYLE|NOSCRIPT|TEMPLATE|LINK|META|HEAD)$/;
  const SAID = ["href", "src", "alt", "type", "name", "value", "placeholder", "role", "aria-label", "data-testid"];

  // What is in an element, in few words: a line each, deeper ones further in.
  const outline = (what, most) => {
    const [root] = what ? find(what) : [document.body];
    if (!root) return null;
    const lines = [];
    let left = 0;
    const short = (words, length) => (words.length > length ? `${words.slice(0, length - 1)}…` : words);
    const walk = (own, depth) => {
      if (HIDDEN.test(own.tagName) || !(isSeen(own) || own.children.length)) return;
      const style = getComputedStyle(own);
      if (style.display === "none") return;
      // What only holds something else goes without saying.
      const inside = [...(own.shadowRoot ?? own).children].filter((one) => !HIDDEN.test(one.tagName));
      const direct = text([...own.childNodes].filter((one) => one.nodeType === 3).map((one) => one.data).join(" "));
      const says = SAID.map((name) => [name, own.getAttribute(name)]).filter(([, value]) => value);
      const isPlain = /^(DIV|SPAN)$/.test(own.tagName) && !own.id && !direct && !says.length;
      if (isPlain && inside.length === 1 && depth > 0) return walk(inside[0], depth);
      if (lines.length >= most) {
        left += 1 + own.querySelectorAll("*").length;
        return;
      }
      const id = own.id ? `#${own.id}` : "";
      const classes = [...own.classList].slice(0, 4).map((name) => `.${name}`).join("");
      const attributes = says.map(([name, value]) => ` ${name}="${short(value, 80)}"`).join("");
      const [x, y, w, h] = box(own).map(Math.round);
      const words = own.tagName === "svg" ? "" : inside.length ? direct : label(own) || direct;
      const line = `${own.tagName.toLowerCase()}${id}${classes}${attributes} [${x},${y + Math.round(scrollY)} ${w}×${h}]`;
      lines.push(`${"  ".repeat(depth)}${line}${words ? ` "${short(words, 160)}"` : ""}`);
      if (own.tagName !== "svg") for (const one of inside) walk(one, depth + 1);
    };
    walk(root, 0);
    return { lines, left };
  };

  // How an element looks, without what every element of its kind has.
  const styles = (what) => {
    const [own] = find(what);
    if (!own) return null;
    const bare = document.createElement(own.tagName);
    const frame = document.createElement("iframe");
    frame.style.display = "none";
    document.documentElement.append(frame);
    frame.contentDocument.body.append(bare);
    const usual = frame.contentWindow.getComputedStyle(bare);
    const now = getComputedStyle(own);
    const LEFT_OUT = /^(-webkit-(?!line-clamp|background-clip|text-fill)|perspective-origin|transform-origin|block-size|inline-size|.*-(inline|block)(-|$))/;
    const all = {};
    for (const name of now) {
      const value = now.getPropertyValue(name);
      if (!LEFT_OUT.test(name) && value !== usual.getPropertyValue(name)) all[name] = value;
    }
    frame.remove();
    return { name: called(own), box: box(own), styles: all };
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

  return {
    find, place, scroll, settle, unroll, choose, outline, styles, size, status, file, called, box, isSeen, topmost,
    seen, go, pose, hold, relax, unfold,
  };
})();
