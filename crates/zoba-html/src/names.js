// What the code of a page calls the parts it is made of. This runs in the
// page's own world, because its frameworks keep that to themselves there.
(() => {
  const NOISE =
    /^(Fragment|Suspense|StrictMode|Profiler|Slot.*|Primitive.*|Presence|Portal|Memo.*|ForwardRef|Anonymous|Component|Root|App|Outlet|Routes?|RenderedRoute|.*(Provider|Consumer|Context|Boundary|Router|Handler|Wrapper|Template))$/;
  const isName = (name) => /^[A-Z][A-Za-z0-9]{2,40}$/.test(name) && /[a-z]{2}/.test(name) && !NOISE.test(name);
  const nameOf = (type) =>
    type?.displayName || type?.name || type?.render?.displayName || type?.render?.name || type?.type?.displayName || type?.type?.name || "";
  const fromFile = (file) => (file ?? "").split(/[\\/]/).pop().replace(/\.\w+$/, "");
  const names = {};
  const look = (root) => {
    for (const own of root.querySelectorAll("*")) {
      if (own.shadowRoot) look(own.shadowRoot);
      const at = own.getAttribute("data-zoba");
      if (at === null) continue;
      const key = Object.keys(own).find((name) => /^__react(Fiber|InternalInstance)\$/.test(name));
      let name = "";
      if (key) {
        // Up to the element around it, as long as nothing stands beside it:
        // the outermost of these is what it was asked for as.
        let inner = own[key];
        for (let outer = inner?.return, steps = 0; outer && typeof outer.type !== "string" && steps < 40; steps++) {
          if (outer.child !== inner && outer.child?.alternate !== inner) break;
          if (inner.sibling) break;
          const called = nameOf(outer.type);
          if (isName(called)) name = called;
          [inner, outer] = [outer, outer.return];
        }
      }
      const vue = own.__vueParentComponent;
      if (!name && vue?.subTree?.el === own) {
        const called = vue.type?.name || vue.type?.__name || fromFile(vue.type?.__file);
        if (isName(called)) name = called;
      }
      const file = own.__svelte_meta?.loc?.file;
      if (!name && file && own.parentElement?.__svelte_meta?.loc?.file !== file) {
        const called = fromFile(file);
        if (isName(called)) name = called;
      }
      if (name) names[at] = name;
    }
  };
  try {
    look(document);
  } catch {
    // Then it has no names.
  }
  return names;
})();
