// How Zoba goes down a page, and what it remembers of that.
Object.assign(
  globalThis.zoba,
  (() => {
    const { everything, find, pause, drawn, unfold } = globalThis.zoba;

    // What scrolls while somebody goes down the page.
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
    let rolls;

    // Much on a page changes when somebody gets there: it fades in, grows or
    // counts up. Some of that goes back once they have gone on. So whatever
    // scripts change while somebody goes down the page is remembered as it was
    // when it could be seen best: `was` is what it was like then, and `first`
    // what it was like without anybody there.
    const kept = new Map();
    // What belongs together is seen as one, so that it all is from the same
    // moment. By the largest thing around it that fits in the window: how well
    // that could be seen when it could be seen best.
    const scenes = new Map();
    const stops = [];
    let latest = 0;
    const changes = new MutationObserver((all) => {
      for (const one of all) {
        const [name, value] = one.type === "childList" ? wordsOf(one) : [one.attributeName, one.oldValue];
        // Zoba's own marks, and what it asks of pictures and films.
        if (one.attributeNamespace || /^(data-zoba|loading$|preload$)/.test(name)) continue;
        latest = performance.now();
        if (name === undefined) continue;
        if (!kept.has(one.target)) kept.set(one.target, { scene: null, first: new Map(), was: new Map() });
        const { first, was } = kept.get(one.target);
        if (first.has(name)) continue;
        first.set(name, value);
        was.set(name, value);
      }
    });

    // Most scripts put other words into an element, and not into the text that
    // is there. Whatever has more in it than words is another matter.
    const WORDS = "#text";
    const wordsOf = ({ addedNodes, removedNodes, previousSibling, nextSibling }) => {
      const isText = [...addedNodes, ...removedNodes].every((own) => own.nodeType === 3);
      if (!isText || previousSibling || nextSibling) return [];
      return [WORDS, [...removedNodes].map((own) => own.data).join("")];
    };

    // How well something can be seen from somewhere on the page: whether all of
    // it is there, and how close it is to the middle. Of what is higher than
    // the window that is only how much of the window it fills.
    const clear = ({ top, height }, moved = 0) => {
      const high = innerHeight;
      const seen = Math.min(top + moved + height, high) - Math.max(top + moved, 0);
      if (seen <= 0 || height <= 0) return 0;
      const middle = Math.abs(top + moved + height / 2 - high / 2) / high;
      return height >= high ? seen / high : seen / height - middle / 2;
    };

    // The value of an attribute, or without a name the words of a text.
    const valueOf = (own, name) => {
      if (name === WORDS) return own.childElementCount ? null : own.textContent;
      return name ? own.getAttribute(name) : own.data;
    };
    const give = (own, name, value) => {
      if (name === WORDS) {
        if (own.childNodes.length === 1) own.firstChild.data = value;
        else own.textContent = value;
      } else if (!name) own.data = value;
      else if (value === null) own.removeAttribute(name);
      else own.setAttribute(name, value);
    };
    const NOWHERE = new DOMRect();
    const holderOf = (own) => (own.nodeType === 1 ? own : own.parentElement);
    const boxOf = (own) => holderOf(own)?.getBoundingClientRect() ?? NOWHERE;
    const around = (own) => own.assignedSlot ?? own.parentElement ?? own.getRootNode().host;
    const sceneOf = (target) => {
      let own = holderOf(target);
      for (let one = own && around(own); one; one = around(one)) {
        const { height } = one.getBoundingClientRect();
        if (height > innerHeight) break;
        if (height > 0) own = one;
      }
      return own;
    };

    // Looks at all that has changed from this stop.
    const keep = () => {
      const at = rolls.scrollTop;
      const better = new Set();
      for (const [target, own] of kept) {
        own.scene ??= sceneOf(target);
        if (!own.scene || scenes.has(own.scene)) continue;
        const box = boxOf(own.scene);
        scenes.set(own.scene, Math.max(0, ...stops.map((stop) => clear(box, at - stop))));
      }
      for (const [scene, best] of scenes) {
        const now = clear(boxOf(scene));
        if (now <= best) continue;
        scenes.set(scene, now);
        better.add(scene);
      }
      for (const [target, { scene, was }] of kept) {
        if (better.has(scene)) for (const name of was.keys()) was.set(name, valueOf(target, name));
      }
      stops.push(at);
    };

    const roots = () => [document, ...[...everything(document)].map((own) => own.shadowRoot).filter(Boolean)];

    // Waits until scripts have changed nothing for a moment and nothing fades
    // or slides to where it stays, or until it has taken long enough.
    const rest = async (most) => {
      const [until, CALM] = [performance.now() + most, 120];
      const all = roots();
      const isGoing = (own) => {
        if (own.playState !== "running" || !(own.timeline instanceof DocumentTimeline)) return false;
        const { endTime } = own.effect?.getComputedTiming() ?? {};
        return Number.isFinite(endTime) && endTime - own.currentTime < 3000;
      };
      const isBusy = () => performance.now() < latest + CALM || all.some((root) => root.getAnimations().some(isGoing));
      while (performance.now() < until && isBusy()) await pause(Math.min(40, until - performance.now()));
    };

    // How solid every element is by itself, and how large, and the same of what
    // styles put into it.
    const NOTHING = { solid: 0, isSeen: false, size: 0 };
    const looks = () => {
      const partOf = (own, part) => {
        const { content, display, visibility, opacity, width, height } = getComputedStyle(own, part);
        if (part && content === "none") return NOTHING;
        const box = part ? { width: parseFloat(width), height: parseFloat(height) } : own.getBoundingClientRect();
        const solid = display === "none" ? 0 : Number(opacity);
        return { solid, isSeen: visibility === "visible", size: box.width * box.height || 0 };
      };
      const all = new Map();
      for (const own of everything(document)) {
        all.set(own, [undefined, "::before", "::after"].map((part) => partOf(own, part)));
      }
      return all;
    };

    // Adds up what there is to be seen of one look that the other hasn't, for
    // the changes that are to blame: `more` in the second, `less` in it.
    const weigh = (before, after, blame) => {
      const count = (a, b, near, cause, [x, y]) => {
        const isOwn = a.solid !== b.solid || a.isSeen !== b.isSeen;
        const why = cause ?? (isOwn ? near : null);
        const both = [x * a.solid, y * b.solid];
        const gain = ((b.isSeen ? both[1] : 0) - (a.isSeen ? both[0] : 0)) * Math.max(a.size, b.size);
        if (why && gain > 0) why.more += gain;
        if (why && gain < 0) why.less -= gain;
        return [why, both];
      };
      const walk = (own, near, cause, solid) => {
        const [a, b] = [before.get(own), after.get(own)];
        if (!a || !b) return;
        const nearest = blame.get(own) ?? near;
        const [why, both] = count(a[0], b[0], nearest, cause, solid);
        for (const at of [1, 2]) count(a[at], b[at], nearest, why, both);
        for (const kid of [...(own.shadowRoot?.children ?? []), ...own.children]) walk(kid, nearest, why, both);
      };
      walk(document.documentElement, null, null, [1, 1]);
    };

    // What is written down of the size of a drawing is what empties it, too.
    const isRedrawn = (own, names) => own.localName === "canvas" && names.some((name) => /^(width|height)$/.test(name));

    // Has everything look as it did when it could be seen best, and gives a way
    // back. Whatever a page has done with it since then stays, unless it only
    // put it away again. The page has to be at its top.
    const recall = () => {
      changes.disconnect();
      const [wide, high] = [innerWidth, innerHeight];
      // What can be seen as a whole from the top is as it is there.
      const isAtTop = ({ top, bottom, height }) => height > 0 && top >= 0 && bottom <= high;
      const all = [];
      for (const [own, { scene, first, was }] of kept) {
        const isOther = (name) => {
          const both = [was.get(name), valueOf(own, name)];
          return both[0] !== both[1] && !(name === WORDS && both.includes(null));
        };
        const names = own.isConnected ? [...was.keys()].filter(isOther) : [];
        if (!names.length || isRedrawn(own, names)) continue;
        const from = boxOf(own);
        if (isAtTop(from)) continue;
        const values = names.map((name) => ({ name, then: was.get(name), now: valueOf(own, name), first: first.get(name) }));
        all.push({ own, scene: scene ?? own, from, values, less: 0, more: 0 });
      }
      kept.clear();
      scenes.clear();
      stops.length = 0;
      if (!all.length) return () => {};

      // Whatever fades or moves is where it goes at once.
      const places = roots();
      const sheet = new CSSStyleSheet();
      sheet.replaceSync("*,*::before,*::after{transition:none!important}");
      for (const root of places) root.adoptedStyleSheets = [...root.adoptedStyleSheets, sheet];
      const animations = () => places.flatMap((root) => root.getAnimations());
      const old = new Set(animations());
      const finish = () => {
        for (const own of animations()) {
          if (old.has(own) || !(own.timeline instanceof DocumentTimeline)) continue;
          if (Number.isFinite(own.effect?.getComputedTiming().endTime)) own.finish();
        }
      };

      const before = looks();
      for (const { own, values } of all) for (const { name, then } of values) give(own, name, then);
      finish();
      const blame = new Map();
      for (const one of all) if (one.own.nodeType === 1) blame.set(one.own, one);
      const drop = (one) => {
        for (const { name, now } of one.values) give(one.own, name, now);
        one.values = [];
      };

      // How far each has moved by itself, without what it is in.
      for (const one of all) one.to = boxOf(one.own);
      const movedOf = ({ from, to }) => (from.height > 0 && to.height > 0 ? [to.left - from.left, to.top - from.top] : [0, 0]);
      const isOn = ({ left, right }) => right > 0 && left < document.documentElement.scrollWidth;
      const goes = all.filter((one) => {
        let around = one.own.parentElement;
        while (around && !blame.has(around)) around = around.parentElement;
        const [x, y] = around ? movedOf(blame.get(around)) : [0, 0];
        const to = new DOMRect(one.to.left - x, one.to.top - y, one.to.width, one.to.height);
        const [across, down] = movedOf({ from: one.from, to });
        // It only shows up for whoever scrolls, or goes along with them.
        const isFar = Math.abs(across) > wide / 4 || Math.abs(down) > high / 4;
        return one.from.height > 0 ? isFar && isOn(one.from) : isAtTop(to);
      });
      for (const one of goes) drop(one);

      // Of two ways to look, the one that shows more is right. Where both show
      // as much, that is how the page has left it, unless it is only how it was
      // before anybody came.
      const groups = Map.groupBy(all, (one) => one.scene);
      const sum = (some, count) => some.reduce((so, one) => so + count(one), 0);
      const isBack = ({ now, first }) => now === first;
      for (let turn = 0; turn < 3; turn += 1) {
        for (const one of all) [one.less, one.more] = [0, 0];
        finish();
        weigh(before, looks(), blame);
        let isDone = true;
        for (const some of groups.values()) {
          const gain = sum(some, (one) => one.more - one.less);
          const values = some.flatMap((one) => one.values);
          const isEven = Math.abs(gain) < 1 && values.filter(isBack).length * 2 < values.length;
          if (!values.length || (gain > -1 && !isEven)) continue;
          for (const one of some) drop(one);
          isDone = false;
        }
        if (isDone) break;
      }
      finish();
      for (const root of places) root.adoptedStyleSheets = root.adoptedStyleSheets.filter((own) => own !== sheet);
      return () => {
        for (const one of all) drop(one);
      };
    };

    // From where to where there is something to see: the whole page, or one
    // part of it as soon as that is there.
    let part;
    const goal = () => {
      const { scrollTop: at, scrollHeight: high, clientHeight: seen } = rolls;
      const box = part ? find(part)[0]?.getBoundingClientRect() : null;
      if (!box?.height) return [0, high];
      const top = at + box.top - (rolls === document.scrollingElement ? 0 : rolls.getBoundingClientRect().top);
      return [Math.max(0, top - seen / 2), Math.min(high, top + box.height)];
    };

    // Where the page is, from where to where to go on it, how much of it is
    // seen at once, and how much there is on it.
    const way = (what) => {
      // Pictures beside what is seen, as in the next cards of a row, would
      // never come otherwise.
      for (const one of everything(document)) {
        if (one.localName === "img" && one.loading === "lazy") one.loading = "eager";
        if (one.localName === "video" && one.preload !== "auto") one.preload = "auto";
      }
      unfold();
      [part, rolls] = [what, scroller()];
      const { scrollTop: at, clientHeight: seen } = rolls;
      const [from, to] = goal();
      const values = { attributes: true, attributeOldValue: true, characterData: true, characterDataOldValue: true };
      for (const root of roots()) changes.observe(root, { ...values, childList: true, subtree: true });
      return { at, from, to, seen, count: [...everything(document)].length };
    };

    // Goes somewhere on it, and says how far there is something to see now.
    const step = async (to) => {
      rolls.scrollTo({ top: to, behavior: "instant" });
      await drawn(500);
      return goal()[1];
    };

    // The first picture of every video is there, or it has taken long enough.
    const films = async (most) => {
      const LOADING = 2;
      const isBlank = (one) => one.networkState === LOADING && one.readyState < 2 && !one.error;
      const all = [...everything(document)].filter((one) => one.localName === "video");
      const until = performance.now() + most;
      while (performance.now() < until && all.some(isBlank)) await pause(50);
    };

    return { way, step, keep, rest, recall, films };
  })(),
);
