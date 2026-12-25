//
//  Zoba
//  prelude.js
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//
//  What an agent's snippet can do with a design. Each of these asks Zoba to do
//  the work, and most of the code here is about understanding what was meant.

((host) => {
  "use strict";

  const isObject = (value) => typeof value === "object" && value !== null && !Array.isArray(value);

  const shown = (value) => {
    if (value === undefined) return "nothing";
    if (typeof value === "function") return "a function";
    const text = JSON.stringify(value) ?? String(value);
    return text.length > 60 ? `${text.slice(0, 60)}…` : text;
  };

  // A layer or page: its ID, its path, its name, or what `find` gave.
  const key = (target, who) => {
    if (typeof target === "string") return target;
    if (isObject(target) && typeof target.id === "string") return target.id;
    throw new Error(`${who} takes a layer's ID, path or name, or a layer from find(), not ${shown(target)}`);
  };
  const keys = (targets, who) =>
    (Array.isArray(targets) ? targets : [targets]).map((target) => key(target, who));

  const each = (targets, act) => (Array.isArray(targets) ? targets.map(act) : act(targets));

  const place = (at, who) => {
    if (at === undefined || at === null) return null;
    if (!isObject(at)) return at;
    const sides = ["before", "after"].filter((side) => at[side] !== undefined);
    if (sides.length !== 1) throw new Error(`${who} takes a place such as 0, "end" or {before: layer}`);
    return { [sides[0]]: key(at[sides[0]], who) };
  };

  // Patterns don't survive on their way to Zoba as they are.
  const words = (value) =>
    value instanceof RegExp ? { regex: value.source, flags: value.flags } : value;
  const query = (wanted, who) => {
    if (wanted === undefined) throw new Error(`${who} takes a name, or an object such as {type: "text"}`);
    if (!isObject(wanted) || wanted instanceof RegExp) return words(wanted);
    const entries = Object.entries(wanted).map(([name, value]) => {
      const isPlace = ["in", "within", "page", "parent", "inside"].includes(name);
      return [name, isPlace && isObject(value) ? key(value, who) : words(value)];
    });
    return Object.fromEntries(entries);
  };

  const picture = (from, keys = {}) => host("picture", key(from, "picture"), keys);
  // An SVG and other HTML both start with a tag. HTML can have an SVG in it.
  const isHtml = (value) => typeof value === "string" && /^\s*<(?!svg[\s>])(?:!doctype\b|!--[^]*?-->\s*<(?!svg[\s>])|[a-z])/i.test(value);
  const isDrawing = (value) => typeof value === "string" && !isHtml(value) && /<svg[\s>]/.test(value);
  const svg = (source, keys = {}) => host("svg", isObject(source) ? key(source, "svg") : source, keys);
  const html = (source, keys = {}) => host("html", source, keys);

  // Has a layer show a picture that is found or made. The picture comes later
  // by itself.
  const image = (...given) => {
    // Without a layer there is only what the picture is.
    const isAlone = given.length === 1 && isObject(given[0]) && given[0].id === undefined;
    const [targets, wish] = isAlone ? [null, given[0]] : given;
    if (!isObject(wish)) {
      throw new Error(`image takes a layer and what it is to show, as in image("Hero", {photo: "bread on a table"}), not ${shown(wish)}`);
    }
    const own = targets === null || targets === undefined ? [] : keys(targets, "image");
    const made = host("image", own, wish);
    return Array.isArray(targets) ? made : made[0];
  };

  // What Pen calls these.
  const generate = (kind, ...given) => {
    const [first, second] = given;
    switch (kind) {
      case "ai":
        return image(first, { new: second });
      case "stock":
        return image(first, { photo: second });
      case "svg":
        return image(first, { drawing: second });
      case "icons":
        return image(
          first.map((one) => one.nodeId ?? one.id ?? one.layer),
          { icons: first.map((one) => one.subject ?? one.name), ...(second && { style: second }) },
        );
      case "vectorize-image":
        return image(first, { trace: second ?? true });
      case "remove-background":
        return image({ cut: first });
      case "replace-background":
        return image({ background: second, of: first });
      default:
        throw new Error(`Generate makes "ai", "stock", "svg", "icons", "vectorize-image", "remove-background" and "replace-background", not ${shown(kind)}`);
    }
  };

  // An SVG or HTML can stand wherever a layer goes.
  const drawn = (layer) => {
    if (isDrawing(layer)) return svg(layer);
    if (isHtml(layer)) return html(layer);
    if (!isObject(layer) || !Array.isArray(layer.children)) return layer;
    return { ...layer, children: layer.children.map(drawn) };
  };

  const insert = (...given) => {
    // Without a place, it goes on the page the user sees.
    const isNew = (value) =>
      Array.isArray(value) || isDrawing(value) || isHtml(value) || (isObject(value) && value.id === undefined);
    const isHere = given.length === 1 || isNew(given[0]);
    const [parent, layer, at] = isHere ? [null, ...given] : given;
    const into = parent === null || parent === undefined ? null : key(parent, "insert");
    let to = place(at, "insert");
    return each(layer, (own) => {
      const one = drawn(own);
      if (!isObject(one)) throw new Error(`insert takes a layer such as {type: "frame"}, not ${shown(one)}`);
      const made = host("insert", into, one, to);
      // Several keep their order.
      if (Array.isArray(layer) && to !== null) to = { after: made };
      return made;
    });
  };

  const update = (targets, changes) => {
    each(targets, (target) => {
      const own = key(target, "update");
      const to = typeof changes === "function" ? changes(isObject(target) ? target : get(own, { depth: 0 })) : changes;
      if (!isObject(to)) throw new Error(`update takes changes such as {fill: "#fff"}, not ${shown(to)}`);
      host("update", own, to);
    });
  };

  const replace = (target, given) => {
    const layer = drawn(given);
    if (!isObject(layer)) throw new Error(`replace takes a layer such as {type: "text"}, not ${shown(layer)}`);
    return host("replace", key(target, "replace"), layer);
  };

  const move = (targets, parent, at) => {
    // A place alone means among the layers it is with already.
    const isPlace =
      at === undefined &&
      (typeof parent === "number" || (isObject(parent) && parent.id === undefined));
    const [into, where] = isPlace ? [null, parent] : [parent ?? null, at];
    let to = place(where, "move");
    each(targets, (target) => {
      const own = key(target, "move");
      host("move", own, into === null ? null : key(into, "move"), to);
      if (Array.isArray(targets) && to !== null) to = { after: own };
    });
  };

  const remove = (targets, options) => {
    each(targets, (target) => {
      host("remove", key(target, "remove"), options?.uses ?? null);
    });
  };

  const copy = (target, ...given) => {
    const own = key(target, "copy");
    // The place can be left out, and then the copy goes beside the original.
    const isPlace = typeof given[0] === "string" || (isObject(given[0]) && given[0].id !== undefined);
    const parent = isPlace ? key(given.shift(), "copy") : null;
    if (!isPlace && given.length > 0 && !isObject(given[0])) given.shift();
    const [changes, at] = given;
    return host("copy", own, parent, changes ?? {}, place(at, "copy"));
  };

  const get = (target, options = {}) => {
    if (typeof options === "function") return walk(target, options);
    return host("get", key(target, "get"), options);
  };

  const find = (wanted) => host("find", query(wanted, "find"));
  const findAll = (wanted = {}) => host("findAll", query(wanted, "findAll"));
  const box = (target) => host("box", key(target, "box"));

  const walk = (...given) => {
    const from = typeof given[0] === "function" ? null : given.shift();
    const [visit, options = {}] = given;
    if (typeof visit !== "function") {
      throw new Error("walk takes a function, as in walk(screen, (layer, at) => …)");
    }
    const start = from === null || from === undefined ? null : key(from, "walk");
    const gathered = [];
    const around = [];
    let boxes;
    let skipped = Infinity;
    for (const [depth, index, page, layer] of host("walk", start, options)) {
      if (depth > skipped) continue;
      skipped = Infinity;
      around.length = depth;
      const above = around[depth - 1];
      const at = {
        layer,
        depth,
        index,
        page,
        parent: above?.layer,
        above,
        get box() {
          boxes ??= host("boxes", start);
          return boxes[layer.id];
        },
        skip() {
          skipped = depth;
        },
        // As Pen calls them.
        node: layer,
        parentCtx: above,
        get bounds() {
          return at.box;
        },
        skipChildren() {
          skipped = depth;
        },
      };
      around.push(at);
      const got = visit(layer, at);
      if (got !== undefined) gathered.push(got);
    }
    return gathered;
  };

  const pages = () => host("pages");
  const currentPage = () => pages().find((page) => page.current);
  const selection = () => host("selection");

  const addPage = (name, options = {}) =>
    host("addPage", name ?? "Page", place(options.at, "addPage"), options.background ?? null);
  const copyPage = (page, name) => host("copyPage", key(page, "copyPage"), name ?? null);
  const movePage = (page, to) => {
    host("movePage", key(page, "movePage"), place(to, "movePage"));
  };
  const removePage = (page, options) => {
    host("removePage", key(page, "removePage"), options?.uses ?? null);
  };

  const variables = () => host("variables");
  const setVariables = (map, replaces) => {
    if (!isObject(map)) throw new Error('setVariables takes an object such as {ink: "#17231F"}');
    const isAll = replaces === true || replaces?.replace === true;
    const gone = isAll ? Object.keys(variables()).filter((name) => !(name in map)) : [];
    host("setVariables", { ...map, ...Object.fromEntries(gone.map((name) => [name, null])) });
  };
  const renameVariable = (from, to) => {
    host("renameVariable", from, to);
  };
  const axes = () => host("axes");
  const setAxes = (map) => {
    if (!isObject(map)) throw new Error('setAxes takes an object such as {mode: ["light", "dark"]}');
    host("setAxes", map);
  };

  const useStyle = (name, options = {}) => host("useStyle", name, options);

  const detach = (targets) => {
    each(targets, (target) => {
      host("detach", key(target, "detach"));
    });
  };
  const scale = (targets, by) => {
    each(targets, (target) => {
      host("scale", key(target, "scale"), by);
    });
  };
  const wrap = (targets, layer = {}) => host("wrap", keys(targets, "wrap"), layer);
  const unwrap = (target) => host("unwrap", key(target, "unwrap"));
  const align = (targets, side) => {
    host("align", keys(targets, "align"), side);
  };
  const spaceOut = (targets, way, gap) => {
    host("spaceOut", keys(targets, "spaceOut"), way, gap ?? null);
  };

  const emptySpace = (...given) => {
    const [w, h] = typeof given[0] === "number" ? given.splice(0, 2) : [];
    // As Pen has it, the page or layer to be near comes first.
    const isFirst = typeof given[0] === "string" || typeof given[0]?.id === "string";
    const first = isFirst ? given.shift() : undefined;
    const options = given[0] ?? {};
    const near = options.near ?? options.nextTo ?? first;
    return host("emptySpace", {
      w: w ?? options.w ?? options.width,
      h: h ?? options.h ?? options.height,
      near: near === undefined ? null : key(near, "emptySpace"),
      side: options.side ?? options.direction ?? null,
      gap: options.gap ?? options.padding ?? null,
      page: options.page === undefined ? null : key(options.page, "emptySpace"),
    });
  };

  const screenshot = (targets, options = {}) => {
    const wish = isObject(options) ? options : { size: options };
    host("screenshot", targets === undefined ? [] : keys(targets, "screenshot"), wish);
  };
  const exportTo = (targets, format, to, options = {}) => {
    // Everything can be said in one object, too.
    const wish = isObject(format) ? format : { ...options, format, to };
    // Without layers it is about the variables.
    return host("export", targets == null ? [] : keys(targets, "exportTo"), wish);
  };

  const assets = () => host("assets");
  const readAsset = (id) => host("readAsset", key(id, "readAsset"));
  const writeAsset = (name, text) => host("writeAsset", name, text);
  const editAsset = (id, edits) => host("editAsset", key(id, "editAsset"), edits);
  const addPicture = (path) => host("addPicture", path);

  const libraries = () => host("libraries");
  const useLibrary = (name, file) => host("useLibrary", name, file);
  const removeLibrary = (name, options) => {
    host("removeLibrary", name, options?.uses ?? null);
  };
  const renameDesign = (name) => {
    host("renameDesign", name);
  };

  Object.assign(globalThis, {
    insert, update, replace, move, remove, copy, get, find, findAll, box, walk,
    pages, currentPage, selection, addPage, copyPage, movePage, removePage,
    variables, setVariables, renameVariable, axes, setAxes, useStyle,
    detach, scale, wrap, unwrap, align, spaceOut, emptySpace, screenshot, exportTo,
    assets, readAsset, writeAsset, editAsset, addPicture, picture, svg, html, image,
    // Layers that a tool made ready.
    __given: (at, keys = {}) => host("given", at, keys),
    libraries, useLibrary, removeLibrary, renameDesign,
    // The names that agents know from Pen.
    Insert: insert,
    Update: update,
    Replace: replace,
    Move: move,
    Delete: remove,
    Copy: copy,
    Print: globalThis.print,
    Pages: pages,
    Selection: selection,
    TakeScreenshot: screenshot,
    Export: exportTo,
    GetVariables: variables,
    SetVariables: setVariables,
    ReadAsset: readAsset,
    WriteAsset: writeAsset,
    EditAsset: editAsset,
    Generate: generate,
    Get: (...given) => (given.some((value) => typeof value === "function") ? walk(...given) : get(...given)),
    FindEmptySpace: (...given) => {
      const found = emptySpace(...given);
      return { ...found, parentId: found.in };
    },
  });

  // A copy that nothing done to the original changes. Functions stay the same
  // ones, and things that are in several places still are.
  const copyOf = (value, seen) => {
    if (typeof value !== "object" || value === null) return value;
    if (seen.has(value)) return seen.get(value);
    const remember = (made) => {
      seen.set(value, made);
      return made;
    };
    if (Array.isArray(value)) {
      const made = remember([]);
      for (const one of value) made.push(copyOf(one, seen));
      return made;
    }
    if (value instanceof Map) {
      const made = remember(new Map());
      value.forEach((one, name) => made.set(copyOf(name, seen), copyOf(one, seen)));
      return made;
    }
    if (value instanceof Set) {
      const made = remember(new Set());
      value.forEach((one) => made.add(copyOf(one, seen)));
      return made;
    }
    if (Object.getPrototypeOf(value) !== Object.prototype) return value;
    const made = remember({});
    for (const [name, one] of Object.entries(value)) made[name] = copyOf(one, seen);
    return made;
  };

  // What a snippet keeps for the next one are the globals it makes. When its
  // changes don't happen, those go back to what they were.
  const known = new Map(Object.getOwnPropertyNames(globalThis).map((name) => [name, globalThis[name]]));
  let kept = [];
  return (given) => {
    // `Intl` comes with the first snippet that asks for it.
    const isOwn = (name) => !known.has(name) && name !== "Intl";
    const own = () => Object.getOwnPropertyNames(globalThis).filter(isOwn);
    // A snippet that calls something of its own `find` leaves the real one
    // for the next.
    known.forEach((value, name) => {
      if (!Object.is(globalThis[name], value)) globalThis[name] = value;
    });
    if (given?.forget) {
      own().forEach((name) => delete globalThis[name]);
      kept.forEach(([name, value]) => {
        globalThis[name] = value;
      });
    }
    const seen = new Map();
    kept = own().map((name) => [name, copyOf(globalThis[name], seen)]);
  };
})
