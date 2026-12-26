// What Zoba asks a page before it makes layers of it. This runs in Zoba's own
// world, beside `zoba`, and puts everything back at the end.
globalThis.zobaRead = (() => {
  const MARK = "data-zoba";
  const AROUND = "data-zoba-around";
  const SVG = "http://www.w3.org/2000/svg";
  let marked = [];
  let undo = [];
  let sheets = [];
  // How many of the sheets stay until the end.
  let lasting = 0;
  let scrolled = [];

  // What is in an element as it is shown: what custom elements keep to
  // themselves, and in the slots of those what is put into them.
  const inside = (own) => {
    const given = own.localName === "slot" ? own.assignedNodes() : [];
    return [...(given.length ? given : (own.shadowRoot ?? own).childNodes)];
  };
  // What an element is in, as it is shown.
  const around = (own) => own.assignedSlot ?? own.parentElement ?? own.getRootNode().host;
  const elementsOf = (own) => inside(own).filter((one) => one.nodeType === 1);
  const textsOf = (own) => inside(own).filter((one) => one.nodeType === 3);

  // The rules of a page may keep it from having new elements with styles, but
  // not from this.
  const addStyle = (root, css) => {
    const own = new CSSStyleSheet();
    own.replaceSync(css);
    root.adoptedStyleSheets = [...root.adoptedStyleSheets, own];
    sheets.push([root, own]);
  };

  const dropStyles = (some) => {
    for (const [root, own] of some) root.adoptedStyleSheets = root.adoptedStyleSheets.filter((one) => one !== own);
  };

  const pause = (ms) => new Promise((done) => setTimeout(done, ms));

  // How long things may go on moving that will stop by themselves.
  const MOVING = 1500;

  // Waits until nothing fades any more that a script lets appear by itself,
  // which no animation tells of.
  const faded = async (roots) => {
    const look = () => {
      const all = roots.flatMap((root) => [...root.querySelectorAll('[style*="opacity"]')]);
      return all.map((own) => own.style.opacity).join();
    };
    const until = performance.now() + MOVING;
    for (let [before, same] = [look(), 0]; same < 2 && performance.now() < until; ) {
      await pause(60);
      const now = look();
      same = now === before ? same + 1 : 0;
      before = now;
    }
  };

  // How far something gets that waits for somebody to look at it.
  const BEGUN = 1000;

  // What can't be seen because its animation hasn't begun is as it is soon
  // after.
  const begun = (all) => {
    for (const own of all) {
      if (own.playState !== "paused" || own.currentTime !== 0 || !own.effect?.target) continue;
      const { target, pseudoElement } = own.effect;
      if (number(getComputedStyle(target, pseudoElement).opacity) > 0.01) continue;
      const end = own.effect.getComputedTiming().endTime;
      own.currentTime = Math.min(BEGUN, Number.isFinite(end) ? end * 0.999 : BEGUN);
      undo.push(() => (own.currentTime = 0));
    }
  };

  // What moves for a moment gets where it goes. After that nothing moves any
  // more, so that everything is as it was at one and the same time.
  const still = async (roots) => {
    const all = () => [...new Set(roots.flatMap((root) => root.getAnimations?.() ?? []))];
    const ends = (own) =>
      own.playState === "running" &&
      own.timeline instanceof DocumentTimeline &&
      Number.isFinite(own.effect?.getComputedTiming().endTime);
    begun(all());
    const ended = all().filter(ends).map((own) => own.finished);
    await Promise.all([faded(roots), Promise.race([Promise.allSettled(ended), pause(MOVING)])]);
    for (const root of roots) addStyle(root, "*,*::before,*::after{transition:none!important;caret-color:transparent!important}");
    for (const own of all()) {
      try {
        if (own.playState !== "running") continue;
        // What appears when somebody gets there is there.
        if (globalThis.ViewTimeline && own.timeline instanceof ViewTimeline) own.cancel();
        else own.pause();
        undo.push(() => own.play());
      } catch {
        // One that can't be stopped goes on.
      }
    }
  };

  // Changes what an element says itself of these styles, until the end, where
  // that would win over any rule. Whatever wouldn't is left alone: when a
  // script writes over an important style, browsers forget to ask the rules.
  const overrule = (own, styles) => {
    const names = Object.keys(styles).filter((name) => own.style.getPropertyPriority(name));
    if (!names.length) return;
    const before = own.getAttribute("style");
    for (const name of names) own.style.setProperty(name, styles[name], "important");
    undo.push(() => own.setAttribute("style", before));
  };

  const number = (text) => Number.parseFloat(text) || 0;
  const share = (text, whole) => (text.endsWith("%") ? (number(text) / 100) * whole : number(text));

  // How much its border and the space in it take of a box, from side to side.
  const frameOf = (style, ...sides) => {
    const all = sides.flatMap((side) => [`padding-${side}`, `border-${side}-width`]);
    return all.map((name) => number(style.getPropertyValue(name))).reduce((a, b) => a + b, 0);
  };

  // Elements that have a box of their own even in a line.
  const BOXED = /^(img|svg|video|canvas|iframe|embed|object|audio|fencedframe)$/;

  // How an element is turned or made larger, as a matrix and the point that
  // stays where it is. Null when it isn't, and "odd" when no layer can be so.
  const turned = (tag, style) => {
    const { transform, rotate, scale, translate } = style;
    if (transform === "none" && rotate === "none" && scale === "none") return null;
    // Browsers don't turn what only goes along in a line.
    if (style.display === "inline" && !BOXED.test(tag)) return null;
    const isWhole = style.boxSizing === "border-box";
    const w = number(style.width) + (isWhole ? 0 : frameOf(style, "left", "right"));
    const h = number(style.height) + (isWhole ? 0 : frameOf(style, "top", "bottom"));
    const all = new DOMMatrix();
    if (translate !== "none") {
      const [x, y = "0"] = translate.split(" ");
      all.translateSelf(share(x, w), share(y, h));
    }
    if (rotate !== "none") {
      const parts = rotate.split(" ");
      const angle = number(parts.at(-1));
      const axis = { x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1] }[parts[0]] ?? parts.slice(0, 3).map(number);
      if (parts.length === 1) all.rotateSelf(0, 0, angle);
      else all.rotateAxisAngleSelf(...axis, angle);
    }
    if (scale !== "none") {
      const [x, y = x] = scale.split(" ").map(number);
      all.scaleSelf(x, y);
    }
    if (transform !== "none") all.multiplySelf(new DOMMatrix(transform));
    const near = (a, b) => Math.abs(a - b) < 1e-4;
    const { a, b, c, d } = all;
    const isFlat = [all.m13, all.m14, all.m23, all.m24, all.m31, all.m32, all.m34].every((one) => near(one, 0));
    if (!isFlat || !near(all.m44, 1)) return "odd";
    if (near(a, 1) && near(b, 0) && near(c, 0) && near(d, 1)) return null;
    if (Math.abs(a * c + b * d) > 1e-3 * (Math.hypot(a, b) * Math.hypot(c, d) + 1e-9)) return "odd";
    const [x, y] = style.transformOrigin.split(" ").map(number);
    return [a, b, c, d, all.e, all.f, x, y];
  };

  const LIKE_ALL = {
    fill: "rgb(0, 0, 0)", "fill-opacity": "1", "fill-rule": "nonzero", stroke: "none", "stroke-width": "1px",
    "stroke-linecap": "butt", "stroke-linejoin": "miter", "stroke-miterlimit": "4", "stroke-dasharray": "none",
    "stroke-dashoffset": "0px", "stroke-opacity": "1", "clip-rule": "nonzero", "paint-order": "normal",
    visibility: "visible", "text-anchor": "start", "letter-spacing": "normal", "font-style": "normal",
    "font-weight": "400", "font-size": "", "font-family": "", "dominant-baseline": "auto",
  };
  const OWN = {
    opacity: "1", "stop-color": "rgb(0, 0, 0)", "stop-opacity": "1", "clip-path": "none", mask: "none", filter: "none",
    "flood-color": "rgb(0, 0, 0)", "flood-opacity": "1", "mix-blend-mode": "normal",
  };

  // The SVGs of other files that something of is shown from. Many icons may
  // come from one.
  let files = new Map();
  const fileOf = (address) => {
    if (!files.has(address)) {
      const read = async () => {
        const answer = await fetch(address);
        return new DOMParser().parseFromString(answer.ok ? await answer.text() : "", "image/svg+xml");
      };
      files.set(address, read().catch(() => null));
    }
    return files.get(address);
  };

  const plain = (value) => value.replace(/url\(["']?[^"')]*#([^"')]+)["']?\)/g, "url(#$1)");

  // An SVG in the page as a file of its own, as large as it is there.
  const svgOf = async (own) => {
    const copy = own.cloneNode(true);
    const pairs = [[own, copy, null]];
    const needed = new Map();
    const need = (id) => id && !own.querySelector(`[id="${CSS.escape(id)}"]`) && needed.set(id, null);
    while (pairs.length) {
      const [from, to, above] = pairs.pop();
      if (/^(style|script|title|desc|metadata)$/.test(from.localName)) {
        if (from.localName !== "title") to.remove();
        continue;
      }
      const style = getComputedStyle(from);
      if (style.display === "none" && !/^(defs|symbol|clipPath|mask|linearGradient|radialGradient|stop|filter|pattern|marker|fe.*)$/.test(from.localName)) {
        to.remove();
        continue;
      }
      for (const [name, usual] of Object.entries(LIKE_ALL)) {
        const value = plain(style.getPropertyValue(name));
        if (value !== (above ? above.getPropertyValue(name) : usual)) to.setAttribute(name, value);
        else to.removeAttribute(name);
      }
      for (const [name, usual] of Object.entries(OWN)) {
        const value = plain(style.getPropertyValue(name));
        if (value !== usual && !(name === "mask" && /^none/.test(value))) to.setAttribute(name, value);
        else to.removeAttribute(name);
      }
      for (const name of ["fill", "stroke", "clip-path", "mask", "filter"])
        for (const [, id] of plain(style.getPropertyValue(name)).matchAll(/url\(#([^)]+)\)/g)) need(id);
      to.setAttribute("color", style.color);
      to.removeAttribute("class");
      to.removeAttribute("style");
      if (from.localName === "use") {
        const address = from.href?.baseVal ?? "";
        const [file, id] = address.split("#");
        if (id && file && new URL(file, document.baseURI).href !== document.URL.split("#")[0]) {
          needed.set(id, file);
          to.removeAttribute("xlink:href");
          to.setAttribute("href", `#${id}`);
        } else need(id);
      }
      const [inner, copies] = [[...from.children], [...to.children]];
      inner.forEach((one, at) => copies[at] && pairs.push([one, copies[at], style]));
    }
    if (needed.size) {
      const defs = document.createElementNS(SVG, "defs");
      for (const [id, file] of needed) {
        const found = file
          ? (await fileOf(new URL(file, document.baseURI).href))?.getElementById(id)
          : own.getRootNode().getElementById?.(id) ?? document.getElementById(id);
        if (found) defs.append(document.importNode(found, true));
      }
      copy.prepend(defs);
    }
    const style = getComputedStyle(own);
    const room = (side, ...others) =>
      Math.max(0, number(style[side]) - (style.boxSizing === "border-box" ? frameOf(style, ...others) : 0));
    copy.setAttribute("width", room("width", "left", "right"));
    copy.setAttribute("height", room("height", "top", "bottom"));
    copy.setAttribute("xmlns", SVG);
    for (const name of ["opacity", "mix-blend-mode", "filter", "visibility"]) copy.removeAttribute(name);
    return new XMLSerializer().serializeToString(copy);
  };

  // The words in a field, which no snapshot has.
  const valueOf = (own) => {
    const kind = own.type;
    if (own.localName === "select") {
      const words = own.multiple ? "" : own.selectedOptions[0]?.text ?? "";
      return { text: words, isList: !own.multiple };
    }
    if (/^(submit|button|reset)$/.test(kind)) {
      const usual = { submit: "Submit", reset: "Reset" }[kind] ?? "";
      return { text: own.hasAttribute("value") ? own.value : usual, isMiddle: true };
    }
    const isLong = own.localName === "textarea";
    const words = kind === "password" ? "•".repeat(own.value.length) : own.value;
    if (words) return { text: words, isLong };
    const hint = getComputedStyle(own, "::placeholder");
    return { text: own.placeholder, isLong, color: hint.color, opacity: number(hint.opacity) };
  };

  // Letters that only one font knows, as fonts of icons have them.
  const SIGNS = /^[\s\uE000-\uF8FF\u{F0000}-\u{10FFFD}]+$/u;
  const isSigns = (words) => SIGNS.test(words) && words.trim() !== "";

  // The letters that styles add, when they add nothing else. What stands after
  // a slash is read out, and not shown.
  const lettersOf = (content) => {
    const [, all] = /^((?:"(?:[^"\\]|\\.)*"\s*)+)(?:\/.*)?$/.exec(content) ?? [];
    return all ? [...all.matchAll(/"((?:[^"\\]|\\.)*)"/g)].map(([, one]) => one).join("") : "";
  };

  // Whether all there is to an element is a sign from a font of icons, which
  // no other font has.
  const isGlyph = (own) => {
    if (own.children.length || own.shadowRoot) return false;
    const added = ["::before", "::after"].map((name) => getComputedStyle(own, name).content);
    return added.every((one) => one === "none" || lettersOf(one)) && isSigns(own.textContent + added.map(lettersOf).join(""));
  };

  // What a snapshot doesn't tell about the boxes that styles add to an element.
  const addedTo = (own) => {
    const all = {};
    for (const name of ["::before", "::after"]) {
      const style = getComputedStyle(own, name);
      if (style.content === "none" || style.display === "none") continue;
      const way = turned("", style);
      const isSign = isSigns(lettersOf(style.content));
      if (way || isSign) all[name] = { way, shown: way === "odd" ? "picture" : isSign ? "glyph" : "layers" };
    }
    return all;
  };

  // Whether words go down a page from here on, and not across it.
  const isUpright = (own, style) => {
    const above = own.parentElement && getComputedStyle(own.parentElement).writingMode;
    return style.writingMode !== "horizontal-tb" && above === "horizontal-tb";
  };

  // Whether what is in an element is folded away. It would be laid out as soon
  // as it is asked for anything.
  const isFolded = (own, style) => {
    const holder = own.localName === "details" ? getComputedStyle(own, "::details-content") : style;
    return holder.contentVisibility === "hidden";
  };

  const DRAWN = /^(canvas|video|iframe|embed|object|progress|meter|audio|fencedframe)$/;
  const PICKED = /^(checkbox|radio|range|color|file|date|time|month|week|datetime-local)$/;

  // What the boxes and styles of an element don't tell.
  const extra = async (own, style) => {
    const about = {};
    const spec = own.computedStyleMap();
    const said = {};
    const SPEC = {
      width: "auto", height: "auto", "min-width": "auto", "max-width": "none", "min-height": "auto",
      "max-height": "none", "margin-left": "0px", "margin-right": "0px", "margin-top": "0px",
      "margin-bottom": "0px", left: "auto", right: "auto", top: "auto", bottom: "auto",
      "flex-basis": "auto", "grid-template-columns": "none", "grid-template-rows": "none",
    };
    for (const [name, usual] of Object.entries(SPEC)) {
      const value = String(spec.get(name) ?? usual);
      if (value !== usual) said[name] = value;
    }
    if (Object.keys(said).length) about.said = said;
    const tag = own.localName;
    if (style.display.includes("list-item")) about.sign = getComputedStyle(own, "::marker").content === "normal";
    const way = turned(tag, style);
    if (way) about.way = way;
    if (tag === "svg") {
      const isPlain = !own.querySelector("foreignObject,video,canvas") && own.outerHTML.length < 400_000;
      if (isPlain) about.svg = await svgOf(own);
      else about.shown = "picture";
    } else if (tag === "img") {
      about.picture = { address: own.currentSrc || own.src, size: [own.naturalWidth, own.naturalHeight] };
    } else if (tag === "input" && own.type === "image") {
      about.picture = { address: own.src, size: [own.width, own.height] };
    } else if (tag === "input" && PICKED.test(own.type)) {
      if (style.appearance !== "none") about.shown = "picture";
    } else if (/^(input|textarea|select)$/.test(tag)) {
      if (tag === "select" && own.multiple) about.shown = "picture";
      else about.value = valueOf(own);
      if (tag === "select" && style.appearance === "none") about.value.isList = false;
    } else if (DRAWN.test(tag)) about.shown = "picture";
    const isCut = /url\(/.test(style.clipPath) && !own.textContent.trim();
    if (way === "odd" || isCut || isUpright(own, style)) about.shown = "picture";
    else if (isGlyph(own)) about.shown = "glyph";
    return about;
  };

  // The colour of a page where nothing is on it.
  const paper = () => {
    const own = document.createElement("div");
    own.style.cssText = "display:none;background:Canvas";
    document.documentElement.append(own);
    const color = getComputedStyle(own).backgroundColor;
    own.remove();
    return color;
  };

  // The colour behind an element: that of the closest one around it that lets
  // nothing through.
  const behind = (own) => {
    for (let one = around(own); one; one = around(one)) {
      const color = getComputedStyle(one).backgroundColor;
      if (!/^rgba\(|\/ /.test(color)) return color;
    }
    return paper();
  };

  // Where each line of the texts in an element is.
  const linesOf = (own) =>
    textsOf(own).map((one) => {
      const range = document.createRange();
      range.selectNodeContents(one);
      return [...range.getClientRects()].map(({ x, y, width, height }) => [x + scrollX, y + scrollY, width, height]);
    });

  // An element that no rule of the page changes.
  const add = (to, styles, text = "") => {
    const own = document.createElement("div");
    own.style.setProperty("all", "initial", "important");
    for (const [name, value] of Object.entries(styles)) own.style.setProperty(name, value, "important");
    own.textContent = text;
    to.append(own);
    return own;
  };

  // How far up letters reach in a font, and how high a line of them is when no
  // style says so.
  let pen;
  const metrics = (styles) => {
    pen ??= document.createElement("canvas").getContext("2d");
    pen.font = ["font-style", "font-weight", "font-size", "font-family"].map((name) => styles[name]).join(" ");
    const { fontBoundingBoxAscent: ascent } = pen.measureText("x");
    const own = add(document.documentElement, { ...styles, position: "absolute", visibility: "hidden", display: "block" }, "x");
    const { height: line } = own.getBoundingClientRect();
    own.remove();
    return { ascent, line };
  };

  // The styles of what isn't turned. It still holds what it held.
  const STRAIGHT = { transform: "translate(0px)", rotate: "none", scale: "none", translate: "none" };

  // Picks what has a mark, with more to say than any rule of the page.
  const mark = (at) => `[${MARK}="${at}"]:not(#${MARK}#${MARK})`;

  // Marks everything in an element, and gives what can't be seen from outside.
  const begin = async (what) => {
    const root = what ? zoba.find(what)[0] : document.documentElement;
    if (!root) return null;
    scrollTo({ left: 0, top: 0, behavior: "instant" });
    document.activeElement?.blur?.();
    undo.push(zoba.recall());
    const roots = [document];
    for (const own of document.querySelectorAll("*")) if (own.shadowRoot) roots.push(own.shadowRoot);
    await still(roots);
    zoba.unfold();
    const extras = [];
    const columned = new Set();
    const walk = async (own, isColumned) => {
      const style = getComputedStyle(own);
      if (style.display === "none" || own.localName === "style" || own.localName === "script") return;
      marked.push(own);
      const about = await extra(own, style);
      extras.push(about);
      if (about.svg || about.shown || about.value || about.picture) return;
      about.added = addedTo(own);
      about.folded = isFolded(own, style);
      const kids = elementsOf(own);
      if (about.folded) {
        // There is only what it is opened with.
        const summary = own.localName === "details" && kids.find((one) => one.localName === "summary");
        if (summary) await walk(summary, isColumned);
        return;
      }
      const isIn = isColumned || style.columnCount !== "auto" || style.columnWidth !== "auto";
      if (isIn) columned.add(own);
      for (const one of kids) await walk(one, isIn);
    };
    await walk(root, false);
    // Only now, so that nothing had to be laid out anew in between. By rules,
    // as a script that goes on moving something writes over its own styles.
    const rules = new Map();
    const straight = Object.entries(STRAIGHT).map(([key, value]) => `${key}:${value}!important`).join(";");
    marked.forEach((own, at) => {
      own.setAttribute(MARK, at);
      const { way, added = {} } = extras[at];
      const turned = Object.entries(added).filter(([, one]) => Array.isArray(one.way)).map(([name]) => name);
      if (Array.isArray(way)) {
        overrule(own, STRAIGHT);
        turned.push("");
      }
      const holder = own.getRootNode();
      for (const name of turned) rules.set(holder, `${rules.get(holder) ?? ""}${mark(at)}${name}{${straight}}`);
    });
    for (const [holder, css] of rules) addStyle(holder, css);
    // Of words that go on in the next column, a browser only tells where they
    // would be in the first one.
    marked.forEach((own, at) => {
      if (columned.has(own)) extras[at].lines = linesOf(own);
    });
    return {
      extras,
      size: zoba.size(),
      screen: [document.documentElement.clientWidth, innerHeight],
      behind: behind(root),
      title: document.title,
      address: document.URL,
    };
  };

  // What a picture shows of an element, besides all of it.
  const PARTS = {
    all: "",
    box: "color:transparent!important;-webkit-text-fill-color:transparent!important;text-shadow:none!important",
    letters: ["background", "box-shadow", "outline", "text-shadow", "filter", "mask", "clip-path"]
      .map((name) => `${name}:none!important;`)
      .concat("border-color:transparent!important;opacity:1!important")
      .join(""),
  };

  // Whether all of an element can be seen where the page is.
  const isInSight = (own) => {
    const { left, top, right, bottom } = own.getBoundingClientRect();
    const isIn = (x, y, w, h) => left > x - 1 && top > y - 1 && right < x + w + 1 && bottom < y + h + 1;
    if (!isIn(0, 0, innerWidth, innerHeight)) return false;
    for (let one = around(own); one; one = around(one)) {
      const { overflowX, overflowY } = getComputedStyle(one);
      if (overflowX === "visible" && overflowY === "visible") continue;
      const { x, y, width, height } = one.getBoundingClientRect();
      if (one !== document.documentElement && one !== document.body && !isIn(x, y, width, height)) return false;
    }
    return true;
  };

  // Hides everything but one element, or but what styles add to it: all of it,
  // its box or its letters. Gives where that is on the page. What styles add
  // was at `place` before anything was scrolled.
  const only = (at, part, added, place) => {
    const own = marked[at];
    if (!own) return null;
    const where = () => {
      const { x, y, width, height } = own.getBoundingClientRect();
      return [x + scrollX, y + scrollY, width, height];
    };
    const before = where();
    // What is around it may let less of it through, which its layers do too.
    const roots = new Set([own.getRootNode()]);
    for (let one = added ? own : around(own); one; one = around(one)) {
      roots.add(one.getRootNode());
      one.setAttribute(AROUND, getComputedStyle(one).filter === "none" ? "" : "filter");
      scrolled.push([one, one.scrollLeft, one.scrollTop]);
    }
    const me = mark(at);
    const hide = (...all) => `${all}{visibility:hidden!important}`;
    const withAdded = (one) => [one, `${one}::before`, `${one}::after`];
    const css = [
      `[${AROUND}]{opacity:1!important;mask:none!important;clip-path:none!important;mix-blend-mode:normal!important}`,
      `[${AROUND}=filter]{filter:opacity(1)!important}html,body{background:none!important}`,
      hide(...withAdded(added ? `:not(#${MARK}#${MARK})` : `:not(${me},${me} *)`)),
      part === "box" && !added ? hide(...withAdded(`${me} *`), `${me}::before`, `${me}::after`) : "",
      `${me}${added}{visibility:visible!important;${PARTS[part]}}`,
    ];
    lasting = sheets.length;
    for (const root of roots) addStyle(root, css.join(""));
    // In the middle, because some of it only draws itself once somebody has
    // got to it. What is seen from the top is as it is there, though, and may
    // go elsewhere when the page moves.
    if (!isInSight(own)) own.scrollIntoView({ block: "center", inline: "nearest", behavior: "instant" });
    const now = where();
    return added ? [place[0] + now[0] - before[0], place[1] + now[1] - before[1], place[2], place[3]] : now;
  };

  // Shows everything again.
  const all = () => {
    dropStyles(sheets.splice(lasting));
    // Those that hide what sticks out of them can be scrolled as well.
    for (const [own, left, top] of scrolled) {
      own.removeAttribute(AROUND);
      own.scrollTo({ left, top, behavior: "instant" });
    }
    scrolled = [];
    scrollTo({ left: 0, top: 0, behavior: "instant" });
  };

  // How wide a part of one of the texts in an element is.
  const wide = (at, nth, start, end) => {
    const own = marked[at] && textsOf(marked[at])[nth];
    if (!own) return null;
    const range = document.createRange();
    range.setStart(own, start);
    range.setEnd(own, end);
    return range.getBoundingClientRect().width;
  };

  // Shows the same letters in some fonts, a row for each, over everything else.
  // Gives where. Each is as styles ask for it, and drawn as at its size.
  let samples;
  const show = (fonts, words, high) => {
    const row = high * 1.5;
    samples = add(document.documentElement, {
      position: "absolute", left: "0", top: "0", width: `${high * 12}px`, height: `${row * fonts.length}px`,
      background: "#fff", "z-index": "2147483647", overflow: "hidden", display: "block",
    });
    fonts.forEach(({ family, weight, slant, variation, size }, at) => {
      add(samples, {
        position: "absolute", left: `${high / 4}px`, top: `${row * at}px`, display: "block", "white-space": "nowrap",
        "transform-origin": "0 0", transform: `scale(${high / size})`, "font-family": family, "font-weight": weight,
        "font-style": slant, "font-variation-settings": variation, "font-size": `${size}px`,
        "line-height": `${size * 1.5}px`, color: "#000", "-webkit-font-smoothing": "antialiased",
      }, words);
    });
    const { x, y, width, height } = samples.getBoundingClientRect();
    return [x + scrollX, y + scrollY, width, height];
  };

  const unshow = () => samples?.remove();

  const end = () => {
    for (const own of marked) own.removeAttribute(MARK);
    for (const back of undo.reverse()) back();
    dropStyles(sheets);
    [marked, undo, sheets, files] = [[], [], [], new Map()];
  };

  return { begin, only, all, wide, metrics, show, unshow, end };
})();
