// What Zoba asks a page before it makes layers of it. This runs in Zoba's own
// world, beside `zoba`, and puts everything back at the end.
globalThis.zobaRead = (() => {
  const MARK = "data-zoba";
  const AROUND = "data-zoba-around";
  const SVG = "http://www.w3.org/2000/svg";
  let marked = [];
  let undo = [];
  let sheets = [];
  let scrolled = [];

  // What is in an element as it is shown: what custom elements keep to
  // themselves, and in the slots of those what is put into them.
  const inside = (own) => {
    const given = own.localName === "slot" ? own.assignedNodes() : [];
    return [...(given.length ? given : (own.shadowRoot ?? own).childNodes)];
  };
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

  // Gives an element styles until the end.
  const restyle = (own, styles) => {
    const before = own.getAttribute("style");
    for (const [name, value] of Object.entries(styles)) own.style.setProperty(name, value, "important");
    undo.push(() => (before === null ? own.removeAttribute("style") : own.setAttribute("style", before)));
  };

  const number = (text) => Number.parseFloat(text) || 0;
  const share = (text, whole) => (text.endsWith("%") ? (number(text) / 100) * whole : number(text));

  // How an element is turned or made larger, as a matrix and the point that
  // stays where it is. Null when it isn't, and "odd" when no layer can be so.
  const turned = (own, style) => {
    const { transform, rotate, scale, translate } = style;
    if (transform === "none" && rotate === "none" && scale === "none") return null;
    const { offsetWidth: w = 0, offsetHeight: h = 0 } = own;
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
    const room = (side, ...others) => {
      const frame = others.flatMap((one) => [style.getPropertyValue(`padding-${one}`), style.getPropertyValue(`border-${one}-width`)]);
      const around = style.boxSizing === "border-box" ? frame.map(number).reduce((a, b) => a + b, 0) : 0;
      return Math.max(0, number(style[side]) - around);
    };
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

  // Whether all there is to an element is a sign from a font of icons, which
  // no other font has.
  const isSign = (own) => {
    if (own.children.length || own.shadowRoot) return false;
    const added = ["::before", "::after"].map((one) => getComputedStyle(own, one).content);
    const words = own.textContent + added.map((one) => (/^"/.test(one) ? one.slice(1, -1) : "")).join("");
    return /^[\s\uE000-\uF8FF]*[\uE000-\uF8FF][\s\uE000-\uF8FF]*$/.test(words);
  };

  // Whether words go down a page from here on, and not across it.
  const isUpright = (own, style) => {
    const above = own.parentElement && getComputedStyle(own.parentElement).writingMode;
    return style.writingMode !== "horizontal-tb" && above === "horizontal-tb";
  };

  let pen;
  const ascent = ({ fontStyle, fontWeight, fontSize, fontFamily }) => {
    pen ??= document.createElement("canvas").getContext("2d");
    pen.font = `${fontStyle} ${fontWeight} ${fontSize} ${fontFamily}`;
    return pen.measureText("x").fontBoundingBoxAscent;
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
    // How far up the letters beside an item reach, for the sign that browsers
    // draw there themselves.
    if (style.display.includes("list-item")) {
      const marker = getComputedStyle(own, "::marker");
      if (marker.content === "normal") about.ascent = ascent(marker);
    }
    const way = turned(own, style);
    if (way) about.way = way;
    if (tag === "svg") {
      const isPlain = !own.querySelector("foreignObject,video,canvas") && own.outerHTML.length < 400_000;
      if (isPlain) about.svg = await svgOf(own);
      else about.shot = true;
    } else if (tag === "img") {
      about.picture = { address: own.currentSrc || own.src, size: [own.naturalWidth, own.naturalHeight] };
    } else if (tag === "input" && own.type === "image") {
      about.picture = { address: own.src, size: [own.width, own.height] };
    } else if (tag === "input" && PICKED.test(own.type)) {
      if (style.appearance !== "none") about.shot = true;
    } else if (/^(input|textarea|select)$/.test(tag)) {
      if (tag === "select" && own.multiple) about.shot = true;
      else about.value = valueOf(own);
      if (tag === "select" && style.appearance === "none") about.value.isList = false;
    } else if (DRAWN.test(tag)) about.shot = true;
    const isCut = /url\(/.test(style.clipPath) && !own.textContent.trim();
    if (way === "odd" || isCut || isSign(own) || isUpright(own, style)) about.shot = true;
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
    const around = (one) => one.parentElement ?? one.getRootNode().host;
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

  // How high a line is in the fonts of some fields whose styles don't say.
  const heights = (fields) => {
    const room = add(document.documentElement, { position: "absolute", visibility: "hidden", display: "block" });
    const rows = fields.map(({ own }) => {
      const style = getComputedStyle(own);
      const names = ["font-family", "font-size", "font-weight", "font-style", "font-variation-settings"];
      const styles = Object.fromEntries(names.map((name) => [name, style.getPropertyValue(name)]));
      return add(room, { ...styles, display: "block" }, "x");
    });
    const all = rows.map((row) => row.getBoundingClientRect().height);
    room.remove();
    return all;
  };

  // Marks everything in an element, and gives what can't be seen from outside.
  const begin = async (what) => {
    const root = what ? zoba.find(what)[0] : document.documentElement;
    if (!root) return null;
    scrollTo({ left: 0, top: 0, behavior: "instant" });
    document.activeElement?.blur?.();
    const roots = [document];
    for (const own of document.querySelectorAll("*")) if (own.shadowRoot) roots.push(own.shadowRoot);
    await still(roots);
    zoba.unfold();
    const extras = [];
    const fields = [];
    const columned = new Set();
    const walk = async (own, isColumned) => {
      const style = getComputedStyle(own);
      if (style.display === "none" || own.localName === "style" || own.localName === "script") return;
      marked.push(own);
      const about = await extra(own, style);
      extras.push(about);
      if (about.value && style.lineHeight === "normal") fields.push({ own, value: about.value });
      if (about.svg || about.shot || about.value || about.picture) return;
      const isIn = isColumned || style.columnCount !== "auto" || style.columnWidth !== "auto";
      if (isIn) columned.add(own);
      for (const one of elementsOf(own)) await walk(one, isIn);
    };
    await walk(root, false);
    if (fields.length) heights(fields).forEach((high, at) => (fields[at].value.line = high));
    // Only now, so that nothing had to be laid out anew in between.
    marked.forEach((own, at) => {
      own.setAttribute(MARK, at);
      const { way } = extras[at];
      if (Array.isArray(way)) restyle(own, { transform: "translate(0px)", rotate: "none", scale: "none", translate: "none" });
    });
    // Of words that go on in the next column, a browser only tells where they
    // would be in the first one.
    marked.forEach((own, at) => {
      if (columned.has(own)) extras[at].lines = linesOf(own);
    });
    const page = document.scrollingElement ?? document.documentElement;
    return {
      extras,
      size: [page.scrollWidth, page.scrollHeight],
      screen: [document.documentElement.clientWidth, innerHeight],
      behind: behind(root),
      title: document.title,
      address: document.URL,
    };
  };

  // Hides everything but one element, or even what is in it. Gives its box on
  // the page.
  const only = (at, isBare) => {
    const own = marked[at];
    if (!own) return null;
    // What is around it may let less of it through, which its layers do too.
    for (let one = own.parentElement ?? own.getRootNode().host; one; one = one.parentElement ?? one.getRootNode().host) {
      one.setAttribute(AROUND, "");
      if (getComputedStyle(one).filter !== "none") one.setAttribute(AROUND, "filter");
      scrolled.push([one, one.scrollLeft, one.scrollTop]);
    }
    addStyle(document, `[${AROUND}]{opacity:1!important;mask:none!important;clip-path:none!important;mix-blend-mode:normal!important}[${AROUND}=filter]{filter:opacity(1)!important}`);
    const me = `[${MARK}="${at}"]`;
    const bare = isBare
      ? `${me} *{visibility:hidden!important}${me}{color:transparent!important;-webkit-text-fill-color:transparent!important;text-shadow:none!important}`
      : "";
    addStyle(document, `*:not(${me}):not(${me} *),*:not(${me}):not(${me} *)::before,*:not(${me}):not(${me} *)::after{visibility:hidden!important}html,body{background:none!important}${me}{visibility:visible!important}${bare}`);
    own.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "instant" });
    const { x, y, width, height } = own.getBoundingClientRect();
    return [x + scrollX, y + scrollY, width, height];
  };

  // Shows everything again.
  const all = () => {
    dropStyles(sheets.splice(-2));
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

  return { begin, only, all, wide, show, unshow, end };
})();
