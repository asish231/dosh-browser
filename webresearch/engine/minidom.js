/* webresearch mini-DOM — ES subset for QuickJS. Not Chromium. */
(function (global) {
  /* T12-D1: the event-trust secret — IIFE module scope, defined FIRST so
     every engine lane (cascade, focus, storage, frames, images) can mint
     trusted events, while page JS (which only sees the global exports)
     can never read the binding: `__trusted` from a page realm cannot
     match, so isTrusted is unforgeable. */
  var __HOST_TOKEN = "__wet" + String(Math.random()).replace(/[^0-9a-z]/g, "").slice(0, 22);
  /* Topic 03 §1 B1/B2 — the structural capture closure's trust boundary.
     B1: every engine-made node is branded into a closure-private WeakSet at
     construction; the insertion seams admit only branded nodes, so a Proxy
     wrapping a real node (a DIFFERENT object identity — WeakSet membership
     is by identity, no trap applies) cannot enter the tree at all, and a
     plain fake object is rejected with the spec's WebIDL TypeError.
     B2: the child list lives in a closure-private WeakMap (the spec's
     [SameObject] readonly childNodes); the page-visible accessor returns
     the registry's array, so a plain `el.childNodes = [...]` write is a
     silent no-op (sloppy) / TypeError (strict) — exactly Chrome — and the
     tree the page built through the engine's mutation seams is the only
     tree any capture can see. */
  var __ENGINE_NODES = new WeakSet();
  var __CHILDREN = new WeakMap();
  function __kidsOf(n) { return __SNAP_wmapGet.call(__CHILDREN, n) || []; }
  /* Topic 03 §1 B3 — closure-private layout state. The old `__SNAP_wmapGet.call(__BOX, el)` /
     `__SNAP_wmapGet.call(__LINES, el)` / `__SNAP_wmapGet.call(__LAYOUT_FONT, el)` / `__SNAP_wmapGet.call(__LAYOUT_CACHE, doc)` etc. were
     page-writable properties: accessor redefinition, prototype swaps,
     setPrototypeOf, data poisoning, and Proxy identity-forwarding could
     all tamper with what the capture paints. WeakMaps keyed by node/doc
     have NO property to trap — the page cannot reach the state at all. */
  var __BOX = new WeakMap();
  var __LINES = new WeakMap();
  var __LAYOUT_FONT = new WeakMap();
  var __CONTENT_EXTENT = new WeakMap();
  var __LAYOUT_CACHE = new WeakMap();
  var __LAYOUT_VERSION = new WeakMap();
  var __SCROLL_EXTENT = new WeakMap();
  var __KEYFRAMES = new WeakMap();
  /* Topic 03 §1 B4 — snapshotted builtins. Captured at IIFE time, before
     any page code runs: the capture machinery, the mutation seams, and the
     tripwire detector call ONLY through these bindings. A page that swaps
     WeakMap.prototype.get, Array.prototype.push, or
     Object.getOwnPropertyDescriptor can neither subvert the tree nor blind
     the detector — the swap itself is a tripwire hit (detector integrity).
     The CI grep rule: no bare prototype-resolved member call for these
     names outside this snapshot block and its __SNAP_* call sites. */
  var __SNAP_wsetHas = WeakSet.prototype.has;
  var __SNAP_wmapGet = WeakMap.prototype.get;
  var __SNAP_wmapSet = WeakMap.prototype.set;
  var __SNAP_wmapHas = WeakMap.prototype.has;
  var __SNAP_wmapDelete = WeakMap.prototype.delete;
  var __SNAP_arrPush = Array.prototype.push;
  var __SNAP_arrSplice = Array.prototype.splice;
  var __SNAP_arrIndexOf = Array.prototype.indexOf;
  var __SNAP_arrSlice = Array.prototype.slice;
  var __SNAP_arrForEach = Array.prototype.forEach;
  var __SNAP_arrSort = Array.prototype.sort;
  var __SNAP_arrIsArray = Array.isArray;
  var __SNAP_Proxy = Proxy;
  var __SNAP_reflectGet = Reflect.get;
  var __SNAP_reflectHas = Reflect.has;
  var __SNAP_reflectOwnKeys = Reflect.ownKeys;
  var __SNAP_reflectSet = Reflect.set;
  var __SNAP_reflectDelete = Reflect.deleteProperty;
  var __SNAP_gOPD = Object.getOwnPropertyDescriptor;
  var __SNAP_getProto = Object.getPrototypeOf;
  var __SNAP_hasOwn = Object.prototype.hasOwnProperty;
  var __SNAP_jsonParse = JSON.parse;
  var __SNAP_jsonStringify = JSON.stringify;
  /* The boot-time detector baseline: live-vs-snap comparisons at capture
     time — a swap of the detector's own tools is itself a hit (B5). */
  var __SNAP_gOPD_REF = Object.getOwnPropertyDescriptor;
  var __SNAP_getProto_REF = Object.getPrototypeOf;
  var __SNAP_hasOwn_REF = Object.prototype.hasOwnProperty;
  var _NativePromise = global.Promise;
  var _nativePromiseResolve = _NativePromise ? _NativePromise.resolve.bind(_NativePromise) : null;
  /* ECMAScript Integer-Indexed Exotic Objects [[Set]]: out-of-bounds writes are no-ops returning true */
  (function () {
    if (global.__WR_ENGINE === "doshgentv8") return;
    var typedArrayClasses = [
      Uint8Array, Int8Array, Uint8ClampedArray,
      Int16Array, Uint16Array, Int32Array, Uint32Array,
      Float32Array, Float64Array
    ];
    for (var i = 0; i < typedArrayClasses.length; i++) {
      var Cls = typedArrayClasses[i];
      if (!Cls) continue;
      (function (Original, name) {
        var Handler = function () {
          var args = Array.prototype.slice.call(arguments);
          var target = new (Function.prototype.bind.apply(Original, [null].concat(args)))();
          return new Proxy(target, {
            get: function (obj, prop, receiver) {
              var val = Reflect.get(obj, prop, obj);
              return typeof val === "function" ? val.bind(obj) : val;
            },
            set: function (obj, prop, val, receiver) {
              var idx = typeof prop === "symbol" ? NaN : Number(prop);
              if (Number.isInteger(idx) && (idx < 0 || idx >= obj.length)) {
                return true;
              }
              return Reflect.set(obj, prop, val, obj);
            }
          });
        };
        Handler.prototype = Original.prototype;
        Object.setPrototypeOf(Handler, Original);
        try { global[name] = Handler; } catch (e) {}
        try { if (typeof window !== "undefined") window[name] = Handler; } catch (e) {}
      })(Cls, Cls.name);
    }
  })();

  /* Native Function Cloaking: anti-fingerprinting & bot-detection defense */
  var _origFunctionToString = Function.prototype.toString;
  var _nativeFunctionMap = new WeakMap();

  function __makeNative(fn, name, length) {
    if (typeof fn !== "function") return fn;
    var fnName = name !== undefined ? String(name) : (fn.name || "");
    var fnLen = length !== undefined ? Number(length) : fn.length;
    try {
      Object.defineProperty(fn, "name", { value: fnName, configurable: true, writable: false });
      Object.defineProperty(fn, "length", { value: fnLen, configurable: true, writable: false });
    } catch (e) {}
    _nativeFunctionMap.set(fn, { name: fnName, length: fnLen });
    return fn;
  }

  var _customToString = function toString() {
    if (typeof this !== "function") {
      return _origFunctionToString.call(this);
    }
    if (this === _customToString) {
      return "function toString() { [native code] }";
    }
    var meta = _nativeFunctionMap.get(this);
    if (meta) {
      return "function " + (meta.name || "") + "() { [native code] }";
    }
    return _origFunctionToString.call(this);
  };
  __makeNative(_customToString, "toString", 0);
  try {
    Object.defineProperty(Function.prototype, "toString", {
      value: _customToString,
      writable: true,
      enumerable: false,
      configurable: true
    });
  } catch (e) {
    Function.prototype.toString = _customToString;
  }

  function __cloakObject(obj, map) {
    if (!obj) return;
    for (var k in map) {
      if (typeof obj[k] === "function") {
        __makeNative(obj[k], k, map[k]);
      }
    }
  }

  function __cloakRuntimeGlobals(g) {
    if (!g) return;
    __cloakObject(g, {
      fetch: 1,
      setTimeout: 1,
      clearTimeout: 1,
      setInterval: 1,
      clearInterval: 1,
      requestAnimationFrame: 1,
      cancelAnimationFrame: 1,
      atob: 1,
      btoa: 1,
      alert: 0,
      confirm: 0,
      prompt: 0,
      open: 0,
      close: 0,
      scroll: 1,
      scrollTo: 1,
      scrollBy: 1,
      postMessage: 1,
      getComputedStyle: 1,
      matchMedia: 1,
      addEventListener: 2,
      removeEventListener: 2,
      dispatchEvent: 1
    });

    if (g.navigator) {
      __cloakObject(g.navigator, {
        sendBeacon: 1,
        getGamepads: 0,
        getBattery: 0
      });
      if (g.navigator.permissions) __cloakObject(g.navigator.permissions, { query: 1 });
      if (g.navigator.clipboard) __cloakObject(g.navigator.clipboard, { readText: 0, writeText: 1 });
      if (g.navigator.mediaDevices) __cloakObject(g.navigator.mediaDevices, { enumerateDevices: 0, getUserMedia: 1 });
    }

    if (g.chrome) {
      __cloakObject(g.chrome, {
        loadTimes: 0,
        csi: 0
      });
    }

    if (g.localStorage) {
      __cloakObject(g.localStorage, {
        getItem: 1,
        setItem: 2,
        removeItem: 1,
        clear: 0,
        key: 1
      });
    }

    if (g.sessionStorage) {
      __cloakObject(g.sessionStorage, {
        getItem: 1,
        setItem: 2,
        removeItem: 1,
        clear: 0,
        key: 1
      });
    }

    if (g.Notification) {
      __makeNative(g.Notification, "Notification", 1);
      __cloakObject(g.Notification, { requestPermission: 0 });
    }

    if (g.BroadcastChannel) {
      __makeNative(g.BroadcastChannel, "BroadcastChannel", 1);
      if (g.BroadcastChannel.prototype) __cloakObject(g.BroadcastChannel.prototype, { postMessage: 1, close: 0 });
    }

    if (g.DOMParser) {
      __makeNative(g.DOMParser, "DOMParser", 0);
      if (g.DOMParser.prototype) __cloakObject(g.DOMParser.prototype, { parseFromString: 1 });
    }

    if (g.Event) __makeNative(g.Event, "Event", 1);
    if (g.CustomEvent) __makeNative(g.CustomEvent, "CustomEvent", 1);
    if (g.Node) __makeNative(g.Node, "Node", 0);
    if (g.Element) __makeNative(g.Element, "Element", 0);
    if (g.HTMLElement) __makeNative(g.HTMLElement, "HTMLElement", 0);
    if (g.Document) __makeNative(g.Document, "Document", 0);
    if (g.DocumentFragment) __makeNative(g.DocumentFragment, "DocumentFragment", 0);
    if (g.Text) __makeNative(g.Text, "Text", 1);
    if (g.FormData) __makeNative(g.FormData, "FormData", 0);
    if (g.MutationObserver) __makeNative(g.MutationObserver, "MutationObserver", 1);
    if (g.IntersectionObserver) __makeNative(g.IntersectionObserver, "IntersectionObserver", 1);
    if (g.ResizeObserver) __makeNative(g.ResizeObserver, "ResizeObserver", 1);
    /* The chl_page audit stringifies constructors after its presence
       checks: an uncloaked PerformanceObserver printed its full source
       where Chrome prints [native code] — an instant fake-browser
       verdict. Cloak the observer family + the other JS-defined
       builtins the audits stringify. */
    if (g.PerformanceObserver) {
      __makeNative(g.PerformanceObserver, "PerformanceObserver", 1);
      if (g.PerformanceObserver.prototype) __cloakObject(g.PerformanceObserver.prototype, { observe: 1, disconnect: 0, takeRecords: 0 });
    }
    if (g.MutationObserver) {
      __makeNative(g.MutationObserver, "MutationObserver", 1);
      if (g.MutationObserver.prototype) __cloakObject(g.MutationObserver.prototype, { observe: 1, disconnect: 0, takeRecords: 0 });
    }
    if (g.IntersectionObserver && g.IntersectionObserver.prototype) {
      __cloakObject(g.IntersectionObserver.prototype, { observe: 1, disconnect: 0, takeRecords: 0, unobserve: 1 });
    }
    if (g.ResizeObserver && g.ResizeObserver.prototype) {
      __cloakObject(g.ResizeObserver.prototype, { observe: 1, disconnect: 0, unobserve: 1 });
    }
    if (g.TextEncoder) {
      __makeNative(g.TextEncoder, "TextEncoder", 0);
      if (g.TextEncoder.prototype) __cloakObject(g.TextEncoder.prototype, { encode: 1, encodeInto: 2 });
    }
    if (g.TextDecoder) {
      __makeNative(g.TextDecoder, "TextDecoder", 0);
      if (g.TextDecoder.prototype) __cloakObject(g.TextDecoder.prototype, { decode: 1 });
    }
    if (g.structuredClone) __makeNative(g.structuredClone, "structuredClone", 1);
    if (g.queueMicrotask) __makeNative(g.queueMicrotask, "queueMicrotask", 1);
    if (g.EventSource) {
      __makeNative(g.EventSource, "EventSource", 1);
      if (g.EventSource.prototype) __cloakObject(g.EventSource.prototype, { close: 0 });
    }
    if (g.AudioContext) __makeNative(g.AudioContext, "AudioContext", 0);
    if (g.webkitAudioContext) __makeNative(g.webkitAudioContext, "webkitAudioContext", 0);
    if (g.OfflineAudioContext) __makeNative(g.OfflineAudioContext, "OfflineAudioContext", 1);
    if (g.webkitOfflineAudioContext) __makeNative(g.webkitOfflineAudioContext, "webkitOfflineAudioContext", 1);
    if (g.RTCPeerConnection) __makeNative(g.RTCPeerConnection, "RTCPeerConnection", 0);
    if (g.webkitRTCPeerConnection) __makeNative(g.webkitRTCPeerConnection, "webkitRTCPeerConnection", 0);
    if (g.RTCIceCandidate) __makeNative(g.RTCIceCandidate, "RTCIceCandidate", 1);
    if (g.RTCSessionDescription) __makeNative(g.RTCSessionDescription, "RTCSessionDescription", 1);
    if (g.SpeechSynthesisUtterance) __makeNative(g.SpeechSynthesisUtterance, "SpeechSynthesisUtterance", 0);
    if (g.speechSynthesis) {
      __cloakObject(g.speechSynthesis, {
        getVoices: 0,
        speak: 1,
        cancel: 0,
        pause: 0,
        resume: 0
      });
    }
  }

  function Node(type, name, attrs, kids) {
    this.nodeType = type;
    this.nodeName = name;
    this.tagName = type === 1 ? String(name).toUpperCase() : "";
    this.attributes = attrs || {};
    this.parentNode = null;
    this._listeners = {};
    var __kids = kids || [];
    __SNAP_wmapSet.call(__CHILDREN, this, __kids);
    var self = this;
    __kids.forEach(function (c) { c.parentNode = self; });
    try { __ENGINE_NODES.add(self); } catch (eBrand) {}
  }
  /* B2: the spec's [SameObject] readonly childNodes — a getter-only
     prototype accessor over the closure-private registry. A plain write is
     a silent no-op (sloppy) or TypeError (strict), matching Chrome; the
     registry — and therefore the tree — is unreachable by property write. */
  Object.defineProperty(Node.prototype, "childNodes", {
    get: function () { return __kidsOf(this); },
    configurable: true
  });
  Node.ELEMENT_NODE = 1;
  Node.TEXT_NODE = 3;
  Node.DOCUMENT_NODE = 9;

  function _notifyConnected(node) {
    if (!node || node.nodeType !== 1) return;
    if (typeof node.connectedCallback === "function") {
      try { node.connectedCallback(); } catch (e) {}
    }
    if (node.childNodes && node.childNodes.length) {
      for (var i = 0; i < node.childNodes.length; i++) _notifyConnected(node.childNodes[i]);
    }
  }

  function _notifyDisconnected(node) {
    if (!node || node.nodeType !== 1) return;
    if (typeof node.disconnectedCallback === "function") {
      try { node.disconnectedCallback(); } catch (e) {}
    }
    if (node.childNodes && node.childNodes.length) {
      for (var i = 0; i < node.childNodes.length; i++) _notifyDisconnected(node.childNodes[i]);
    }
  }

  /* Runtime-injected scripts (document.createElement('script')) can't be seen
     by the static extractor. Push them onto a queue that the host drains after
     each pump pass so dynamically-loaded bundles execute.

     Both appendChild and insertBefore must call this. reCAPTCHA's api.js
     inserts its client bundle with `firstScript.parentNode.insertBefore(tag,
     firstScript)`, so an appendChild-only hook left grecaptcha.render
     undefined and the widget never appeared. */
  function __noteInjectedScripts(child) {
    if (!child) return;
    var __t = (child.nodeName || "").toLowerCase();
    if (__t !== "script" && __t !== "#document-fragment") return;
    var scripts;
    if (__t === "script") scripts = [child];
    else if (child.querySelectorAll) scripts = child.querySelectorAll("script");
    else return;
    for (var s = 0; s < scripts.length; s++) {
      var el = scripts[s];
      /* Frames owned by the REAL frame-realm lane hydrate their DOM here
         but execute their scripts in their own isolated realm (the session
         registers a real realm for every runtime iframe). Executing the
         frame's scripts HERE TOO ran a SECOND widget state machine in the
         parent's context — two machines answered the parent's handshake
         with colliding sequence numbers, the handshake never validated,
         and turnstile tore the widget down and re-rendered it (31x) until
         the edge minted a fallback clearance no client could replay. */
      if (el.__wrFrameNoExec) continue;
      var info = {
        src: el.getAttribute("src") || "",
        text: el.textContent || "",
        type: (el.getAttribute("type") || "").toLowerCase()
      };
      if (info.src || info.text) {
        globalThis.__WR_INJECTED_SCRIPTS = globalThis.__WR_INJECTED_SCRIPTS || [];
        globalThis.__WR_INJECTED_SCRIPTS.push(info);
      }
    }
  }

  /* Runtime-created iframes are invisible to the static HTML scan that seeds
     the frame lane (collect_iframes parses the response body). Cloudflare's
     managed challenge — and every Turnstile widget — begins by creating an
     iframe at runtime and waiting for its `load`. With no seed, the frame is
     never fetched, `load` never fires, and the challenge script parks forever
     and falls through to its "Browser not supported" branch.

     The queue is a live DOM query rather than an append-time snapshot: a
     widget may set `src` before OR after appendChild, and re-reading the
     element at drain time covers both orderings. `__WR_FRAME_SEEN` makes the
     drain idempotent across passes. */
  function __wrFrameSrc(el) {
    if (!el) return "";
    try {
      var s = el.getAttribute("src") || el.src || "";
      return String(s).trim();
    } catch (e) { return ""; }
  }

  /* Shadow-tree iframe collector: a real browser loads iframes inside
     shadow trees (open OR closed) exactly like light-DOM ones. The CF
     turnstile widget appends its challenge iframe into a CLOSED shadow
     root — querySelectorAll never traverses shadow trees (spec), so the
     light-DOM query below starved the frame lane and the widget waited
     for a load that never came. This is HOST-side engine code: walking
     the internal _shadow slots is the loader's own business, invisible
     to page scripts. */
  function __wrCollectIframesDeep(node, out, depth) {
    if (!node || depth > 32) return out;
    var kids = node.children ? node.children : [];
    for (var i = 0; i < kids.length; i++) {
      var el = kids[i];
      if (String(el.nodeName).toLowerCase() === "iframe") out.push(el);
      __wrCollectIframesDeep(el, out, depth + 1);
      if (el._shadow && el._shadow.children) {
        __wrCollectIframesDeep(el._shadow, out, depth + 1);
      }
    }
    return out;
  }
  function __wrAllIframes() {
    var doc = global.document;
    var out = [];
    if (doc && doc.body) __wrCollectIframesDeep(doc.body, out, 0);
    // Frames outside body (rare, e.g. appended to documentElement)
    if (doc && doc.documentElement && doc.documentElement !== doc.body) {
      var dk = doc.documentElement.children || [];
      for (var j = 0; j < dk.length; j++) {
        if (dk[j] !== doc.body) {
          __wrCollectIframesDeep(dk[j], out, 0);
          if (dk[j]._shadow && dk[j]._shadow.children) __wrCollectIframesDeep(dk[j]._shadow, out, 0);
        }
      }
    }
    return out;
  }

  /* All iframe srcs in the live DOM (shadow trees included) — the session's
     frame lane reads this to boot real frame realms for RUNTIME-created
     frames (the CF turnstile widget lives in a closed shadow root). */
  global.__wrRuntimeFrameSrcs = function () {
    var out = [];
    var seen = {};
    var frames = __wrAllIframes();
    for (var i = 0; i < frames.length; i++) {
      var s = __wrFrameSrc(frames[i]);
      if (!s || s.indexOf("about:") === 0 || s.indexOf("javascript:") === 0) continue;
      if (seen[s]) continue;
      seen[s] = true;
      out.push(s);
      __wrNoteRuntimeFrameSrc(s);
      if (out.length >= 16) break;
    }
    return JSON.stringify(out);
  };
  /* Ring buffer of every runtime iframe src EVER created in this document —
     including elements already torn down. The CF challenge's widget iframe
     lives ~300ms inside goto's settle passes; the session's realm-creation
     pass (ensure_frame_docs) runs AFTER the settle and found only a dead
     DOM — so the widget NEVER got a real frame realm, no matter how many
     times it rendered. The host reads this list to seed realms for frames
     that existed earlier in the pass. */
  var __wrRuntimeFrameRing = [];
  function __wrNoteRuntimeFrameSrc(s) {
    try {
      var str = String(s || "");
      if (!str || str.indexOf("about:") === 0 || str.indexOf("javascript:") === 0) return;
      if (__SNAP_arrIndexOf.call(__wrRuntimeFrameRing, str) >= 0) return;
      __SNAP_arrPush.call(__wrRuntimeFrameRing, str);
      if (__wrRuntimeFrameRing.length > 16) __SNAP_arrSplice.call(__wrRuntimeFrameRing, 0, __wrRuntimeFrameRing.length - 16);
    } catch (eRing) {}
  }
  global.__wrSeenRuntimeFrames = function () {
    return JSON.stringify(__wrRuntimeFrameRing.slice());
  };

  global.__wrPendingFrames = function () {
    var doc = global.document;
    if (!doc || !doc.querySelectorAll) return "[]";
    var seen = globalThis.__WR_FRAME_SEEN = globalThis.__WR_FRAME_SEEN || {};
    var out = [];
    var frames = __wrAllIframes();
    for (var i = 0; i < frames.length; i++) {
      var src = __wrFrameSrc(frames[i]);
      if (!src || src.indexOf("about:") === 0 || src.indexOf("javascript:") === 0) continue;
      __wrNoteRuntimeFrameSrc(src);
      if (seen[src]) continue;
      out.push({
        src: src,
        name: String(frames[i].getAttribute("name") || ""),
        title: String(frames[i].getAttribute("title") || "")
      });
      if (out.length >= 8) break;
    }
    return JSON.stringify(out);
  };

  /* Hydrate one runtime-created iframe: inject the fetched document into its
     contentDocument and fire `load` on the element in the owning realm. One
     host call so the two halves cannot drift apart. `executeScripts=false`
     hydrates the DOM ONLY — the frame's scripts run in its real frame realm
     (the session registers one for every runtime iframe); executing them
     here too ran a duplicate widget state machine in the parent's context. */
  global.__wrHydrateFrame = function (srcAttr, html, executeScripts) {
    var doc = global.document;
    if (!doc || !doc.querySelectorAll) return false;
    var want = String(srcAttr || "");
    var frames = __wrAllIframes();
    var el = null;
    for (var i = 0; i < frames.length; i++) {
      var s = __wrFrameSrc(frames[i]);
      if (s && (s === want || want.indexOf(s) === 0 || s.indexOf(want) === 0)) {
        el = frames[i];
        break;
      }
    }
    if (!el) return false;
    /* The cw stub (and its __injectFrameContent) materializes on the FIRST
       contentWindow access. Before api.js's first meow (its ~900ms watchcat
       tick) nobody has touched contentWindow — the hydrate found the element
       but no injector, returned false, and the drain re-FETCHED the same
       document every pump for the whole watchcat interval (30 observed
       network fetches for one iframe). A real browser loads the frame's
       document regardless; materialize the stub here. */
    if (typeof el.__injectFrameContent !== "function") {
      try { void el.contentWindow; } catch (eMat) {}
    }
    var injected = false;
    if (typeof el.__injectFrameContent === "function") {
      try { injected = !!el.__injectFrameContent(html, executeScripts); } catch (e) { injected = false; }
    }
    var seen = globalThis.__WR_FRAME_SEEN = globalThis.__WR_FRAME_SEEN || {};
    /* Only mark seen when the content actually landed — the old code marked
       seen even when __injectFrameContent was missing/failed, so a failed
       hydration was never retried and the widget iframe stayed an empty
       stub while looking "handled". */
    if (injected) seen[want] = true;
    try { globalThis.__wrFireFrameLoad(want); } catch (e) {}
    return injected;
  };

  /* Injected scripts execute through the host drain, but the element's
     `load` event was never dispatched — so every `script.onload` continuation
     died. Cloudflare's challenge bootstrap uses exactly that callback path. */
  global.__wrFireScriptLoad = function (srcAttr) {
    var doc = global.document;
    if (!doc || !doc.querySelectorAll) return false;
    var want = String(srcAttr || "");
    if (!want) return false;
    var scripts = doc.querySelectorAll("script");
    for (var i = 0; i < scripts.length; i++) {
      var s = String(scripts[i].getAttribute("src") || scripts[i].src || "");
      if (s && (s === want || s.indexOf(want) === 0 || want.indexOf(s) === 0)) {
        var ev = new global.Event("load", { isTrusted: true, __trusted: __HOST_TOKEN });
        ev.target = scripts[i];
        try { scripts[i].dispatchEvent(ev); } catch (e) {}
        return true;
      }
    }
    return false;
  };

  /* A throwing event listener must be observable. Swallowing it silently made
     a reCAPTCHA checkbox click look like "nothing happened": the visual state
     changed, the handler threw, and no network request was ever made. The
     stack makes "which listener" answerable without re-instrumentation. */
  function __noteEventListenerError(type, e) {
    try {
      globalThis.__WR_EVENT_ERRORS = globalThis.__WR_EVENT_ERRORS || [];
      if (globalThis.__WR_EVENT_ERRORS.length < 50) {
        var msg = String((e && e.message) || e);
        var stack = (e && e.stack) ? " @" + String(e.stack).split("\n").slice(0, 3).join(" | ") : "";
        globalThis.__WR_EVENT_ERRORS.push(
          String(type) + ": " + (msg + stack).slice(0, 400)
        );
      }
    } catch (_) {}
  }

  /* postMessage's second argument is either a targetOrigin string or a
     WindowPostMessageOptions bag. ReCAPTCHA passes the bag form, which used
     to stringify to "[object Object]" and made every target message fail the
     origin check. Spec: an options bag without targetOrigin defaults to "/",
     meaning "same origin as the sender". */
  function __resolveTargetOrigin(arg) {
    if (typeof arg === "string") return arg;
    if (arg && typeof arg === "object") {
      if (typeof arg.targetOrigin === "string") return arg.targetOrigin;
      return "/";
    }
    if (arg === undefined || arg === null) return "*";
    return String(arg);
  }

  /* Resolve the real Window object a cross-document message came from.

     The runtime router only knows origins and frame URLs, so delivery used to
     hand every message a fresh anonymous sourceProxy. ReCAPTCHA's parent-side
     listener (and every other widget that completes a postMessage handshake)
     compares event.source against the specific Window objects tied to its own
     iframes — an anonymous proxy fails that identity check silently, which is
     exactly why the recaptcha-setup handshake never completed here.

     Sender hints are attached by the routing layer:
       {"window": "parent"}                - sender is this context's parent
       {"window": "frame", "src": "<url>"} - sender is the iframe with this src
  */
  function __resolveSenderSource(hint) {
    var h = hint;
    if (typeof h === "string") {
      try { h = JSON.parse(h); } catch (e) { return null; }
    }
    if (!h || typeof h !== "object") return null;
    if (h.window === "parent") return global.parent || null;
    if (h.window === "frame") {
      var want = String(h.src || "");
      if (!want) return null;
      /* Shadow-piercing: the turnstile widget iframe lives in a (closed)
         shadow root — the glass pane the orchestrate VM attaches. A
         light-DOM querySelectorAll here returns [] while the widget's
         messages keep arriving, so `event.source` resolved to null for
         EVERY widget→parent message and the parent's turnstile listener
         ignored them all ("Ignored message from unexpected source"),
         the meow/food handshake never completed, and the widget was
         torn down and re-rendered (31x) until a weak fallback clearance
         was minted that the edge then refused on replay. The frame-boot
         lane (__wrRuntimeFrameSrcs) always used __wrAllIframes(); the
         sender resolver must use the same shadow-aware enumeration. */
      var frames = __wrAllIframes();
      var wantCb = (want.match(/[?&]cb=([^&]*)/) || [undefined, ""])[1];
      /* CF turnstile widget-family normalization: each render mints a fresh
         widgetId into its rch URL (.../rch/<widgetId>/<sitekey>/...). The
         hint's src (from the frame doc's seed) is an EARLIER render's URL;
         the live iframes carry the CURRENT render's — the path-prefix compare
         diverges exactly at the id segment and every widget->parent message
         resolved to a null source. Strip the per-render id segment from both
         sides before comparing. */
      var normRch = function (u) {
        var s = String(u);
        var p = s.indexOf("/rch/");
        if (p < 0) return s;
        var rest = s.slice(p + 5);
        var parts = rest.split("/");
        if (parts.length > 2) return s.slice(0, p + 5) + "<id>/" + parts.slice(2).join("/");
        return s;
      };
      var wantN = normRch(want);
      var wantPath = String(wantN).replace(/^https?:\/\/[^/]+/i, "");
      var best = null;
      var bestScore = 0;
      for (var i = 0; i < frames.length; i++) {
        var se = (frames[i].getAttribute && frames[i].getAttribute("src")) || "";
        if (!se) continue;
        var seN = normRch(se);
        var score = 0;
        if (seN === wantN) score = 1000;
        else {
          var seCb = (se.match(/[?&]cb=([^&]*)/) || [undefined, ""])[1];
          if (wantCb && seCb === wantCb) score = 800;
          else {
            var sePath = String(seN).replace(/^https?:\/\/[^\/]+/i, "");
            var sp = sePath.split("?")[0];
            var wp = wantPath.split("?")[0];
            if (sp && wp && (sp === wp || wp.indexOf(sp) === 0 || sp.indexOf(wp) === 0)) score = 400;
          }
        }
        if (score > bestScore) { bestScore = score; best = frames[i]; }
      }
      if (best && bestScore > 0) {
        try { return best.contentWindow; } catch (e) { return null; }
      }
    }
    return null;
  }

  /* Frame-load lifecycle: when a frame's document finishes loading, the
     iframe ELEMENT in its parent realm fires a `load` event (spec
     behavior; it does not bubble). Widget parents gate on it —
     reCAPTCHA's parent client will not process its anchor's channel
     messages until the anchor iframe's load has fired, so an engine that
     never dispatches it leaves the widget's handshake permanently
     "waiting for the anchor" and the checkbox never resolves.
     Both the onload property and addEventListener('load') handlers run,
     each exactly once, like a real browser. */
  global.__wrFireFrameLoad = function (srcAttr) {
    var want = String(srcAttr || "");
    var frames = __wrAllIframes();
    var el = null;
    for (var i = 0; i < frames.length; i++) {
      var s = (frames[i].getAttribute && frames[i].getAttribute("src")) || "";
      if (s && (s === want || want.indexOf(s) === 0 || s.indexOf(want) === 0)) {
        el = frames[i];
        break;
      }
    }
    if (!el) return false;
    var loadListeners = (el._listeners && el._listeners.load) ? el._listeners.load.length : 0;
    try {
      globalThis.__WR_FRAME_LOADS = globalThis.__WR_FRAME_LOADS || [];
      if (globalThis.__WR_FRAME_LOADS.length < 20) {
        globalThis.__WR_FRAME_LOADS.push({
          src: String((el.getAttribute && el.getAttribute("src")) || "").slice(0, 90),
          onload: typeof el.onload === "function",
          listeners: loadListeners
        });
      }
    } catch (eRec) {}
    var ev = new global.Event("load", { isTrusted: true, __trusted: __HOST_TOKEN });
    ev.target = el;
    /* Element.dispatchEvent runs both the addEventListener('load') handlers
       and the el.onload property — exactly once each, like a real browser.
       Calling onload manually here as well made every load fire twice. */
    try { el.dispatchEvent(ev); } catch (e) {}
    return true;
  };

  Node.prototype.appendChild = function (child) {
    if (!child) return child;
    /* B1: only engine-branded nodes enter the tree (WebIDL: appending a
       non-Node throws TypeError in real browsers). A Proxy wrapping a real
       node is a different identity — the WeakSet check rejects it before
       any trap can run. */
    if (!__SNAP_wsetHas.call(__ENGINE_NODES, child)) {
      throw new TypeError(
        "Failed to execute 'appendChild': parameter 1 is not of type 'Node'");
    }
    /* Spec: appending a DocumentFragment inserts its CHILDREN (the fragment
       itself never enters the tree). Each child flows through this method,
       so mutation records and injected-script detection fire per child. */
    if (child.nodeType === 11) {
      var fragKids = __SNAP_arrSlice.call(__kidsOf(child));
      for (var fk = 0; fk < fragKids.length; fk++) {
        this.appendChild(fragKids[fk]);
      }
      return child;
    }
    if (child.parentNode) child.parentNode.removeChild(child);
    child.parentNode = this;
    __SNAP_arrPush.call(__kidsOf(this), child);
    queueMutation("childList", this, { addedNodes: [child] });
    _notifyConnected(child);
    /* Node names in this engine are LOWERCASE ('script'), so the old
       `=== "SCRIPT"` check never matched and the entire injection lane was
       dead (re-audit 2026-10-27). */
    __noteInjectedScripts(child);
    /* Runtime-frame src ring buffer: note the iframe at CREATION time (the
       session's realm lane reads the buffer even after the element is torn
       down — a live-only query always missed the ~300ms-lived widget). */
    if (String(child.nodeName || "").toLowerCase() === "iframe") {
      try { __wrNoteRuntimeFrameSrc(child.getAttribute("src") || child.src || ""); } catch (eNrf) {}
    }
    return child;
  };
  Node.prototype.removeChild = function (child) {
    var i = __SNAP_arrIndexOf.call(__kidsOf(this), child);
    if (i >= 0) {
      __SNAP_arrSplice.call(__kidsOf(this), i, 1);
      child.parentNode = null;
      queueMutation("childList", this, { removedNodes: [child] });
      _notifyDisconnected(child);
    }
    return child;
  };
  Node.prototype.remove = function () {
    /* DOM spec: remove self from parent. A single missing method here
       (LinkedIn's cdnMonitor calls el.remove() at line 30) kills a page's
       entire bootstrap when absent. */
    if (this.parentNode) this.parentNode.removeChild(this);
  };
  Node.prototype.insertBefore = function (child, ref) {
    /* Spec: insertBefore with a string throws TypeError. The old code pushed
       the raw string into childNodes, and the serializer then failed — the
       runtime's fallback silently discarded the entire pass's DOM mutations
       with errors=0 (re-audit finding). */
    if (typeof child === "string") {
      throw new TypeError("Failed to execute 'insertBefore': parameter 1 is not of type 'Node'");
    }
    /* B1: the brand check (same contract as appendChild). */
    if (child && !__SNAP_wsetHas.call(__ENGINE_NODES, child)) {
      throw new TypeError(
        "Failed to execute 'insertBefore': parameter 1 is not of type 'Node'");
    }
    if (!ref) return this.appendChild(child);
    if (child.parentNode) child.parentNode.removeChild(child);
    var i = __kidsOf(this).indexOf(ref);
    if (i < 0) return this.appendChild(child);
    child.parentNode = this;
    __kidsOf(this).splice(i, 0, child);
    queueMutation("childList", this, { addedNodes: [child] });
    _notifyConnected(child);
    __noteInjectedScripts(child);
    return child;
  };
  Node.prototype.replaceChild = function (neu, old) {
    this.insertBefore(neu, old);
    this.removeChild(old);
    return old;
  };
  /* Node.parentElement — spec: the parent node when it is an ELEMENT,
     null otherwise. Missing entirely: document.body.parentElement read as
     null/undefined while every real browser returns the <html> element —
     the CF turnstile api.js's requestExtraParams handler reads
     O(document.body.parentElement) in its parameter bundle, the undefined
     crashed the handler (a `.length` read on the helper's result), and the
     extraParams reply never posted — the widget starved and declared
     widgetStale. */
  Object.defineProperty(Node.prototype, "parentElement", {
    get: function () {
      var p = this.parentNode;
      return p && p.nodeType === 1 ? p : null;
    },
    configurable: true
  });
  /* ---- The element-traversal family (spec: ChildNode/ParentNode mixins).
     previousElementSibling / nextElementSibling / firstElementChild /
     lastElementChild / childElementCount were ALL missing — zero
     occurrences. The CF turnstile api.js's widget-signature builder (_a)
     walks previousElementSibling chains and the extraParams bundle reads
     them via its helpers; every read returned undefined and the handler
     crashed. */
  Object.defineProperty(Node.prototype, "previousElementSibling", {
    get: function () {
      var sibs = this.parentNode ? __kidsOf(this.parentNode) : [];
      for (var i = sibs.indexOf(this) - 1; i >= 0; i--) {
        if (sibs[i].nodeType === 1) return sibs[i];
      }
      return null;
    },
    configurable: true
  });
  Object.defineProperty(Node.prototype, "nextElementSibling", {
    get: function () {
      var sibs = this.parentNode ? __kidsOf(this.parentNode) : [];
      for (var i = sibs.indexOf(this) + 1; i < sibs.length; i++) {
        if (sibs[i].nodeType === 1) return sibs[i];
      }
      return null;
    },
    configurable: true
  });
  Object.defineProperty(Node.prototype, "firstElementChild", {
    get: function () {
      var sibs = __kidsOf(this);
      for (var i = 0; i < sibs.length; i++) {
        if (sibs[i].nodeType === 1) return sibs[i];
      }
      return null;
    },
    configurable: true
  });
  Object.defineProperty(Node.prototype, "lastElementChild", {
    get: function () {
      var sibs = __kidsOf(this);
      for (var i = sibs.length - 1; i >= 0; i--) {
        if (sibs[i].nodeType === 1) return sibs[i];
      }
      return null;
    },
    configurable: true
  });
  Object.defineProperty(Node.prototype, "childElementCount", {
    get: function () {
      var sibs = __kidsOf(this);
      var n = 0;
      for (var i = 0; i < sibs.length; i++) {
        if (sibs[i].nodeType === 1) n++;
      }
      return n;
    },
    configurable: true
  });
  /* ---- NodeFilter + the document traversal API (NodeIterator /
     TreeWalker). The api.js's DOM-signature hasher (Oa) walks the subtree
     with createNodeIterator(root, SHOW_ELEMENT | SHOW_TEXT) — the missing
     API crashed the extraParams bundle build. */
  var __NodeFilter = {
    FILTER_ACCEPT: 1, FILTER_REJECT: 2, FILTER_SKIP: 3,
    SHOW_ALL: 0xFFFFFFFF, SHOW_ELEMENT: 1, SHOW_ATTRIBUTE: 2, SHOW_TEXT: 4,
    SHOW_CDATA_SECTION: 8, SHOW_ENTITY_REFERENCE: 16, SHOW_ENTITY: 32,
    SHOW_PROCESSING_INSTRUCTION: 64, SHOW_COMMENT: 128, SHOW_DOCUMENT: 256,
    SHOW_DOCUMENT_TYPE: 512, SHOW_DOCUMENT_FRAGMENT: 1024, SHOW_NOTATION: 2048
  };
  try { Object.defineProperty(__NodeFilter, Symbol.toStringTag, { value: "NodeFilter" }); } catch (eNf) {}
  global.NodeFilter = __NodeFilter;
  function __wrCollectTree(root, mask, out) {
    var walk = function (n) {
      var kids = n.childNodes || [];
      for (var i = 0; i < kids.length; i++) {
        var k = kids[i];
        var t = k.nodeType;
        var bit = (t === 1 ? 1 : (t === 3 ? 4 : (t === 8 ? 128 : (t === 9 ? 256 : (t === 10 ? 512 : (t === 11 ? 1024 : 0))))));
        if (bit && (mask & bit)) out.push(k);
        walk(k);
      }
    };
    walk(root);
  }
  function __wrNodeIterator(root, mask) {
    var nodes = [];
    __wrCollectTree(root, mask === undefined ? 0xFFFFFFFF : mask, nodes);
    var idx = -1;
    var it = {
      root: root, whatToShow: mask === undefined ? 0xFFFFFFFF : mask,
      nextNode: function () { idx++; return idx < nodes.length ? nodes[idx] : null; },
      previousNode: function () { idx--; return idx >= 0 && idx < nodes.length ? nodes[idx] : null; }
    };
    try { Object.defineProperty(it, Symbol.toStringTag, { value: "NodeIterator" }); } catch (eIt) {}
    return it;
  }
  /* ---- ParentNode/ChildNode insertion methods ----
     Real production scripts call these (example.com's s.js calls
     document.body.prepend(...); GitHub and most React trees use append).
     They accept variadic nodes or strings (strings become Text nodes, per
     spec) and route through insertBefore/appendChild so mutation records,
     connected/disconnected notification, and injected-script detection all
     still fire. */
  function __toInsertable(v) {
    if (typeof v === "string") return new Text(v);
    return v;
  }
  Node.prototype.append = function () {
    for (var i = 0; i < arguments.length; i++) {
      var n = __toInsertable(arguments[i]);
      if (n) this.appendChild(n);
    }
  };
  Node.prototype.prepend = function () {
    var ref = this.childNodes.length ? this.childNodes[0] : null;
    for (var j = arguments.length - 1; j >= 0; j--) {
      var n2 = __toInsertable(arguments[j]);
      if (n2) this.insertBefore(n2, ref);
    }
  };
  Node.prototype.before = function () {
    if (!this.parentNode) return;
    for (var k = 0; k < arguments.length; k++) {
      var n3 = __toInsertable(arguments[k]);
      if (n3) this.parentNode.insertBefore(n3, this);
    }
  };
  Node.prototype.after = function () {
    if (!this.parentNode) return;
    var next = this.nextSibling;
    for (var m = arguments.length - 1; m >= 0; m--) {
      var n4 = __toInsertable(arguments[m]);
      if (n4) this.parentNode.insertBefore(n4, next);
    }
  };
  Node.prototype.replaceChildren = function () {
    while (this.childNodes.length) this.removeChild(this.childNodes[0]);
    for (var q = 0; q < arguments.length; q++) {
      var n5 = __toInsertable(arguments[q]);
      if (n5) this.appendChild(n5);
    }
  };
  Node.prototype.contains = function (other) {
    if (!other) return false;
    var n = other;
    while (n) {
      if (n === this) return true;
      n = n.parentNode;
    }
    return false;
  };
  Object.defineProperty(Node.prototype, "isConnected", {
    get: function () {
      var n = this;
      while (n) {
        if (n.nodeType === 9) return true;
        n = n.parentNode;
      }
      return false;
    },
    configurable: true
  });
  Object.defineProperty(Node.prototype, "ownerDocument", {
    get: function () {
      if (this.nodeType === 9) return null;
      if (this._ownerDoc) return this._ownerDoc;
      var p = this.parentNode;
      while (p) {
        if (p.nodeType === 9) return p;
        p = p.parentNode;
      }
      return global.document || null;
    },
    set: function (d) {
      this._ownerDoc = d;
    },
    configurable: true
  });
  Object.defineProperty(Node.prototype, "textContent", {
    get: function () {
      if (this.nodeType === 3) return this._text || "";
      return this.childNodes.map(function (c) { return c.textContent; }).join("");
    },
    set: function (v) {
      if (this.nodeType === 3) {
        queueMutation("characterData", this, { oldValue: this._text || "" });
        this._text = String(v);
        return;
      }
      var removed = __kidsOf(this).slice();
      __SNAP_wmapSet.call(__CHILDREN, this, []);
      removed.forEach(function (c) { c.parentNode = null; });
      queueMutation("childList", this, { removedNodes: removed });
      if (v) this.appendChild(new Text(String(v)));
    }
  });
  Object.defineProperty(Node.prototype, "innerText", {
    get: function () { return this.textContent; },
    set: function (v) { this.textContent = v; }
  });

  /* ---- MutationObserver (real, firing) ---- */
  var mutationObservers = [];
  var customRegistry = {};
  var whenDefinedPromises = {};

  function MutationRecord(type, target, opts) {
    opts = opts || {};
    this.type = type;
    this.target = target;
    this.addedNodes = opts.addedNodes || [];
    this.removedNodes = opts.removedNodes || [];
    this.previousSibling = opts.previousSibling || null;
    this.nextSibling = opts.nextSibling || null;
    this.attributeName = opts.attributeName || null;
    this.attributeNamespace = null;
    this.oldValue = opts.oldValue == null ? null : String(opts.oldValue);
  }

  function _isDescendantOf(node, ancestor) {
    var n = node.parentNode;
    while (n) {
      if (n === ancestor) return true;
      n = n.parentNode;
    }
    return false;
  }

  function _observerMatches(obs, record) {
    for (var i = 0; i < obs._targets.length; i++) {
      var t = obs._targets[i];
      var node = t.node;
      var o = t.options;
      var subtree = !!o.subtree;
      var targetInScope = (record.target === node) || (subtree && _isDescendantOf(record.target, node));
      if (!targetInScope) continue;
      if (record.type === "childList" && o.childList) return true;
      if (record.type === "attributes") {
        var wantsAttrs = o.attributes || o.attributeOldValue || o.attributeFilter;
        if (wantsAttrs) {
          if (o.attributeFilter) {
            if (o.attributeFilter.indexOf(record.attributeName) >= 0) return true;
          } else {
            return true;
          }
        }
      }
      if (record.type === "characterData" && o.characterData) return true;
    }
    return false;
  }

  function _scheduleDelivery(obs) {
    if (obs._scheduled) return;
    obs._scheduled = true;
    var deliver = function () {
      obs._scheduled = false;
      if (!obs._active || obs._records.length === 0) return;
      var records = obs._records;
      obs._records = [];
      try { obs._cb(records, obs); } catch (e) {}
    };
    if (typeof global.queueMicrotask === "function") {
      global.queueMicrotask(deliver);
    } else {
      Promise.resolve().then(deliver);
    }
  }

  function __bumpLayout(node) {
    var n = node, guard = 0;
    while (n && guard++ < 10000) {
      if (n.nodeType === 9) {
        __SNAP_wmapSet.call(__LAYOUT_VERSION, n, (__SNAP_wmapGet.call(__LAYOUT_VERSION, n) || 0) + 1);
        __SNAP_wmapSet.call(__LAYOUT_CACHE, n, null);
        return;
      }
      n = n.parentNode;
    }
    if (global.document) {
      __SNAP_wmapSet.call(__LAYOUT_VERSION, global.document, (__SNAP_wmapGet.call(__LAYOUT_VERSION, global.document) || 0) + 1);
      __SNAP_wmapSet.call(__LAYOUT_CACHE, global.document, null);
    }
  }

  /* Engine Delta Recording for ANBF Streaming */
  var __engineDeltaRecording = false;
  var __engineDeltas = [];

  global.__startDeltaRecording = function () {
    __engineDeltaRecording = true;
    __engineDeltas = [];
  };

  global.__drainDeltaRecords = function () {
    __engineDeltaRecording = false;
    var list = __engineDeltas.slice();
    __engineDeltas = [];
    return JSON.stringify(list);
  };

  function queueMutation(type, target, opts) {
    try { __bumpLayout(target); } catch (e) {}
    if (__engineDeltaRecording) {
      try {
        var tid = "";
        if (target && target.getAttribute) {
          tid = target.getAttribute("id") || target.nodeName.toLowerCase();
        } else if (target) {
          tid = target.nodeName ? target.nodeName.toLowerCase() : "node";
        }
        var content = "";
        var dkind = "mutate";
        if (type === "characterData") {
          content = target.textContent || "";
          dkind = "mutate";
        } else if (type === "attributes") {
          content = (opts && opts.attributeName ? opts.attributeName : "") + "=" + (target.getAttribute ? (target.getAttribute(opts.attributeName) || "") : "");
          dkind = "mutate";
        } else if (type === "childList") {
          if (opts && opts.addedNodes && opts.addedNodes.length > 0) {
            dkind = "insert";
            content = opts.addedNodes.map(function (n) { return n.textContent || ""; }).join(" ").trim();
          } else if (opts && opts.removedNodes && opts.removedNodes.length > 0) {
            dkind = "remove";
            content = opts.removedNodes.map(function (n) { return n.textContent || ""; }).join(" ").trim();
          }
        }
        if (content || dkind !== "mutate") {
          __engineDeltas.push({
            kind: dkind,
            target_id: tid || "node",
            content: content.slice(0, 500)
          });
        }
      } catch (e) {}
    }
    if (mutationObservers.length === 0) return;
    var record = new MutationRecord(type, target, opts);
    for (var i = 0; i < mutationObservers.length; i++) {
      var obs = mutationObservers[i];
      if (!obs._active) continue;
      if (!_observerMatches(obs, record)) continue;
      obs._records.push(record);
      _scheduleDelivery(obs);
    }
  }

  function MutationObserver(callback) {
    this._cb = callback || function () {};
    this._records = [];
    this._targets = [];
    this._active = false;
    this._scheduled = false;
  }
  MutationObserver.prototype.observe = function (target, options) {
    options = options || {};
    if (!options.childList && !options.attributes && !options.characterData &&
        !options.attributeOldValue && !options.attributeFilter) {
      options.childList = true;
    }
    this._targets.push({ node: target, options: options });
    if (!this._active) {
      this._active = true;
      if (mutationObservers.indexOf(this) < 0) mutationObservers.push(this);
    }
  };
  MutationObserver.prototype.disconnect = function () {
    this._active = false;
    this._records = [];
    this._targets = [];
    var i = mutationObservers.indexOf(this);
    if (i >= 0) mutationObservers.splice(i, 1);
  };
  MutationObserver.prototype.takeRecords = function () {
    var r = this._records;
    this._records = [];
    return r;
  };
  global.MutationObserver = MutationObserver;
  global.WebKitMutationObserver = MutationObserver;
  global.__queueMutation = queueMutation;

  /* Host watch lane: a bounded mutation log for the shell's `watch` command.
     The observer is installed by the HOST, never by page scripts — page code
     cannot read this log, and this log never surfaces in the page-realm API.
     Records are compact descriptors (tag#id.class strings), not live nodes:
     stale references cannot leak out of the engine. */
  var __wrWatch = { obs: null, log: [], seq: 0, cap: 500, enabled: false };
  function __wrWatchDesc(node) {
    try {
      if (!node) return "null";
      if (node.nodeType !== 1) return String(node.nodeName || "text");
      var d = String(node.nodeName || "").toLowerCase();
      var id = node.id || (node.getAttribute && node.getAttribute("id"));
      if (id) d += "#" + id;
      var cls = node.getAttribute && node.getAttribute("class");
      if (cls && String(cls).trim()) d += "." + String(cls).trim().split(/\s+/)[0];
      return d;
    } catch (e) { return "unknown"; }
  }
  global.__wrWatchInstall = function () {
    var doc = global.document;
    var root = doc && (doc.body || doc.documentElement);
    if (!root) return JSON.stringify({ ok: false, reason: "no document to observe" });
    if (__wrWatch.obs) { try { __wrWatch.obs.disconnect(); } catch (e) {} __wrWatch.obs = null; }
    __wrWatch.log = [];
    __wrWatch.seq = 0;
    __wrWatch.enabled = true;
    var obs = new MutationObserver(function (records) {
      for (var i = 0; i < records.length; i++) {
        var r = records[i];
        var rec = { seq: ++__wrWatch.seq, type: r.type, target: __wrWatchDesc(r.target),
                    attribute: r.attributeName || null,
                    oldValue: r.oldValue == null ? null : String(r.oldValue).slice(0, 200),
                    added: [], removed: [] };
        var add = r.addedNodes || [];
        for (var j = 0; j < add.length && j < 20; j++) rec.added.push(__wrWatchDesc(add[j]));
        var rem = r.removedNodes || [];
        for (var k = 0; k < rem.length && k < 20; k++) rec.removed.push(__wrWatchDesc(rem[k]));
        __wrWatch.log.push(rec);
        if (__wrWatch.log.length > __wrWatch.cap) __wrWatch.log.shift();
      }
    });
    obs.observe(root, { childList: true, subtree: true, attributes: true,
                        attributeOldValue: true, characterData: true, characterDataOldValue: true });
    __wrWatch.obs = obs;
    return JSON.stringify({ ok: true, cap: __wrWatch.cap });
  };
  global.__wrWatchDrain = function (after, limit) {
    after = Number(after) || 0;
    limit = Math.min(Number(limit) || 50, 200);
    var out = [];
    for (var i = 0; i < __wrWatch.log.length; i++) {
      if (__wrWatch.log[i].seq > after) {
        out.push(__wrWatch.log[i]);
        if (out.length >= limit) break;
      }
    }
    return JSON.stringify({ records: out, latest_seq: __wrWatch.seq,
                            enabled: __wrWatch.enabled, retained: __wrWatch.log.length });
  };
  global.__wrWatchDisable = function () {
    if (__wrWatch.obs) { try { __wrWatch.obs.disconnect(); } catch (e) {} __wrWatch.obs = null; }
    __wrWatch.enabled = false;
    return JSON.stringify({ ok: true, retained: __wrWatch.log.length });
  };
  Object.defineProperty(Node.prototype, "firstChild", {
    get: function () { return this.childNodes[0] || null; }
  });
  Object.defineProperty(Node.prototype, "lastChild", {
    get: function () { return this.childNodes[this.childNodes.length - 1] || null; }
  });
  Object.defineProperty(Node.prototype, "nextSibling", {
    get: function () {
      if (!this.parentNode) return null;
      var s = this.parentNode.childNodes;
      return s[s.indexOf(this) + 1] || null;
    }
  });
  Object.defineProperty(Node.prototype, "children", {
    get: function () {
      return this.childNodes.filter(function (c) { return c.nodeType === 1; });
    }
  });

  function Text(value) {
    Node.call(this, 3, "#text", {}, []);
    this._text = value || "";
  }
  Text.prototype = Object.create(Node.prototype);
  Text.prototype.constructor = Text;
  /* Spec: Text.data and nodeValue are the same string; both were undefined
  (only textContent worked), which broke page code reading el.data. */
  Object.defineProperty(Text.prototype, "data", {
    get: function () { return this._text; },
    set: function (v) { this._text = String(v == null ? "" : v); },
    configurable: true
  });
  Object.defineProperty(Text.prototype, "nodeValue", {
    get: function () { return this._text; },
    set: function (v) { this._text = String(v == null ? "" : v); },
    configurable: true
  });

  function DocumentFragment() {
    Node.call(this, 11, "#document-fragment", {}, []);
  }
  DocumentFragment.prototype = Object.create(Node.prototype);
  DocumentFragment.prototype.constructor = DocumentFragment;
  DocumentFragment.prototype.querySelectorAll = function (sel) { return cssSelect(this, sel); };
  DocumentFragment.prototype.querySelector = function (sel) { return cssSelect(this, sel)[0] || null; };
  global.DocumentFragment = DocumentFragment;

  function CSSStyleDeclaration(el) {
    this._el = el;
    /* Re-parse guard: when the host (re)builds this object from the style
       attribute, property writes must not sync back (infinite loop). */
    this.__parsing = false;
  }
  function __camelToKebab(s) {
    return String(s).replace(/[A-Z]/g, function (c) { return "-" + c.toLowerCase(); });
  }
  CSSStyleDeclaration.prototype.__syncAttr = function () {
    if (this.__parsing) return;
    var out = [];
    var seen = {};
    for (var k in this) {
      if (!Object.prototype.hasOwnProperty.call(this, k)) continue;
      if (k === "_el" || k === "__parsing") continue;
      var v = this[k];
      if (v == null || v === "") continue;
      /* setProperty stores both camelCase and kebab-case forms of the same
         property; serialize each property once under its canonical name. */
      var canonical = String(k).replace(/-([a-z])/g, function (_, c) { return c.toUpperCase(); });
      if (seen[canonical]) continue;
      seen[canonical] = true;
      out.push(__camelToKebab(canonical) + ": " + v);
    }
    var s = out.join("; ");
    /* Through setAttribute (not a raw attribute write): mutation records
       fire for style changes like a real browser, and the object/attribute
       pair stays mirrored (the re-parse inside setAttribute is guarded). */
    if (s) {
      this._el.setAttribute("style", s);
    } else {
      this._el.removeAttribute("style");
    }
  };
  CSSStyleDeclaration.prototype.setProperty = function (prop, val, priority) {
    var camel = String(prop).replace(/-([a-z])/g, function (_, c) { return c.toUpperCase(); });
    this[camel] = String(val);
    this[prop] = String(val);
    this.__syncAttr();
  };
  CSSStyleDeclaration.prototype.getPropertyValue = function (prop) {
    var camel = String(prop).replace(/-([a-z])/g, function (_, c) { return c.toUpperCase(); });
    return this[camel] != null ? this[camel] : (this[prop] != null ? this[prop] : "");
  };
  CSSStyleDeclaration.prototype.removeProperty = function (prop) {
    var camel = String(prop).replace(/-([a-z])/g, function (_, c) { return c.toUpperCase(); });
    var old = this.getPropertyValue(prop);
    delete this[camel];
    delete this[prop];
    this.__syncAttr();
    return old;
  };
  /* The live style object: every property write/delete syncs back to the
     style ATTRIBUTE, because that is what the cascade (__computedStyle), the
     serializer, and the action-surface parser all read. Page JS reveals and
     hides controls through el.style.display = '...' (React/jQuery pattern);
     before this sync, the cascade never saw those writes and JS-revealed
     controls stayed invisible to checkVisibility and the action surface —
     while the serialized HTML kept claiming they were hidden. */
  var __styleProxyHandler = {
    set: function (target, prop, value) {
      if (prop === "_el" || prop === "__parsing") { target[prop] = value; return true; }
      /* L9: CSS transition — capture the old value before the write so the
         transition engine can animate from it to the new value. Only fires
         when the element has a transition shorthand covering this property. */
      var camel = String(prop).replace(/-([a-z])/g, function (_, c) { return c.toUpperCase(); });
      /* Old value: inline first, else the computed cascade value */
      var __oldValForTransition = target[camel] != null ? target[camel] : (target[prop] != null ? target[prop] : null);
      if (__oldValForTransition == null && target._el) {
        try {
          var doc0 = target._el.ownerDocument || global.document;
          var kebab0 = camel.replace(/[A-Z]/g, function (c) { return "-" + c.toLowerCase(); });
          var cs0 = __computedStyle(target._el, doc0 ? __collectStyleRules(doc0) : [], 16);
          __oldValForTransition = cs0[camel] != null ? cs0[camel] : (cs0[kebab0] != null ? cs0[kebab0] : null);
        } catch (e) {}
      }
      var __newValForTransition = (value == null || value === "") ? null : String(value);
      if (value == null || value === "") {
        /* Real browsers: assigning '' removes the declaration (un-hides). */
        delete target[camel];
        delete target[prop];
      } else {
        target[prop] = String(value);
      }
      target.__syncAttr();
      /* L9: fire the transition after the style write */
      if (__oldValForTransition !== __newValForTransition && __oldValForTransition != null && __newValForTransition != null) {
        try { __startTransition(target._el, camel, __oldValForTransition, __newValForTransition); } catch (e) {}
      }
      return true;
    },
    deleteProperty: function (target, prop) {
      delete target[prop];
      target.__syncAttr();
      return true;
    },
    get: function (target, prop) {
      /* Spec: unset CSS properties read as "" (not undefined); prototype
         methods (setProperty & co.) still resolve through the chain. */
      var v = target[prop];
      if (typeof v !== "undefined") return v;
      if (typeof prop === "string") return "";
      return v;
    }
  };
  CSSStyleDeclaration.prototype.__parseFromAttr = function (styleStr) {
    this.__parsing = true;
    try {
      /* A new style attribute REPLACES every prior declaration (spec:
         setAttribute('style','color:red') drops display:none). */
      for (var k in this) {
        if (!Object.prototype.hasOwnProperty.call(this, k)) continue;
        if (k === "_el" || k === "__parsing") continue;
        delete this[k];
      }
      var parts = String(styleStr || "").split(";");
      for (var i = 0; i < parts.length; i++) {
        var p = parts[i].trim();
        if (!p) continue;
        var col = p.indexOf(":");
        if (col > 0) this.setProperty(p.slice(0, col).trim(), p.slice(col + 1).trim());
      }
    } finally {
      this.__parsing = false;
    }
  };
  global.CSSStyleDeclaration = CSSStyleDeclaration;

  function Element(tag, attrs, kids) {
    Node.call(this, 1, tag, attrs || {}, kids || []);
    /* NamedNodeMap parity: real browsers make el.attributes ITERABLE —
       [...el.attributes] yields {name, value} Attr records, and the CF
       api.js's DOM-signature hasher iterates attributes with
       attributes[Symbol.iterator]() (the for..of desugar). A plain object
       threw "m.attributes[Symbol.iterator] is not a function" and killed
       the extraParams bundle build after the transform fix. */
    try {
      var __attrsObj = this.attributes;
      if (__attrsObj && __attrsObj[Symbol.iterator] === undefined) {
        __attrsObj[Symbol.iterator] = function () {
          var keys = [];
          for (var k in __attrsObj) {
            if (Object.prototype.hasOwnProperty.call(__attrsObj, k)) keys.push(k);
          }
          var i = 0;
          return {
            next: function () {
              if (i < keys.length) {
                var key = keys[i++];
                return { value: { name: key, value: __attrsObj[key] }, done: false };
              }
              return { value: undefined, done: true };
            }
          };
        };
      }
    } catch (eAttrIter) {}
    this.style = new Proxy(new CSSStyleDeclaration(this), __styleProxyHandler);
    if (this.attributes.style) {
      this.style.__parseFromAttr(this.attributes.style);
    }
    this.dataset = {};
    if (this.nodeName === "canvas") _attachCanvas(this);
    if (kids && kids.length) {
      for (var ki = 0; ki < kids.length; ki++) {
        var kd = kids[ki];
        if (kd && kd.nodeType === 1 && kd.nodeName && kd.nodeName.toLowerCase() === "template") {
          var srm = (kd.getAttribute && (kd.getAttribute("shadowrootmode") || kd.getAttribute("shadowroot")));
          if (srm) {
            var s = this.attachShadow({ mode: srm });
            if (kd.childNodes) {
              kd.childNodes.forEach(function (sk) { s.appendChild(sk); });
            }
          }
        }
      }
    }
    for (var k in this.attributes) {
      if (k.slice(0, 2) === "on" && typeof this.attributes[k] === "string") {
        var fn = (function (code) {
          return function (ev) {
            try {
              var f = new Function("event", code);
              return f.call(this, ev);
            } catch (e) {}
          };
        })(this.attributes[k]);
        this.addEventListener(k.slice(2), fn);
      }
    }
  }
  Element.prototype = Object.create(Node.prototype);
  Element.prototype.constructor = Element;
  Element.prototype.getAttribute = function (n) { return this.attributes[n] == null ? null : String(this.attributes[n]); };
  Element.prototype.setAttribute = function (n, v) {
    var oldVal = this.attributes[n] == null ? null : String(this.attributes[n]);
    this.attributes[n] = String(v);
    /* Topic 11: img source landing through setAttribute (data-src swaps,
       framework attribute writes) enqueues the real transport. */
    if (n === "src" && String(this.nodeName || "").toUpperCase() === "IMG"
        && typeof global.__imgEnqueue === "function") {
      global.__imgEnqueue(this);
    }
    /* id/className expose attributes directly via prototype accessors below;
       syncing here would recurse (setter -> setAttribute -> setter). */
    queueMutation("attributes", this, { attributeName: n, oldValue: oldVal });
    /* Style attribute writes re-parse into the live style object (spec), like
       real browsers: setAttribute('style', ...) and el.style.x = ... are two
       views of one state. The parse is guarded (__parsing) so the object's
       own writes cannot loop back through here. */
    if (n === "style" && this.style && typeof this.style.__parseFromAttr === "function") {
      this.style.__parseFromAttr(v);
    }
    if (typeof this.attributeChangedCallback === "function") {
      var obs = (this.constructor && this.constructor.observedAttributes) || this.observedAttributes;
      if (Array.isArray(obs) && obs.indexOf(n) >= 0) {
        try { this.attributeChangedCallback(n, oldVal, String(v)); } catch (e) {}
      }
    }
  };
  Element.prototype.removeAttribute = function (n) {
    delete this.attributes[n];
    if (n === "style" && this.style && typeof this.style.__parseFromAttr === "function") {
      this.style.__parseFromAttr("");
    }
    queueMutation("attributes", this, { attributeName: n });
  };
  Element.prototype.hasAttribute = function (n) { return Object.prototype.hasOwnProperty.call(this.attributes, n); };
  /* id/className write straight onto the instance as plain properties —
     shadowing any prototype accessor — so a runtime `d.className = "item"`
     never reached the attributes table. The serializer, the CSS matcher and
     the action surface all read attributes: runtime-created controls lost
     their class (infinite-feed items serialized as bare <div>) and id-based
     targeting silently missed. Route both through setAttribute. */
  Object.defineProperty(Element.prototype, "className", {
    get: function () { return this.attributes["class"] == null ? "" : String(this.attributes["class"]); },
    set: function (v) { this.setAttribute("class", String(v)); },
    configurable: true
  });
  Object.defineProperty(Element.prototype, "id", {
    get: function () { return this.attributes["id"] == null ? "" : String(this.attributes["id"]); },
    set: function (v) { this.setAttribute("id", String(v)); },
    configurable: true
  });
  Element.prototype.getElementsByTagName = function (tag) {
    tag = String(tag).toLowerCase();
    var out = [];
    (function walk(n) {
      n.childNodes.forEach(function (c) {
        if (c.nodeType === 1) {
          if (tag === "*" || c.nodeName === tag) out.push(c);
          walk(c);
        }
      });
    })(this);
    return out;
  };
  Element.prototype.getElementsByClassName = function (cls) {
    var out = [];
    (function walk(n) {
      n.childNodes.forEach(function (c) {
        if (c.nodeType === 1) {
          var cn = (c.className || "").split(/\s+/);
          if (cn.indexOf(cls) >= 0) out.push(c);
          walk(c);
        }
      });
    })(this);
    return out;
  };
  Element.prototype.querySelectorAll = function (sel) {
    return cssSelect(this, sel);
  };
  Element.prototype.querySelector = function (sel) {
    var all = this.querySelectorAll(sel);
    return all[0] || null;
  };
  Element.prototype.matches = function (sel) {
    if (this.nodeType !== 1) return false;
    var parts = String(sel == null ? "" : sel).split(",");
    for (var i = 0; i < parts.length; i++) {
      if (parts[i].trim() && __matchesSel(this, parts[i])) return true;
    }
    return false;
  };
  Element.prototype.closest = function (sel) {
    var n = this;
    while (n) {
      if (n.nodeType === 1 && typeof n.matches === "function" && n.matches(sel)) return n;
      n = n.parentNode || null;
    }
    return null;
  };
  /* Phase 0 event-model upgrade: listener records carry capture/once/
     passive; the same fn + same capture registers exactly once (spec
     dedupe); `true` is the legacy capture shorthand. */
  Element.prototype.addEventListener = function (type, fn, opts) {
    type = String(type);
    if (typeof fn !== "function") return;
    var capture = opts === true || !!(opts && opts.capture);
    var once = !!(opts && opts.once);
    var passive = !!(opts && opts.passive);
    if (!this._listeners[type]) this._listeners[type] = [];
    var list = this._listeners[type];
    for (var i = 0; i < list.length; i++) {
      if (list[i].fn === fn && list[i].capture === capture) return;
    }
    list.push({ fn: fn, capture: capture, once: once, passive: passive });
  };
  Element.prototype.removeEventListener = function (type, fn, opts) {
    var capture = opts === true || !!(opts && opts.capture);
    var list = this._listeners[type] || [];
    this._listeners[type] = list.filter(function (x) {
      return !(x.fn === fn && x.capture === capture);
    });
  };
  Element.prototype.dispatchEvent = function (ev) {
    /* Phase 0 event-model upgrade: the real propagation model —
       capture root→target, the target phase (both listener kinds, in
       registration order), bubble target→root — with stopPropagation
       halting the walk, stopImmediatePropagation halting everything,
       passive listeners' preventDefault reverted, and once listeners
       removed before the call so re-entrant dispatch cannot re-fire them. */
    var type = ev.type || String(ev);
    if (ev.target == null) ev.target = this;
    ev.__stopped = false;
    ev.__stoppedImmediate = false;
    var path = [];
    var n = this;
    while (n) { path.push(n); n = n.parentNode; }
    var self = this;
    function runNode(node, phase) {
      ev.currentTarget = node;
      var list = (node._listeners && node._listeners[type]) ? node._listeners[type].slice() : [];
      for (var i = 0; i < list.length; i++) {
        var rec = list[i];
        /* Phase filter: capture listeners fire in capture/at-target; bubble
           listeners in bubble/at-target (the target phase runs BOTH kinds). */
        if (phase === "capture" && !rec.capture && node !== self) continue;
        if (phase === "bubble" && rec.capture && node !== self) continue;
        if (rec.once) {
          var live = node._listeners[type] || [];
          for (var j = 0; j < live.length; j++) {
            if (live[j] === rec) { live.splice(j, 1); break; }
          }
        }
        var prevPrevented = ev.defaultPrevented;
        try { rec.fn.call(node, ev); } catch (e) { __noteEventListenerError(type, e); }
        /* passive: the listener's preventDefault is a no-op (reverted). */
        if (rec.passive && ev.defaultPrevented !== prevPrevented) {
          ev.defaultPrevented = prevPrevented;
        }
        if (ev.__stoppedImmediate) return false;
      }
      if (typeof node["on" + type] === "function") {
        try { node["on" + type](ev); } catch (e) { __noteEventListenerError(type, e); }
        if (ev.__stoppedImmediate) return false;
      }
      return true;
    }
    /* Capture phase: root down to (not including) the target. */
    for (var ci = path.length - 1; ci >= 1; ci--) {
      if (!runNode(path[ci], "capture")) return !ev.defaultPrevented;
      if (ev.__stopped) return !ev.defaultPrevented;
    }
    /* Target phase: both kinds, registration order. */
    if (!runNode(self, "target")) return !ev.defaultPrevented;
    /* Bubble phase: target's parent up to root, bubble listeners only. */
    if (ev.bubbles && !ev.__stopped) {
      for (var bi = 1; bi < path.length; bi++) {
        if (!runNode(path[bi], "bubble")) return !ev.defaultPrevented;
        if (ev.__stopped) break;
      }
    }
    return !ev.defaultPrevented;
  };
  var _activePointerCaptures = {};

  Element.prototype.setPointerCapture = function (pointerId) {
    var pid = Number(pointerId);
    if (_activePointerCaptures[pid] && _activePointerCaptures[pid] !== this) {
      _activePointerCaptures[pid].releasePointerCapture(pid);
    }
    _activePointerCaptures[pid] = this;
    this._pointerCaptures = this._pointerCaptures || {};
    this._pointerCaptures[pid] = true;
    var t = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : 100.0;
    var init = { pointerId: pid, bubbles: false, cancelable: false, isTrusted: true, __trusted: __HOST_TOKEN, timeStamp: t, target: this };
    var ev = (typeof global.PointerEvent === "function")
      ? new global.PointerEvent("gotpointercapture", init)
      : new global.Event("gotpointercapture", init);
    this.dispatchEvent(ev);
  };
  Element.prototype.releasePointerCapture = function (pointerId) {
    var pid = Number(pointerId);
    if (_activePointerCaptures[pid] === this) {
      delete _activePointerCaptures[pid];
      if (this._pointerCaptures) delete this._pointerCaptures[pid];
      var t = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : 100.0;
      var init = { pointerId: pid, bubbles: false, cancelable: false, isTrusted: true, __trusted: __HOST_TOKEN, timeStamp: t, target: this };
      var ev = (typeof global.PointerEvent === "function")
        ? new global.PointerEvent("lostpointercapture", init)
        : new global.Event("lostpointercapture", init);
      this.dispatchEvent(ev);
    }
  };
  Element.prototype.hasPointerCapture = function (pointerId) {
    return _activePointerCaptures[Number(pointerId)] === this;
  };
  /* T12-D1: the trusted-click minter is CLOSURE-PRIVATE. It was a public
     prototype method (_dispatchClickSequence) and any page script could
     mint an isTrusted:true cascade by calling it with a truthy argument —
     the audit's D1 negative leg. The only public click path left on the
     prototype is Element.click(), which fires ONE untrusted click event
     (spec). The trusted lane is __nativeClickEl → the host dispatcher. */
  function __clickSequence(el, isNative) {
    var trusted = !!isNative;
    var tag = el.nodeName.toLowerCase();
    /* Disabled form controls are non-interactive: a real browser dispatches
       no click (programmatic el.click() included), fires no listeners, and
       never navigates. Before this guard, a disabled submit button produced
       a real HTTP submit and disabled buttons ran their click listeners. */
    if (__controlDisabled(el) && (tag === "input" || tag === "button" || tag === "select"
        || tag === "textarea" || tag === "option" || tag === "fieldset")) {
      return false;
    }
    if (el.nodeName === "input" && (el.attributes.type || "") === "checkbox") {
      var on = !(el.checked);
      el.checked = on;
      var chgIn = (typeof global.Event === "function")
        ? new global.Event("input", { bubbles: true, isTrusted: trusted, __trusted: (trusted ? __HOST_TOKEN : undefined) })
        : { type: "input", target: el, bubbles: true, isTrusted: trusted };
      el.dispatchEvent(chgIn);
      var chgEv = (typeof global.Event === "function")
        ? new global.Event("change", { bubbles: true, isTrusted: trusted, __trusted: (trusted ? __HOST_TOKEN : undefined) })
        : { type: "change", target: el, bubbles: true, isTrusted: trusted };
      el.dispatchEvent(chgEv);
    }
    if (el.nodeName === "input" && (el.attributes.type || "") === "radio") {
      /* Radio group exclusivity: the clicked radio becomes checked, every
         other radio with the same name in the same form (or document)
         unchecks, and input+change fire — matching a real browser. Before
         this, a radio click was a complete state no-op: the clicked radio
         never checked and forms submitted whatever was checked before. */
      el.checked = true;
      var rname = el.getAttribute("name") || "";
      if (rname) {
        var rscope = __formOf(el) || el.ownerDocument || global.document;
        var radios = (typeof rscope.querySelectorAll === "function")
          ? rscope.querySelectorAll("input")
          : [];
        for (var ri = 0; ri < radios.length; ri++) {
          var ro = radios[ri];
          if (ro !== el
              && ro.nodeName === "input"
              && (ro.getAttribute("type") || "").toLowerCase() === "radio"
              && (ro.getAttribute("name") || "") === rname) {
            ro.checked = false;
          }
        }
      }
      var rIn = (typeof global.Event === "function")
        ? new global.Event("input", { bubbles: true, isTrusted: trusted, __trusted: (trusted ? __HOST_TOKEN : undefined) })
        : { type: "input", target: el, bubbles: true, isTrusted: trusted };
      el.dispatchEvent(rIn);
      var rChg = (typeof global.Event === "function")
        ? new global.Event("change", { bubbles: true, isTrusted: trusted, __trusted: (trusted ? __HOST_TOKEN : undefined) })
        : { type: "change", target: el, bubbles: true, isTrusted: trusted };
      el.dispatchEvent(rChg);
    }
    if (el.nodeName === "option") {
      /* Clicking an option selects it in its parent select (real browsers
         treat option clicks as a selection gesture on the select). */
      var optSel = __selectOf(el);
      if (optSel) {
        optSel.__selectDeselected = false;
        el.selected = true;
        optSel.dispatchEvent(new global.Event("input", { bubbles: true, isTrusted: trusted, __trusted: (trusted ? __HOST_TOKEN : undefined) }));
        optSel.dispatchEvent(new global.Event("change", { bubbles: true, isTrusted: trusted, __trusted: (trusted ? __HOST_TOKEN : undefined) }));
      }
    }
    var rect = (typeof el.getBoundingClientRect === "function") ? el.getBoundingClientRect() : { left: 10, top: 10, width: 20, height: 20 };
    var cx = Math.round(rect.left + rect.width * (0.4 + 0.2 * Math.random()));
    var cy = Math.round(rect.top + rect.height * (0.4 + 0.2 * Math.random()));
    var t = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : 100.0;

    /* Programmatic el.click(): spec — ONLY a click event, untrusted, no
       pointer/mouse cascade. The full cascade is the native lane's. */
    if (!trusted) {
      var pInit = { clientX: cx, clientY: cy, pageX: cx, pageY: cy, screenX: cx + 50, screenY: cy + 100, button: 0, buttons: 0, detail: 1, bubbles: true, cancelable: true, timeStamp: t };
      var pEv = (typeof global.MouseEvent === "function")
        ? new global.MouseEvent("click", pInit)
        : new global.Event("click", pInit);
      var pNot = el.dispatchEvent(pEv);
      if (pNot && !pEv.defaultPrevented) {
        __runClickDefaultEl(el, pEv, false);
      }
      return pNot;
    }

    /* The native 15-type W3C cascade, in spec order. enter/leave events do
       NOT bubble (bubbles:false); over/out/down/up/click DO. */
    function mkInit(extra, bub) {
      var o = { clientX: cx, clientY: cy, pageX: cx, pageY: cy, screenX: cx + 50, screenY: cy + 100, bubbles: bub !== false, cancelable: true, __trusted: __HOST_TOKEN, timeStamp: t };
      for (var k in extra) o[k] = extra[k];
      return o;
    }
    function fire(kind, type, init) {
      var Ctor = (kind === "pointer" && typeof global.PointerEvent === "function")
        ? global.PointerEvent
        : ((kind === "mouse" && typeof global.MouseEvent === "function") ? global.MouseEvent : global.Event);
      el.dispatchEvent(new Ctor(type, init));
    }

    fire("pointer", "pointerover", mkInit({ pointerId: 1 }));
    fire("mouse", "mouseover", mkInit({}));
    fire("pointer", "pointerenter", mkInit({ pointerId: 1 }, false));
    fire("mouse", "mouseenter", mkInit({}, false));
    fire("pointer", "pointermove", mkInit({ pointerId: 1 }));
    fire("mouse", "mousemove", mkInit({}));

    /* Physiological dwell (Phase 5 anti-bot contract): trusted clicks
       carry a pre-click hesitation in their event timestamps, always.
       __stealthMode also advances the engine clock so page timers
       observe the same delay. */
    var hesitate = 35 + Math.round(Math.random() * 10);
    t += hesitate;
    if (global.__stealthMode && typeof global.__advanceClock === "function") {
      global.__advanceClock(hesitate);
    }

    fire("pointer", "pointerdown", mkInit({ pointerId: 1, button: 0, buttons: 1, pressure: 0.5 }));
    fire("mouse", "mousedown", mkInit({ button: 0, buttons: 1 }));

    /* Focus lands between mousedown and pointerup (the W3C position; a
       real browser focuses on mousedown). */
    if (tag === "input" || tag === "textarea" || tag === "select" || tag === "button" || tag === "a" || el.hasAttribute("tabindex")) {
      el.focus(true);
    }

    var dwell = 45 + Math.round(Math.random() * 20);
    t += dwell;
    if (global.__stealthMode && typeof global.__advanceClock === "function") {
      global.__advanceClock(dwell);
    }

    fire("pointer", "pointerup", mkInit({ pointerId: 1, button: 0, buttons: 0, pressure: 0 }));
    fire("mouse", "mouseup", mkInit({ button: 0, buttons: 0 }));

    var clkEv = (typeof global.MouseEvent === "function")
      ? new global.MouseEvent("click", mkInit({ button: 0, buttons: 0, detail: 1 }))
      : new global.Event("click", mkInit({ button: 0, buttons: 0, detail: 1 }));
    var notPrevented = el.dispatchEvent(clkEv);

    /* The leave tail (spec: out/over pair, leave/enter pair — non-bubbling). */
    fire("pointer", "pointerout", mkInit({ pointerId: 1 }));
    fire("mouse", "mouseout", mkInit({}));
    fire("pointer", "pointerleave", mkInit({ pointerId: 1 }, false));
    fire("mouse", "mouseleave", mkInit({}, false));
    if (notPrevented && !clkEv.defaultPrevented) {
      __runClickDefaultEl(el, clkEv, trusted);
    }
    return true;
  }
  /* The click default action: implicit form submission for submit buttons.
   Shared by the native cascade and the programmatic click() path. T12-D1:
   closure-private — the public prototype method minted trusted submit
   events on page demand. */
  function __runClickDefaultEl(el, clkEv, trusted) {
    var typ = (el.attributes.type || "").toLowerCase();
    var isSubmit = (el.nodeName === "button" && (!typ || typ === "submit")) ||
                   (el.nodeName === "input" && typ === "submit");
    if (isSubmit) {
      var form = el.parentNode;
      while (form && form.nodeName !== "form") form = form.parentNode;
      if (form) {
        var subEv = (typeof global.Event === "function")
          ? new global.Event("submit", { bubbles: true, cancelable: true, __trusted: (trusted ? __HOST_TOKEN : undefined) })
          : { type: "submit", target: form, bubbles: true, cancelable: true, isTrusted: false };
        form.dispatchEvent(subEv);
        if (!subEv.defaultPrevented && typeof form.submit === "function") {
          /* The clicked button is the submitter: its name/value pair
             joins the entry list (spec). */
          try { form.submit(el); } catch (e) {}
        }
      }
    }
  }
  Element.prototype.click = function () {
    return __clickSequence(this, false);
  };
  /* T12-D1: the trusted-click minter is CLOSURE-PRIVATE now. */
  function __nativeClickEl(el, trusted) {
    return __clickSequence(el, trusted !== false);
  }
  /* Form entry-list helpers: repeated names (same-name checkboxes, text
     inputs sharing a name) must reach the wire as repeated pairs; a JS
     object cannot repeat keys, so the second value for a name promotes it
     to an array (the host expands arrays back into pairs). */
  function __addField(fields, name, value) {
    if (!Object.prototype.hasOwnProperty.call(fields, name)) {
      fields[name] = value;
      return;
    }
    var cur = fields[name];
    if (Array.isArray(cur)) cur.push(value);
    else fields[name] = [cur, value];
  }
  /* Spec: disabled controls — directly or inside a disabled <fieldset> —
     are excluded from the entry list; the first <legend>'s contents are
     exempt. */
  function __entryDisabled(form, node) {
    var n = node;
    while (n && n !== form) {
      if (n.disabled) return true;
      if (n.nodeName === "legend") return false;
      n = n.parentNode;
    }
    return false;
  }
  /* Spec: a control is disabled if it carries the disabled attribute OR it
     lives inside a disabled <fieldset> (first <legend>'s contents are exempt).
     Used by the engine interaction lanes so fieldset-disabled descendants are
     not actuated by page JS or agent drives. */
  function __controlDisabled(node) {
    if (!node) return false;
    if (node.hasAttribute && node.hasAttribute("disabled")) return true;
    var n = node.parentNode;
    while (n && n.nodeName) {
      var nTag = (n.nodeName || "").toLowerCase();
      if (nTag === "fieldset" && n.hasAttribute && n.hasAttribute("disabled")) {
        var firstLegend = null;
        if (n.childNodes) {
          for (var li = 0; li < n.childNodes.length; li++) {
            var cn = n.childNodes[li];
            if (cn && cn.nodeName && (cn.nodeName || "").toLowerCase() === "legend") {
              firstLegend = cn; break;
            }
          }
        }
        var inLegend = false;
        if (firstLegend) {
          var cur = node;
          while (cur && cur !== n) {
            if (cur === firstLegend) { inLegend = true; break; }
            cur = cur.parentNode;
          }
        }
        if (!inLegend) return true;
      }
      if (nTag === "body" || nTag === "html" || n === n.parentNode) break;
      n = n.parentNode;
    }
    return false;
  }
  Element.prototype.submit = function (submitter) {
    if (this.nodeName !== "form") return;
    /* S20: a sandboxed realm without allow-forms gets spec behavior —
       submission refuses with a console error, no __WR_FORM_SUBMIT. */
    if (global.__wrSandbox && global.__wrSandbox.forms === false) {
      try { console.error("form submission blocked: sandbox without allow-forms"); } catch (ce) {}
      return;
    }
    var action = this.getAttribute("action") || (global.location ? global.location.href : "");
    var method = (this.getAttribute("method") || "GET").toUpperCase();
    var enctype = (this.getAttribute("enctype") || "application/x-www-form-urlencoded").toLowerCase();

    if (submitter && typeof submitter.getAttribute === "function") {
      var fm = submitter.getAttribute("formmethod");
      if (fm) method = fm.toUpperCase();
      var fa = submitter.getAttribute("formaction");
      if (fa) action = fa;
      var fe = submitter.getAttribute("formenctype");
      if (fe) enctype = fe.toLowerCase();
    }

    /* HTML spec: dialog form submission. Closes the nearest dialog
       ancestor with the submitter's value and does not submit over the wire. */
    if (method === "DIALOG") {
      var dlg = null;
      var dn = this.parentNode;
      while (dn) {
        if (dn.nodeName === "dialog") { dlg = dn; break; }
        dn = dn.parentNode;
      }
      if (!dlg && submitter) {
        dn = submitter.parentNode;
        while (dn) {
          if (dn.nodeName === "dialog") { dlg = dn; break; }
          dn = dn.parentNode;
        }
      }
      if (dlg && typeof dlg.close === "function") {
        var retVal = "";
        if (submitter) {
          var sVal = (typeof submitter.getAttribute === "function") ? submitter.getAttribute("value") : null;
          if (sVal != null) {
            retVal = sVal;
          } else if (submitter.value != null && submitter.value !== "") {
            retVal = String(submitter.value);
          }
        }
        dlg.close(retVal);
      }
      return;
    }

    var fields = {};
    var formFiles = {};
    /* Spec: disabled form controls — directly or inside a disabled
       <fieldset> — are excluded from the entry list; the first <legend>'s
       contents are exempt (checked by __entryDisabled). */
    var inputs = this.querySelectorAll("input, textarea, select, button");
    for (var i = 0; i < inputs.length; i++) {
      var inp = inputs[i];
      var name = inp.getAttribute("name");
      if (!name) continue;
      var type = (inp.getAttribute("type") || "").toLowerCase();
      var tag = (inp.nodeName || "").toLowerCase();
      /* button/reset are never entry-list creators (the submitter is the
         only button that contributes, handled below). */
      if (type === "button" || type === "reset") continue;
      /* The clicked submitter contributes its own name/value pair; other
         submit buttons do not (spec). */
      if (type === "submit" || type === "image") {
        if (submitter === inp) {
          __addField(fields, name, inp.getAttribute("value") != null ? inp.getAttribute("value") : "");
        }
        continue;
      }
      if (__entryDisabled(this, inp)) continue;
      if ((type === "checkbox" || type === "radio") && !inp.checked) continue;
      if (type === "checkbox" || type === "radio") {
        /* HTML spec: the default value of checkbox/radio is "on". */
        __addField(fields, name, inp.getAttribute("value") != null ? inp.getAttribute("value") : "on");
        continue;
      }
      if (tag === "select" && inp.getAttribute("multiple") != null) {
        /* A multiple select submits one pair per selected option; a JS
           object cannot repeat keys, so carry them as an array the host
           expands back into repeated pairs. */
        var vals = [];
        var sopts = inp.getElementsByTagName("option");
        for (var si = 0; si < sopts.length; si++) {
          if (sopts[si].getAttribute("selected") != null) vals.push(__optionValue(sopts[si]));
        }
        if (vals.length) fields[name] = vals;
        continue;
      }
      if (type === "file") {
        var fl = inp.files;
        if (fl && fl.length > 0) {
          formFiles[name] = [];
          for (var fi = 0; fi < fl.length; fi++) {
            var fObj = fl[fi];
            var fEntry = {
              name: fObj.name,
              content: fObj._content || "",
              type: fObj.type || "application/octet-stream"
            };
            if (fObj._binary) {
              /* Re-encode raw bytes as base64 so the host can rebuild the exact
                 binary payload; the plain content string is kept for logging. */
              fEntry.contentB64 = global.btoa(fObj._content || "");
            }
            formFiles[name].push(fEntry);
          }
          fields[name] = (fl[0] && fl[0].name) ? fl[0].name : "";
        }
        continue;
      }
      __addField(fields, name, inp.value != null ? inp.value : (inp.getAttribute("value") || ""));
    }
    if (method === "GET") {
      try {
        var base = (global.location && global.location.href) ? global.location.href : "about:blank";
        var u = new URL(action, base);
        /* Spec: on GET submit the serialized form data REPLACES the action
           URL's query (not appended); repeated names become repeated pairs. */
        var pairs = [];
        for (var gk in fields) {
          var gv = fields[gk];
          if (Array.isArray(gv)) {
            for (var gi = 0; gi < gv.length; gi++) pairs.push(encodeURIComponent(gk) + "=" + encodeURIComponent(gv[gi]));
          } else {
            pairs.push(encodeURIComponent(gk) + "=" + encodeURIComponent(gv));
          }
        }
        u.search = pairs.length ? "?" + pairs.join("&") : "";
        if (global.location && typeof global.location.assign === "function") {
          global.location.assign(u.href);
        } else {
          global.__WR_NAVIGATED = u.href;
        }
      } catch (e) {}
    } else {
      global.__WR_FORM_SUBMIT = {
        action: action,
        method: method,
        enctype: enctype,
        fields: fields,
        files: formFiles
      };
    }
  };
  /* form.elements — the HTMLFormControlsCollection (spec). Provides
     named access to a form's input/select/textarea/button elements.
     Reddit's proof-of-work challenge uses form.elements.namedItem('solution')
     — the crash on this property is why the challenge failed. */
  /* form.action — the resolved submit URL (spec). */
  Object.defineProperty(Element.prototype, "action", {
    get: function () {
      if (this.nodeName !== "form") return undefined;
      var raw = this.getAttribute ? (this.getAttribute("action") || "") : "";
      if (!raw) return global.location ? global.location.href : "";
      try {
        var base = global.location ? global.location.href : "about:blank";
        return new URL(raw, base).href;
      } catch (e) { return raw; }
    },
    set: function (v) {
      if (this.setAttribute) this.setAttribute("action", String(v));
    },
    configurable: true,
    enumerable: true
  });

  Object.defineProperty(Element.prototype, "elements", {
    get: function () {
      if (this.nodeName !== "form") return undefined;
      var form = this;
      var controls = [];
      var all = form.querySelectorAll ? form.querySelectorAll("input, select, textarea, button, fieldset") : [];
      for (var i = 0; i < all.length; i++) controls.push(all[i]);
      /* Named access + item() + length */
      var collection = controls;
      collection.namedItem = function (name) {
        for (var i = 0; i < controls.length; i++) {
          var el = controls[i];
          if (el.getAttribute && (el.getAttribute("name") === name || el.getAttribute("id") === name)) {
            return el;
          }
        }
        return null;
      };
      collection.item = function (i) { return controls[i] || null; };
      collection.values = function () { return controls.slice(); };
      return collection;
    },
    configurable: true,
    enumerable: true
  });

  Element.prototype.requestSubmit = function (submitter) {
    if (this.nodeName !== "form") return;
    var ev = (typeof global.SubmitEvent === "function")
      ? new global.SubmitEvent("submit", { bubbles: true, cancelable: true, isTrusted: true, __trusted: __HOST_TOKEN, submitter: submitter || null })
      : (typeof global.Event === "function")
      ? new global.Event("submit", { bubbles: true, cancelable: true, isTrusted: true, __trusted: __HOST_TOKEN })
      : { type: "submit", target: this, bubbles: true, cancelable: true, isTrusted: true };
    if (submitter) ev.submitter = submitter;
    this.dispatchEvent(ev);
    if (!ev.defaultPrevented) {
      this.submit(submitter);
    }
  };
  Element.prototype.focus = function (trusted) {
    var doc = this.ownerDocument || global.document;
    if (!doc) return;
    var prev = doc._activeElement || doc.body || doc.documentElement;
    if (prev === this) return;
    /* T12-D1: when focus() runs as part of a TRUSTED host cascade, the
       focus-family events are USER-initiated (isTrusted:true). Programmatic
       el.focus() stays untrusted (spec). */
    var trustInit = trusted ? { __trusted: __HOST_TOKEN, isTrusted: true } : {};
    if (prev && typeof prev.dispatchEvent === "function") {
      var blurEv = (typeof global.FocusEvent === "function")
        ? new global.FocusEvent("blur", Object.assign({ bubbles: false, cancelable: false, relatedTarget: this }, trustInit))
        : (typeof global.Event === "function" ? new global.Event("blur", { bubbles: false, cancelable: false }) : { type: "blur", target: prev });
      prev.dispatchEvent(blurEv);
      var outEv = (typeof global.FocusEvent === "function")
        ? new global.FocusEvent("focusout", Object.assign({ bubbles: true, cancelable: false, relatedTarget: this }, trustInit))
        : (typeof global.Event === "function" ? new global.Event("focusout", { bubbles: true, cancelable: false }) : { type: "focusout", target: prev, bubbles: true });
      prev.dispatchEvent(outEv);
    }
    doc._activeElement = this;
    /* L7: the focused text container's caret becomes the document selection,
       so window.getSelection() reports the caret the editor model expects. */
    __syncDocumentSelection(this);
    var inEv = (typeof global.FocusEvent === "function")
      ? new global.FocusEvent("focusin", Object.assign({ bubbles: true, cancelable: false, relatedTarget: prev }, trustInit))
      : (typeof global.Event === "function" ? new global.Event("focusin", { bubbles: true, cancelable: false }) : { type: "focusin", target: this, bubbles: true });
    this.dispatchEvent(inEv);
    var focusEv = (typeof global.FocusEvent === "function")
      ? new global.FocusEvent("focus", Object.assign({ bubbles: false, cancelable: false, relatedTarget: prev }, trustInit))
      : (typeof global.Event === "function" ? new global.Event("focus", { bubbles: false, cancelable: false }) : { type: "focus", target: this });
    this.dispatchEvent(focusEv);
  };
  Element.prototype.blur = function () {
    var doc = this.ownerDocument || global.document;
    if (!doc || doc._activeElement !== this) return;
    var next = doc.body || doc.documentElement || null;
    var blurEv = (typeof global.FocusEvent === "function")
      ? new global.FocusEvent("blur", { bubbles: false, cancelable: false, relatedTarget: next })
      : (typeof global.Event === "function" ? new global.Event("blur", { bubbles: false, cancelable: false }) : { type: "blur", target: this });
    this.dispatchEvent(blurEv);
    var outEv = (typeof global.FocusEvent === "function")
      ? new global.FocusEvent("focusout", { bubbles: true, cancelable: false, relatedTarget: next })
      : (typeof global.Event === "function" ? new global.Event("focusout", { bubbles: true, cancelable: false }) : { type: "focusout", target: this, bubbles: true });
    this.dispatchEvent(outEv);
    doc._activeElement = next;
  };
  /* L7: text-field selection model (spec HTMLInputElement/HTMLTextAreaElement
     surface, scoped to text inputs + textareas). Caret defaults to end of
     value when never explicitly set; setSelectionRange clamps and throws
     IndexSizeError for start > end (spec). selectionchange fires on the
     document (see __notifySelectionChange). */
  Object.defineProperty(Element.prototype, "selectionStart", {
    get: function () {
      if (!__isTextEditable(this)) return null;
      return this._selStart != null ? this._selStart : String(this.value || "").length;
    }
  });
  Object.defineProperty(Element.prototype, "selectionEnd", {
    get: function () {
      if (!__isTextEditable(this)) return null;
      return this._selEnd != null ? this._selEnd : String(this.value || "").length;
    }
  });
  Element.prototype.setSelectionRange = function (start, end) {
    if (!__isTextEditable(this)) {
      throw new TypeError("setSelectionRange: element is not a text input or textarea");
    }
    start = Number(start);
    end = (end === undefined) ? start : Number(end);
    if (!(start <= end)) {
      throw new RangeError("IndexSizeError: start > end in setSelectionRange");
    }
    var len = String(this.value || "").length;
    if (start < 0) start = 0;
    if (start > len) start = len;
    if (end < 0) end = 0;
    if (end > len) end = len;
    this._selStart = start;
    this._selEnd = end;
    __notifySelectionChange();
  };
  Element.prototype.select = function () {
    if (__isTextEditable(this)) {
      this._selStart = 0;
      this._selEnd = String(this.value || "").length;
      __notifySelectionChange();
      return;
    }
    if (this.isContentEditable) {
      var sel = global.getSelection();
      if (sel) {
        sel.removeAllRanges();
        sel.selectAllChildren(this);
        this._caretOffset = String(this.textContent || "").length;
      }
    }
  };
  /* Trusted Types enforcement (real, disclosed subset).
   * trustedTypes.createPolicy with allowlist + duplicate control from the
   * page CSP (trusted-types directive); require-trusted-types-for 'script'
   * gates the sinks this engine owns: global eval, Function constructor,
   * Element.innerHTML/outerHTML setters. Parser-inserted markup (including
   * on* attributes) is intentionally not gated, matching the spec. */
  function __ttConfig() {
    var c = global.__WR_TT || {};
    return {
      required: !!(c.requireScript),
      reportOnly: !!c.reportOnly,
      allowed: c.allowedNames || null,
      allowDup: c.allowDuplicates !== false
    };
  }
  function TrustedHTML(s) { this.__ttType = "TrustedHTML"; this.__value = String(s); }
  TrustedHTML.prototype.toString = function () { return this.__value; };
  function TrustedScript(s) { this.__ttType = "TrustedScript"; this.__value = String(s); }
  TrustedScript.prototype.toString = function () { return this.__value; };
  function TrustedScriptURL(s) { this.__ttType = "TrustedScriptURL"; this.__value = String(s); }
  TrustedScriptURL.prototype.toString = function () { return this.__value; };
  function __ttString(v, want) {
    if (v && v.__ttType === want) return v.__value;
    return null;
  }
  var __ttPolicies = {};
  var __ttDefaultPolicy = null;
  var __ttViolations = [];
  function __ttEnforce(sink, value, want) {
    var cfg = __ttConfig();
    if (!cfg.required) return String(value && value.__value !== undefined && value.__ttType === want ? value.__value : value);
    var s = __ttString(value, want);
    if (s !== null) return s;
    var msg = "Refused to sink string to " + sink + " because require-trusted-types-for 'script' is enforced";
    try {
      if (__ttDefaultPolicy && typeof __ttDefaultPolicy["create" + want.slice(7)] === "function") {
        var out = __ttDefaultPolicy["create" + want.slice(7)](String(value), sink);
        var back = __ttString(out, want);
        if (back !== null) return back;
      }
    } catch (e) {}
    __ttViolations.push(msg);
    if (!cfg.reportOnly) throw new TypeError(msg);
    return String(value);
  }
  global.TrustedHTML = TrustedHTML;
  global.TrustedScript = TrustedScript;
  global.TrustedScriptURL = TrustedScriptURL;
  global.trustedTypes = {
    createPolicy: function (name, rules) {
      name = String(name);
      var cfg = __ttConfig();
      if (__ttPolicies[name] && !cfg.allowDup) throw new TypeError("Policy '" + name + "' already exists");
      if (cfg.allowed && cfg.allowed.indexOf(name) < 0 && cfg.allowed.indexOf("*") < 0) {
        throw new TypeError("Policy '" + name + "' disallowed by trusted-types directive");
      }
      rules = rules || {};
      var p = {
        name: name,
        createHTML: function (s) {
          if (typeof rules.createHTML !== "function") throw new TypeError("createHTML not defined");
          return new TrustedHTML(rules.createHTML(String(s)));
        },
        createScript: function (s) {
          if (typeof rules.createScript !== "function") throw new TypeError("createScript not defined");
          return new TrustedScript(rules.createScript(String(s)));
        },
        createScriptURL: function (s) {
          if (typeof rules.createScriptURL !== "function") throw new TypeError("createScriptURL not defined");
          return new TrustedScriptURL(rules.createScriptURL(String(s)));
        }
      };
      __ttPolicies[name] = p;
      return p;
    },
    getAttributeType: function (tag, attr) {
      tag = String(tag || "").toLowerCase(); attr = String(attr || "").toLowerCase();
      if (attr === "srcdoc") return "TrustedHTML";
      if (attr === "src" && (tag === "script")) return "TrustedScriptURL";
      if (attr.slice(0, 2) === "on") return "TrustedScript";
      return null;
    },
    getPropertyType: function (tag, prop) {
      tag = String(tag || "").toLowerCase(); prop = String(prop || "");
      if (prop === "innerHTML" || prop === "outerHTML") return "TrustedHTML";
      if (tag === "script" && (prop === "text" || prop === "innerText" || prop === "textContent")) return "TrustedScript";
      if (tag === "script" && prop === "src") return "TrustedScriptURL";
      return null;
    },
    isHTML: function (v) { return !!(v && v.__ttType === "TrustedHTML"); },
    isScript: function (v) { return !!(v && v.__ttType === "TrustedScript"); },
    isScriptURL: function (v) { return !!(v && v.__ttType === "TrustedScriptURL"); },
    emptyHTML: new TrustedHTML(""),
    emptyScript: new TrustedScript(""),
    get defaultPolicy() { return __ttDefaultPolicy; },
    set defaultPolicy(p) { __ttDefaultPolicy = p || null; },
    /* Chrome's TrustedTypePolicyFactory surface (WICG Trusted Types):
       getPolicyNames() and isHTMLElement are part of the shipped API.
       The CF challenge's widget reads the policy table after creating its
       passthrough policies; a missing getPolicyNames threw inside the
       widget's VM and the attestation never fired. */
    getPolicyNames: function () {
      var names = [];
      for (var k in __ttPolicies) {
        if (Object.prototype.hasOwnProperty.call(__ttPolicies, k)) names.push(k);
      }
      return names;
    },
    isHTMLElement: function (v) { return !!(v && v.nodeType === 1); },
    __violations: __ttViolations
  };
  (function __wrapEval() {
    try {
      /* The Trusted-Types gate below is only meaningful when the document
         actually carries a `require-trusted-types-for` policy. Installing it
         unconditionally cost three things that pages read back:
           - every `eval` call became an INDIRECT eval: `eval("localVar")`
             inside a function threw ReferenceError, and an eval'd `var`
             leaked onto the global object instead of the caller's scope;
           - `global.Function` stopped being the intrinsic, so
             `(function(){}).constructor === Function` was FALSE — a realm
             integrity probe, and a false result there is exactly the shape
             of a bare `throw new TypeError` from a challenge VM;
           - the wrappers carried a `.prototype` that `eval` must not have.
         When no policy requires enforcement there is nothing to enforce, so
         the intrinsics stay untouched and direct eval keeps working. */
      var __ttCfg0 = __ttConfig();
      if (!__ttCfg0 || !__ttCfg0.required) return;
      var __origEval = global.eval;
      /* An arrow carries no `prototype` property, which is what intrinsic
         `eval` looks like. (`function eval(){}` would expose one.) */
      global.eval = (x) => {
        var cfg = __ttConfig();
        if (cfg.required && typeof x === "string") {
          x = __ttEnforce("eval", x, "TrustedScript");
        }
        return __origEval.call(global, x);
      };
      var __OrigFunction = global.Function;
      global.Function = function () {
        var cfg = __ttConfig();
        var args = Array.prototype.slice.call(arguments);
        if (cfg.required && args.length > 0) {
          var body = args[args.length - 1];
          var checked = __ttEnforce("Function", body, "TrustedScript");
          args[args.length - 1] = checked;
        }
        return __OrigFunction.apply(this, args);
      };
      global.Function.prototype = __OrigFunction.prototype;
      /* Keep the identity chain intact under the gate: a function's
         `.constructor` resolves through Function.prototype, so re-pointing it
         at the wrapper restores
         (function(){}).constructor === Function && Function.prototype.constructor === Function. */
      try {
        Object.defineProperty(__OrigFunction.prototype, "constructor", {
          value: global.Function, writable: true, enumerable: false, configurable: true
        });
      } catch (eCtor) {}
      /* Fingerprint conformance: real Chrome's eval/Function report
         [native code] via toString; the Trusted-Types wrappers above
         exposed their JS source (a live DataDome device-check probe
         axis — eval.toString() must be `function eval() { [native
         code] }`, never the wrapper body). */
      try {
        __makeNative(global.eval, "eval", 1);
        __makeNative(global.Function, "Function", 1);
      } catch (eCloak) {}
    } catch (e) {}
  })();
  Object.defineProperty(Element.prototype, "innerHTML", {
    get: function () {
      var self = this;
      return this.childNodes.map(function (c) { return serializeNode(c, self.nodeName); }).join("");
    },
    set: function (html) {
      html = __ttEnforce("Element.innerHTML", html, "TrustedHTML");
      var parsed = hydrate(parseHtmlFragment(String(html || "")));
      var removed = __kidsOf(this).slice();
      removed.forEach(function (c) { c.parentNode = null; });
      __SNAP_wmapSet.call(__CHILDREN, this, []);
      if (removed.length) queueMutation("childList", this, { removedNodes: removed });
      var self = this;
      parsed.forEach(function (c) { self.appendChild(c); });
    }
  });
  Object.defineProperty(Element.prototype, "outerHTML", {
    get: function () { return serializeNode(this); },
    set: function (html) {
      html = __ttEnforce("Element.outerHTML", html, "TrustedHTML");
      var parsed = hydrate(parseHtmlFragment(String(html || "")));
      var parent = this.parentNode;
      if (!parent) { __SNAP_wmapSet.call(__CHILDREN, this, []); return; }
      var nodes = parsed.filter(Boolean);
      if (nodes.length) parent.insertBefore(nodes[0], this);
      for (var i = 1; i < nodes.length; i++) parent.insertBefore(nodes[i], this);
      parent.removeChild(this);
    }
  });

  /* ---- insertAdjacentElement / insertAdjacentHTML / insertAdjacentText ----
     DOM spec: position ∈ beforebegin | afterbegin | beforeend | afterend.
     A real cascade source: LinkedIn's webpack style-injection IIFE calls
     head.insertAdjacentElement("beforeend", styleEl) at module top level;
     the missing method threw "not a function" and killed the whole
     A2-4UjN7 mega-module (whose exports then never registered, cascading
     into 30+ downstream module failures). */
  function _adjacentPosition(el, position) {
    var pos = String(position || "").toLowerCase().replace(/\s+/g, "");
    var parent = el.parentNode;
    var ref = null;
    var target = el;
    var ok = true;
    switch (pos) {
      case "beforebegin":
        target = parent; ref = el;
        if (!parent) ok = false;
        break;
      case "afterbegin":
        target = el; ref = el.childNodes[0] || null;
        break;
      case "beforeend":
        target = el; ref = null;
        break;
      case "afterend":
        target = parent;
        ref = null;
        if (parent) {
          var idx = parent.childNodes.indexOf(el);
          ref = (idx >= 0 && idx + 1 < parent.childNodes.length) ? parent.childNodes[idx + 1] : null;
        } else {
          ok = false;
        }
        break;
      default:
        ok = false;
    }
    return { ok: ok, target: target, ref: ref, name: pos };
  }

  Element.prototype.insertAdjacentElement = function (position, element) {
    if (!element || element.nodeType !== 1) {
      throw new TypeError("Failed to execute 'insertAdjacentElement': parameter 2 is not of type 'Element'");
    }
    var adj = _adjacentPosition(this, position);
    if (!adj.ok) {
      if (adj.name !== "beforebegin" && adj.name !== "afterend") {
        throw new TypeError("Failed to execute 'insertAdjacentElement': '" + position + "' is not a valid position");
      }
      return null;
    }
    if (adj.name === "beforeend") {
      this.appendChild(element);
    } else {
      adj.target.insertBefore(element, adj.ref);
    }
    return element;
  };

  Element.prototype.insertAdjacentHTML = function (position, html) {
    html = __ttEnforce("Element.insertAdjacentHTML", html, "TrustedHTML");
    var adj = _adjacentPosition(this, position);
    if (!adj.ok) {
      if (adj.name !== "beforebegin" && adj.name !== "afterend") {
        throw new TypeError("Failed to execute 'insertAdjacentHTML': '" + position + "' is not a valid position");
      }
      return;
    }
    var nodes = hydrate(parseHtmlFragment(String(html || ""))).filter(Boolean);
    var anchor = adj.ref || null;
    for (var i = 0; i < nodes.length; i++) {
      adj.target.insertBefore(nodes[i], anchor);
    }
  };

  Element.prototype.insertAdjacentText = function (position, text) {
    var adj = _adjacentPosition(this, position);
    if (!adj.ok) {
      if (adj.name !== "beforebegin" && adj.name !== "afterend") {
        throw new TypeError("Failed to execute 'insertAdjacentText': '" + position + "' is not a valid position");
      }
      return;
    }
    var node = new Text(String(text == null ? "" : text));
    if (adj.name === "beforeend") {
      this.appendChild(node);
    } else {
      adj.target.insertBefore(node, adj.ref);
    }
  };
  /* ---- HTMLSelectElement semantics ----
     Real select elements read and write the selected state of their <option>
     children. The old generic value getter concatenated option TEXT
     ("AlphaBeta"), typing appended to it, and submitted selects went out
     empty or wrong. Helpers first, then the properties. */
  function __selectOptionEls(el) {
    if (!el || el.nodeName !== "select" || typeof el.getElementsByTagName !== "function") return [];
    return el.getElementsByTagName("option");
  }
  function __optionValue(opt) {
    var v = opt.getAttribute("value");
    return v != null ? String(v) : String(opt.textContent == null ? "" : opt.textContent);
  }
  function __selectAttrIndex(el) {
    var opts = __selectOptionEls(el);
    for (var i = 0; i < opts.length; i++) {
      if (opts[i].getAttribute("selected") != null) return i;
    }
    return -1;
  }
  function __selectIsMultiple(el) {
    return el.getAttribute("multiple") != null;
  }
  function __selectOf(node) {
    var n = node && node.parentNode;
    while (n && n.nodeName !== "select") n = n.parentNode;
    return (n && n.nodeName === "select") ? n : null;
  }
  function __selectSetChoice(el, idx) {
    var opts = __selectOptionEls(el);
    var multiple = __selectIsMultiple(el);
    if (idx >= 0 && idx < opts.length) opts[idx].setAttribute("selected", "selected");
    if (!multiple) {
      for (var i = 0; i < opts.length; i++) {
        if (i !== idx) opts[i].removeAttribute("selected");
      }
    }
  }
  /* Agent typing into a select: pick the option whose value — then whose
     text — matches. Returns false when nothing matches, never appends text. */
  function __selectByValueOrText(el, text, trusted) {
    var opts = __selectOptionEls(el);
    var want = String(text == null ? "" : text);
    var match = -1;
    for (var i = 0; i < opts.length; i++) {
      if (__optionValue(opts[i]) === want) { match = i; break; }
    }
    if (match < 0) {
      var t = want.replace(/^\s+|\s+$/g, "").toLowerCase();
      for (var j = 0; j < opts.length; j++) {
        if (String(opts[j].textContent || "").replace(/^\s+|\s+$/g, "").toLowerCase() === t) { match = j; break; }
      }
    }
    if (match < 0) return false;
    el.__selectDeselected = false;
    __selectSetChoice(el, match);
    el.dispatchEvent(new global.Event("input", { bubbles: true, isTrusted: !!trusted, __trusted: (trusted ? __HOST_TOKEN : undefined) }));
    el.dispatchEvent(new global.Event("change", { bubbles: true, isTrusted: !!trusted, __trusted: (trusted ? __HOST_TOKEN : undefined) }));
    return true;
  }
  Object.defineProperty(Element.prototype, "value", {
    get: function () {
      if (this.nodeName === "select") {
        var opts = __selectOptionEls(this);
        var idx = __selectAttrIndex(this);
        var picked = null;
        if (idx >= 0) picked = opts[idx];
        /* Spec: the implicit first-option selection applies only to
           single selects — a multiple select with no option chosen has
           value "". */
        else if (!__selectIsMultiple(this) && !this.__selectDeselected && opts.length) picked = opts[0];
        return picked ? __optionValue(picked) : "";
      }
      if (this.nodeName === "option") {
        /* Spec: option.value is the value attribute if present — even when
           it is the empty string — else the text content. The generic
           `attr || text` path treated value="" as absent and reported the
           text instead. */
        var ov = this.attributes.value;
        if (ov !== undefined && ov !== null) return String(ov);
        return String(this.textContent == null ? "" : this.textContent);
      }
      return this.attributes.value || this.textContent || "";
    },
    set: function (v) {
      if (this.nodeName === "select") {
        var want = String(v == null ? "" : v);
        var opts = __selectOptionEls(this);
        var match = -1;
        for (var i = 0; i < opts.length; i++) {
          if (__optionValue(opts[i]) === want) { match = i; break; }
        }
        if (match < 0) this.__selectDeselected = true;
        else this.__selectDeselected = false;
        __selectSetChoice(this, match);
        return;
      }
      if (this.nodeName === "option") {
        var hasVal = this.attributes.value !== undefined && this.attributes.value !== null;
        if (hasVal) {
          this.attributes.value = String(v);
          queueMutation("attributes", this, { attributeName: "value" });
          return;
        }
        /* No value attribute: writing .value targets the text per spec. */
        this.textContent = String(v == null ? "" : v);
        return;
      }
      this.attributes.value = String(v);
      queueMutation("attributes", this, { attributeName: "value" });
    }
  });
  Object.defineProperty(Element.prototype, "selectedIndex", {
    get: function () {
      if (this.nodeName !== "select") return undefined;
      var opts = __selectOptionEls(this);
      var idx = __selectAttrIndex(this);
      if (idx >= 0) return idx;
      if (this.__selectDeselected) return -1;
      /* Spec: a multiple select has no implicit first-option selection. */
      if (__selectIsMultiple(this)) return -1;
      return opts.length ? 0 : -1;
    },
    set: function (i) {
      if (this.nodeName !== "select") return;
      var n = Math.floor(Number(i));
      var count = __selectOptionEls(this).length;
      /* Spec: setting selectedIndex out of range deselects everything
       (Chrome: 99 on a 2-option select -> selectedIndex -1, value ""). The
       old code snapped back to the first option instead. */
      if (isNaN(n) || n < 0 || n >= count) {
        this.__selectDeselected = true;
        __selectSetChoice(this, -1);
        return;
      }
      this.__selectDeselected = false;
      __selectSetChoice(this, n);
    },
    configurable: true
  });
  Object.defineProperty(Element.prototype, "options", {
    get: function () {
      if (this.nodeName !== "select") return undefined;
      var opts = __selectOptionEls(this).slice();
      opts.item = function (i) { return opts[Number(i)] || null; };
      opts.namedItem = function (n) {
        n = String(n);
        for (var i = 0; i < opts.length; i++) {
          if (opts[i].getAttribute("id") === n || opts[i].getAttribute("name") === n) return opts[i];
        }
        return null;
      };
      return opts;
    },
    configurable: true
  });
  Object.defineProperty(Element.prototype, "selectedOptions", {
    get: function () {
      if (this.nodeName !== "select") return undefined;
      var opts = __selectOptionEls(this);
      var out = [];
      if (__selectIsMultiple(this)) {
        for (var i = 0; i < opts.length; i++) {
          if (opts[i].getAttribute("selected") != null) out.push(opts[i]);
        }
      } else {
        var idx = __selectAttrIndex(this);
        if (idx >= 0) out.push(opts[idx]);
        else if (!this.__selectDeselected && opts.length) out.push(opts[0]);
      }
      out.item = function (i) { return out[Number(i)] || null; };
      return out;
    },
    configurable: true
  });
  Object.defineProperty(Element.prototype, "selected", {
    /* Option.selected: reflects/mutates the parent select's choice. Setting
       it on one option clears the others of a single-select, like a real
       browser's exclusive selection. */
    get: function () {
      if (this.nodeName !== "option") return undefined;
      var sel = __selectOf(this);
      if (sel) {
        if (this.getAttribute("selected") != null) return true;
        /* Implicit first-option selection only applies when NO option is
           explicitly chosen (HTML spec) and the select is not multiple;
           a chosen sibling wins. */
        if (__selectAttrIndex(sel) >= 0) return false;
        if (__selectIsMultiple(sel)) return false;
        var opts = __selectOptionEls(sel);
        if (!sel.__selectDeselected && opts.length && opts[0] === this) return true;
        return false;
      }
      return this.getAttribute("selected") != null;
    },
    set: function (v) {
      if (this.nodeName !== "option") return;
      var sel = __selectOf(this);
      if (v) {
        this.setAttribute("selected", "selected");
        if (sel && !__selectIsMultiple(sel)) {
          var opts = __selectOptionEls(sel);
          for (var i = 0; i < opts.length; i++) {
            if (opts[i] !== this) opts[i].removeAttribute("selected");
          }
        }
        if (sel) sel.__selectDeselected = false;
      } else {
        this.removeAttribute("selected");
        if (sel) sel.__selectDeselected = true;
      }
    },
    configurable: true
  });
  /* ---- HTMLOptionElement API ----
     Real form-driving JS reads option.text/.label/.index constantly (populating
     selects, finding a choice by label); all three were undefined. Per spec:
     text is the option's text content; label is the label attribute or the
     text; index is the option's position in its select's options list. */
  Object.defineProperty(Element.prototype, "text", {
    get: function () {
      if (this.nodeName !== "option") return undefined;
      var out = "";
      (this.childNodes || []).forEach(function (c) {
        if (c.nodeType === 3) out += String(c.data != null ? c.data : (c.textContent || ""));
      });
      return out;
    },
    set: function (v) {
      if (this.nodeName !== "option") return;
      this.textContent = String(v == null ? "" : v);
    },
    configurable: true
  });
  Object.defineProperty(Element.prototype, "label", {
    get: function () {
      if (this.nodeName !== "option") return undefined;
      var lab = this.getAttribute("label");
      if (lab != null) return String(lab);
      /* No label attribute: the label is the option's text, trimmed. */
      return String(this.text || "").replace(/^\s+|\s+$/g, "");
    },
    set: function (v) {
      if (this.nodeName !== "option") return;
      this.setAttribute("label", String(v == null ? "" : v));
    },
    configurable: true
  });
  Object.defineProperty(Element.prototype, "index", {
    get: function () {
      if (this.nodeName !== "option") return undefined;
      var sel = __selectOf(this);
      if (!sel) return 0;
      var opts = __selectOptionEls(sel);
      for (var i = 0; i < opts.length; i++) {
        if (opts[i] === this) return i;
      }
      return 0;
    },
    configurable: true
  });
  Object.defineProperty(Element.prototype, "isContentEditable", {
    get: function () {
      var n = this;
      while (n && n.nodeType === 1) {
        var ce = (n.getAttribute && n.getAttribute("contenteditable")) || "";
        if (ce !== "") return ce.toLowerCase() !== "false";
        n = n.parentNode;
      }
      return false;
    },
    configurable: true
  });
  Object.defineProperty(Element.prototype, "form", {
    get: function () {
      var n = this.parentNode;
      while (n) {
        if (n.nodeName === "form") return n;
        n = n.parentNode;
      }
      return null;
    },
    configurable: true
  });
  Object.defineProperty(Element.prototype, "checked", {
    get: function () { return this.attributes.checked != null && this.attributes.checked !== "false"; },
    set: function (v) {
      if (v) {
        this.attributes.checked = "checked";
        if (this.nodeName === "input" && (this.attributes.type || "").toLowerCase() === "radio" && this.attributes.name) {
          var rname = this.attributes.name;
          var myForm = this.form;
          var rscope = myForm || (this.ownerDocument || global.document);
          if (rscope && typeof rscope.querySelectorAll === "function") {
            var radios = rscope.querySelectorAll("input[type=radio]");
            for (var ri = 0; ri < radios.length; ri++) {
              var ro = radios[ri];
              if (ro !== this && ro.getAttribute("name") === rname && (myForm ? ro.form === myForm : !ro.form)) {
                delete ro.attributes.checked;
              }
            }
          }
        }
      } else {
        delete this.attributes.checked;
      }
      queueMutation("attributes", this, { attributeName: "checked" });
    }
  });
  /* HTML-spec disabled: presence of the attribute means disabled, whatever
     its value. Before this property existed, el.disabled was undefined, so
     the __focusables() Tab-skip guard silently passed disabled controls. */
  Object.defineProperty(Element.prototype, "disabled", {
    get: function () { return this.hasAttribute("disabled"); },
    set: function (v) {
      if (v) this.setAttribute("disabled", "disabled");
      else this.removeAttribute("disabled");
    },
    configurable: true
  });
  Object.defineProperty(Element.prototype, "src", {
    get: function () { return this.attributes.src == null ? "" : String(this.attributes.src); },
    set: function (v) {
      this.attributes.src = String(v);
      queueMutation("attributes", this, { attributeName: "src" });
      /* Topic 11: `img.src = x` is the third attribute-landing path —
         the reflected setter delegates the enqueue to the same hook (the
         sync lives in one place; this accessor never recurses because the
         enqueue reads, never writes, attributes). */
      if (String(this.nodeName || "").toUpperCase() === "IMG"
          && typeof global.__imgEnqueue === "function") {
        global.__imgEnqueue(this);
      }
    }
  });
  /* Genuine block-flow layout engine (approximate, disclosed).
   * Computes real boxes from the live DOM + parsed CSS: <style> rules and
   * inline styles cascade (tag < class < id < inline), block boxes stack
   * vertically with margins stacking additively, inline text wraps by
   * measured advance. Text uses a proportional per-character advance table
   * (system sans-serif ratios — see __CHAR_ADVANCES); replaced elements
   * default to the CSS-spec 300x150 box unless sized. Viewport width comes
   * from window.innerWidth. This is a simplified but real engine: every
   * number derives from markup + styles, never hashed. Implemented: flex
   * (row/column + gap), grid (repeat(N) columns, wrap), position
   * absolute/fixed/relative; units px, %, em, rem, pt.
   * Implemented: floats (regions + clear), sticky (top/bottom/left/right),
   * flex-wrap + justify/align distribution, bidi (direction:rtl reorder),
   * kerning-aware text metrics, smooth scroll, CSS transitions + @keyframes.
   * Disclosed limits: no Unicode bidi algorithm, no glyph shaping, no
   * animation events. Reported via __layoutInfo. */
  var __NON_RENDERED = { head:1, style:1, script:1, title:1, meta:1, link:1, template:1, noscript:0 };
  function __nonRendered(el) {
    var tag = String((el && el.nodeName) || "").toLowerCase();
    if (tag === "input") {
      var type = el.getAttribute ? el.getAttribute("type") : (el.attributes && el.attributes.type);
      if (String(type || "").toLowerCase() === "hidden") return true;
    }
    return !!__NON_RENDERED[tag];
  }
  try { global.__nonRendered = __nonRendered; } catch (e) {}
  var __BLOCK_TAGS = { address:1, article:1, aside:1, blockquote:1, body:1, br:0, canvas:0, dd:1, details:1, dialog:1, div:1, dl:1, dt:1, fieldset:1, figcaption:1, figure:1, footer:1, form:1, h1:1, h2:1, h3:1, h4:1, h5:1, h6:1, header:1, hgroup:1, hr:1, html:1, iframe:0, img:0, input:0, legend:1, li:1, main:1, nav:1, noscript:1, ol:1, option:0, output:0, p:1, pre:1, section:1, select:0, table:1, tbody:1, td:1, textarea:0, tfoot:1, th:1, thead:1, tr:1, ul:1, video:0, button:0 };
  var __REPLACED_TAGS = { img:1, iframe:1, canvas:1, video:1, input:1, select:1, textarea:1, button:1, object:1, embed:1 };
  function __parsePx(v, base, fontSize) {
    if (v == null) return null;
    var s = String(v).trim().toLowerCase();
    if (s === "" || s === "auto") return null;
    var m = s.match(/^(-?[\d.]+)(px|%|em|rem|pt)?$/);
    if (!m) return null;
    var n = parseFloat(m[1]);
    var u = m[2] || "px";
    if (u === "px") return n;
    if (u === "%") return (base == null ? null : base * n / 100);
    if (u === "em" || u === "rem") return n * (fontSize || 16);
    if (u === "pt") return n * 4 / 3;
    return null;
  }
  function __parseSides(v, base, fontSize) {
    var parts = String(v == null ? "0" : v).trim().split(/\s+/);
    function px(s) { var r = __parsePx(s, base, fontSize); return r == null ? 0 : r; }
    if (parts.length === 1) { var a = px(parts[0]); return [a, a, a, a]; }
    if (parts.length === 2) { var b = px(parts[0]), c = px(parts[1]); return [b, c, b, c]; }
    if (parts.length === 3) { var d = px(parts[0]), e = px(parts[1]), f = px(parts[2]); return [d, e, f, e]; }
    var g = px(parts[0]), h = px(parts[1]), i = px(parts[2]), j = px(parts[3]);
    return [g, h, i, j];
  }
  function __nodeText(c) {
    if (!c) return "";
    if (typeof c.data === "string") return c.data;
    if (typeof c._text === "string") return c._text;
    if (typeof c.text === "string") return c.text;
    if (typeof c.nodeValue === "string") return c.nodeValue;
    return "";
  }
  function __parseStyleDecls(text) {
    var out = {};
    String(text || "").split(";").forEach(function (d) {
      var i = d.indexOf(":");
      if (i < 0) return;
      out[d.slice(0, i).trim().toLowerCase()] = d.slice(i + 1).trim();
    });
    return out;
  }
  /* Topic 02 (Phase 2): the media-query evaluator — one source of truth
     for @media blocks and matchMedia. */
  function __mediaMatches(query) {
    if (!query) return true;
    var vw = Number(global.innerWidth) || 1280;
    var vh = Number(global.innerHeight) || 720;
    var dpr = Number(global.devicePixelRatio) || 1;
    query = String(query).toLowerCase().trim();
    if (query.indexOf("not ") === 0) return !__mediaMatches(query.slice(4));
    if (query.indexOf("only ") === 0) query = query.slice(5);
    var parts = query.split(/\s+and\s+/);
    for (var pi = 0; pi < parts.length; pi++) {
      var part = parts[pi].trim();
      if (!part) continue;
      var m = part.match(/^\(?\s*(min-width|max-width|min-height|max-height|resolution|prefers-color-scheme|prefers-reduced-motion)\s*:\s*([^)]+)\)?$/);
      if (m) {
        var feature = m[1], value = m[2].trim();
        if (feature === "min-width") { if (vw < __parsePx(value)) return false; }
        else if (feature === "max-width") { if (vw > __parsePx(value)) return false; }
        else if (feature === "min-height") { if (vh < __parsePx(value)) return false; }
        else if (feature === "max-height") { if (vh > __parsePx(value)) return false; }
        else if (feature === "resolution") { if (dpr < parseFloat(value) || 0) return false; }
        else if (feature === "prefers-color-scheme") { if (value === "dark") return false; }
        else if (feature === "prefers-reduced-motion") { if (value === "reduce") return false; }
      } else if (part === "screen" || part === "all") { /* engine IS a screen */ }
      else if (part === "print") { return false; }
    }
    return true;
  }
  function __stripPseudoElements(sel) {
    return sel.replace(/::[a-z-]+(\([^)]*\))?/g, "")
      .replace(/:(before|after|first-line|first-letter|selection|placeholder|marker|backdrop)(\([^)]*\))?/g, "");
  }
  function __collectStyleRules(doc) {
    var rules = [];
    function addRule(sel, decls) {
      sel = sel.trim();
      if (!sel || !decls) return;
      sel = __stripPseudoElements(sel);
      if (!sel) return;
      var parts = sel.split(",");
      for (var i = 0; i < parts.length; i++) {
        var one = parts[i].trim();
        if (one) rules.push({ sel: one, decls: decls });
      }
    }
    function walk(n) {
      if (!n || !n.childNodes) return;
      if (n.nodeType === 1 && n.nodeName === "style") {
        var css = "";
        n.childNodes.forEach(function (c) { if (c.nodeType === 3) css += __nodeText(c); });
        css = css.replace(/\/*[\s\S]*?\*\//g, "");
        var mediaRe = /@media\s*([^{]+)\s*\{/g;
        var match;
        while ((match = mediaRe.exec(css)) !== null) {
          var condition = match[1].trim();
          var start = match.index + match[0].length;
          var depth = 1;
          var end = start;
          while (end < css.length && depth > 0) {
            if (css[end] === "{") depth++;
            else if (css[end] === "}") depth--;
            end++;
          }
          var inner = css.slice(start, end - 1);
          if (__mediaMatches(condition)) {
            inner.split("}").forEach(function (block) {
              var i = block.indexOf("{");
              if (i < 0) return;
              var sel = block.slice(0, i).trim();
              var decls = __parseStyleDecls(block.slice(i + 1));
              addRule(sel, decls);
            });
          }
          css = css.slice(0, match.index) + " " + css.slice(end);
          mediaRe.lastIndex = 0;
        }
        css.split("}").forEach(function (block) {
          var i = block.indexOf("{");
          if (i < 0) return;
          var sel = block.slice(0, i).trim();
          var decls = __parseStyleDecls(block.slice(i + 1));
          addRule(sel, decls);
        });
      }
      n.childNodes.forEach(walk);
    }
    walk(doc);
    return rules;
  }
  /* L9: Parse @keyframes from <style> blocks. Each keyframe block
     becomes a list of { offset: N/100, props: {...} } entries.
     Stored per document in the closure-private __KEYFRAMES WeakMap. */
  function __collectKeyframes(doc) {
    var kf = {};
    function walk(n) {
      if (!n || !n.childNodes) return;
      if (n.nodeType === 1 && n.nodeName === "style") {
        var css = "";
        n.childNodes.forEach(function (c) { if (c.nodeType === 3) css += __nodeText(c); });
        css = css.replace(/\/\*[\s\S]*?\*\//g, "");
        /* Match @keyframes NAME { ... } with nested braces: the body is
           either non-brace chars or a complete { ... } group. */
        var kfRe = /@keyframes\s+([a-zA-Z_][a-zA-Z0-9_-]*)\s*\{((?:[^{}]|\{[^{}]*\})*)\}/g;
        var m;
        while ((m = kfRe.exec(css)) !== null) {
          var name = m[1];
          var body = m[2];
          var entries = [];
          var stepRe = /(?:^|[\s;])(from|to|\d+%)\s*\{([^}]*)\}/g;
          var sm;
          while ((sm = stepRe.exec(body)) !== null) {
            var offsetStr = sm[1].trim().toLowerCase();
            var offsets = [];
            if (offsetStr === "from") offsets = [0];
            else if (offsetStr === "to") offsets = [100];
            else offsets = [parseFloat(offsetStr) || 0];
            var props = {};
            sm[2].split(";").forEach(function(d) {
              var eq = d.indexOf(":");
              if (eq > 0) {
                var k = d.slice(0, eq).trim();
                var v = d.slice(eq + 1).trim();
                if (k && v) props[k] = v;
              }
            });
            offsets.forEach(function(off) { entries.push({ offset: off / 100, props: props }); });
          }
          entries.sort(function(a, b) { return a.offset - b.offset; });
          if (entries.length > 0) kf[name] = entries;
        }
      }
      n.childNodes.forEach(walk);
    }
    walk(doc);
    return kf;
  }
  /* Topic 02 (Phase 2): full selector matcher — combinators + pseudo-classes. */
  function __parseAnB(arg) {
    arg = arg.trim().toLowerCase().replace(/\s+/g, "");
    if (arg === "odd") return { a: 2, b: 1 };
    if (arg === "even") return { a: 2, b: 0 };
    if (arg === "n") return { a: 1, b: 0 };
    var m = arg.match(/^([+-]?\d*)n([+-]\d+)?$/);
    if (m) {
      var a = m[1] === "" || m[1] === "+" ? 1 : (m[1] === "-" ? -1 : parseInt(m[1]));
      var b = m[2] ? parseInt(m[2]) : 0;
      return { a: a, b: b };
    }
    var num = parseInt(arg);
    if (!isNaN(num)) return { a: 0, b: num };
    return null;
  }
  function __nthChildMatches(anb, idx) {
    if (anb.a === 0) return idx === anb.b;
    var n = (idx - anb.b) / anb.a;
    return n >= 0 && n === Math.floor(n);
  }
  function __matchesSel(el, sel) {
    sel = sel.trim().toLowerCase();
    if (!sel || sel === "*") return true;
    /* Combinators: child (>) and adjacent (+) checked BEFORE descendant
       (space) so "div > p" doesn't fall through to descendant. */
    var gtIdx = __findCombinator(sel, ">");
    if (gtIdx > 0) {
      if (!__matchesSel(el, sel.slice(gtIdx + 1).trim())) return false;
      var p = el.parentNode;
      while (p && p.nodeType === 1) {
        if (__matchesSel(p, sel.slice(0, gtIdx).trim())) return true;
        p = p.parentNode;
      }
      return false;
    }
    var plusIdx = __findCombinator(sel, "+");
    if (plusIdx > 0) {
      if (!__matchesSel(el, sel.slice(plusIdx + 1).trim())) return false;
      var sib = el.previousSibling;
      while (sib && sib.nodeType !== 1) sib = s.previousSibling;
      return !!sib && __matchesSel(sib, sel.slice(0, plusIdx).trim());
    }
    var tildeIdx = __findCombinator(sel, "~");
    if (tildeIdx > 0) {
      if (!__matchesSel(el, sel.slice(tildeIdx + 1).trim())) return false;
      var s2 = el.previousSibling;
      while (s2) {
        if (s2.nodeType === 1 && __matchesSel(s2, sel.slice(0, tildeIdx).trim())) return true;
        s2 = s2.previousSibling;
      }
      return false;
    }
    /* Descendant (space) — the LAST space outside brackets/parens. */
    var descIdx = __findCombinator(sel, " ");
    if (descIdx > 0) {
      if (!__matchesSel(el, sel.slice(descIdx + 1).trim())) return false;
      var anc = el.parentNode;
      while (anc && anc.nodeType === 1) {
        if (__matchesSel(anc, sel.slice(0, descIdx).trim())) return true;
        anc = anc.parentNode;
      }
      return false;
    }
    /* Single compound — strip pseudo-classes, check positional ones. */
    var baseSel = sel.replace(/:[a-z-]+(\([^)]*\))?/g, "").trim();
    if (!baseSel) baseSel = sel;
    var nthM = sel.match(/:nth-child\(([^)]+)\)/);
    if (nthM) {
      var anb = __parseAnB(nthM[1]);
      if (anb) {
        var idx = 1, s3 = el.previousSibling;
        while (s3) { if (s3.nodeType === 1) idx++; s3 = s3.previousSibling; }
        if (!__nthChildMatches(anb, idx)) return false;
      }
    }
    if (/:first-child/.test(sel)) {
      var fs = el.previousSibling;
      while (fs && fs.nodeType !== 1) fs = fs.previousSibling;
      if (fs) return false;
    }
    if (/:last-child/.test(sel)) {
      var ls = el.nextSibling;
      while (ls && ls.nodeType !== 1) ls = ls.nextSibling;
      if (ls) return false;
    }
    var notM = sel.match(/:not\(([^)]+)\)/);
    if (notM && __matchesSel(el, notM[1].trim())) return false;
    var tag = null, id = null;
    var m2 = baseSel.match(/^([a-z][a-z0-9]*)?(#[a-z0-9\-_]+)?((?:\.[a-z0-9\-_]+)*)(\[([a-z\-_]+)(?:=["']?([^"'\]]*)["']?)?\])?$/);
    if (!m2) {
      if (baseSel && baseSel.match(/^[a-z][a-z0-9]*$/)) return el.nodeName === baseSel;
      return false;
    }
    tag = m2[1] || null; id = m2[2] ? m2[2].slice(1) : null;
    var classes = m2[3] ? m2[3].split(".").filter(Boolean) : [];
    if (tag && el.nodeName !== tag) return false;
    if (id && el.id !== id) return false;
    var have = (" " + (el.className || "") + " ").toLowerCase();
    for (var ci = 0; ci < classes.length; ci++) {
      if (have.indexOf(" " + classes[ci] + " ") < 0) return false;
    }
    if (m2[5]) {
      if (typeof el.hasAttribute !== "function" || !el.hasAttribute(m2[5])) return false;
      if (m2[6] != null) {
        var attrVal = String(el.getAttribute(m2[5]) || "").toLowerCase();
        if (attrVal !== m2[6].toLowerCase()) return false;
      }
    }
    return true;
  }
  /* Find the LAST occurrence of a combinator char outside brackets/parens. */
  function __findCombinator(sel, ch) {
    var depth = 0;
    for (var i = sel.length - 1; i >= 0; i--) {
      var c = sel[i];
      if (c === ")" || c === "]") depth++;
      else if (c === "(" || c === "[") depth--;
      else if (c === ch && depth === 0) return i;
    }
    return -1;
  }
  function __selSpecificity(sel) {
    var id = (sel.match(/#/g) || []).length;
    var cl = (sel.match(/\./g) || []).length;
    var tag = /^[a-z]/i.test(sel.trim()) ? 1 : 0;
    return id * 100 + cl * 10 + tag;
  }
  function __normalizeProp(k) {
    var key = String(k == null ? "" : k);
    if (!key || key.indexOf("--") === 0) return key;
    if (key === "font-size") return "fontSize";
    if (key === "flex-direction") return "flexDirection";
    if (key === "justify-content") return "justifyContent";
    if (key === "align-items") return "alignItems";
    if (key === "animation-name") return "animationName";
    if (key === "animation-duration") return "animationDuration";
    if (key === "animation-timing-function") return "animationTimingFunction";
    if (key === "animation-delay") return "animationDelay";
    if (key === "animation-iteration-count") return "animationIterationCount";
    if (key === "animation-direction") return "animationDirection";
    if (key === "animation-fill-mode") return "animationFillMode";
    /* Declaration keys arrive kebab-case from every real source (stylesheet
       text, the style ATTRIBUTE, computed inline declarations); the cascade
       template is a JS-property (camelCase) table. Without this mapping the
       multi-word declarations all missed the template and were dropped:
       computed fontWeight/backgroundColor/overflowY read as undefined, and a
       stylesheet `overflow-y: auto` container was invisible to the scroll
       lane (which must know a box is scrollable). */
    if (key.indexOf("-") < 0) return key;
    return key.replace(/-([a-z0-9])/g, function (_m, c) { return c.toUpperCase(); });
  }
  function __computedStyle(el, rules, parentFont) {
    var st = {
      display: null,
      position: null,
      top: null,
      left: null,
      bottom: null,
      right: null,
      flexDirection: null,
      flexWrap: null,
      gap: null,
      width: null,
      height: null,
      margin: "0",
      padding: "0",
      fontSize: null,
      /* visibility participates in the cascade: checkVisibility() must see
         stylesheet visibility:hidden, which the old template dropped. */
      visibility: null,
      opacity: "1",
      /* Presentational / text properties participate in the cascade too. The
         template used to list only layout props, so getComputedStyle() — which
         reads this same template — returned "" for color/font/text on every
         element whose color came from a stylesheet (the common case). */
      color: null,
      backgroundColor: null,
      fontFamily: null,
      fontWeight: null,
      fontStyle: null,
      fontVariant: null,
      fontStretch: null,
      fontSizeAdjust: null,
      animation: null,
      animationName: null,
      animationDuration: null,
      animationTimingFunction: null,
      animationDelay: null,
      animationIterationCount: null,
      animationDirection: null,
      animationFillMode: null,
      transition: null,
      textAlign: null,
      textAlignLast: null,
      lineHeight: null,
      letterSpacing: null,
      wordSpacing: null,
      textIndent: null,
      textTransform: null,
      textDecoration: null,
      textShadow: null,
      whiteSpace: null,
      verticalAlign: null,
      unicodeBidi: null,
      direction: null,
      writingMode: null,
      listStyle: null,
      listStyleType: null,
      listStylePosition: null,
      listStyleImage: null,
      background: null,
      backgroundImage: null,
      backgroundRepeat: null,
      backgroundPosition: null,
      backgroundSize: null,
      backgroundClip: null,
      backgroundOrigin: null,
      backgroundAttachment: null,
      border: null,
      borderTop: null,
      borderRight: null,
      borderBottom: null,
      borderLeft: null,
      borderTopColor: null,
      borderTopStyle: null,
      borderTopWidth: null,
      borderRightColor: null,
      borderRightStyle: null,
      borderRightWidth: null,
      borderBottomColor: null,
      borderBottomStyle: null,
      borderBottomWidth: null,
      borderLeftColor: null,
      borderLeftStyle: null,
      borderLeftWidth: null,
      borderRadius: null,
      borderTopLeftRadius: null,
      borderTopRightRadius: null,
      borderBottomLeftRadius: null,
      borderBottomRightRadius: null,
      outline: null,
      outlineColor: null,
      outlineStyle: null,
      outlineWidth: null,
      outlineOffset: null,
      zIndex: null,
      overflow: null,
      overflowX: null,
      overflowY: null,
      cursor: null,
      float: null,
      clear: null,
      tableLayout: null,
      borderCollapse: null,
borderSpacing: null,
        captionSide: null,
        emptyCells: null,
        boxSizing: null
      };
    rules.forEach(function (r) {
      r.sel.split(",").forEach(function (s) {
        if (!__matchesSel(el, s)) return;
        var spec = __selSpecificity(s);
        for (var k in r.decls) {
          var prop = __normalizeProp(k);
          /* Skip unknown properties, do NOT abort the rule: an unrecognized
             declaration must not suppress the recognized ones that follow it
             in the same rule (real browsers ignore unknown declarations). */
          if (!(prop in st)) continue;
          st["__spec_" + prop] = st["__spec_" + prop] || 0;
          if (spec >= st["__spec_" + prop]) {
            st[prop] = r.decls[k];
            st["__spec_" + prop] = spec;
          }
        }
      });
    });
    var inline = __parseStyleDecls(el.attributes.style || "");
    for (var k2 in inline) {
      var prop2 = __normalizeProp(k2);
      if (prop2 in st) st[prop2] = inline[k2];
    }
    /* HTML nodes with no rendered box remain non-rendered regardless of
       author CSS. `input[type=hidden]` is likewise form data, never layout. */
    if (__nonRendered(el)) st.display = "none";
    /* overflow is a shorthand: resolve the longhands the scroll lane and page
       code read (getComputedStyle(el).overflowY), unless a longhand already
       set them. */
    if (st.overflow != null) {
      if (st.overflowX == null) st.overflowX = st.overflow;
      if (st.overflowY == null) st.overflowY = st.overflow;
    }
    var fontSize = parentFont || 16;
    if (st.fontSize != null) {
      var fs = __parsePx(st.fontSize, null, parentFont || 16);
      if (fs != null && fs > 0) fontSize = fs;
    }
    var disp = (st.display || "").toLowerCase();
    if (!disp) {
      /* UA rules (HTML spec rendering): [hidden] { display: none },
         dialog:not([open]) { display: none }, and a closed <details> hides
         everything except its summary. Author CSS that sets display explicitly
         wins over these UA rules — matching real cascade order (UA < author). */
      if (el.hasAttribute && el.hasAttribute("hidden")) {
        disp = "none";
      } else {
        var dn = el;
        while (dn) {
          if (dn.nodeName === "dialog" && !(dn.hasAttribute && dn.hasAttribute("open"))) {
            disp = "none";
            break;
          }
          if (dn.hasAttribute && dn.hasAttribute("popover") && !(dn.hasAttribute && dn.hasAttribute("open"))) {
            disp = "none";
            break;
          }
          if (dn.nodeName === "details" && !(dn.hasAttribute && dn.hasAttribute("open"))) {
            var up = el;
            var viaSummary = false;
            while (up && up !== dn) {
              if (up.nodeName === "summary") { viaSummary = true; break; }
              up = up.parentNode;
            }
            if (dn !== el && !viaSummary) disp = "none";
            break;
          }
          dn = dn.parentNode;
        }
      }
    }
    if (!disp) disp = (__BLOCK_TAGS[el.nodeName] ? "block" : "inline");
var pos = (st.position || "").toLowerCase();
      var flexDir = (st.flexDirection || "row").toLowerCase();
      /* Return the full computed property set, not just the layout subset:
         getComputedStyle() reads this same object, so color/font/text/border
         must be present or every stylesheet-set property reads as "". */
      var out = {
        display: disp,
        position: pos,
        top: st.top,
        left: st.left,
        bottom: st.bottom,
        right: st.right,
        flexDirection: flexDir,
        flexWrap: (st.flexWrap || "nowrap").toLowerCase(),
        gap: st.gap,
        width: st.width,
        height: st.height,
        margin: st.margin,
        padding: st.padding,
        fontSize: fontSize,
        visibility: st.visibility,
        opacity: st.opacity
      };
      for (var pk in st) {
        if (pk.indexOf("__spec_") === 0) continue;
        if (pk === "display" || pk === "position" || pk === "flexDirection") continue;
        if (pk in out) continue;
        out[pk] = st[pk];
      }
      return out;
  }
  /* Authentic proportional character advance ratios for standard system sans-serif (Inter / Roboto / Arial) */
  var __CHAR_ADVANCES = {
    " ": 0.28, "!": 0.28, "\"": 0.35, "#": 0.55, "$": 0.55, "%": 0.88, "&": 0.67, "'": 0.22,
    "(": 0.33, ")": 0.33, "*": 0.39, "+": 0.58, ",": 0.28, "-": 0.33, ".": 0.28, "/": 0.28,
    ":": 0.28, ";": 0.28, "<": 0.58, "=": 0.58, ">": 0.58, "?": 0.55, "@": 1.01,
    "[": 0.28, "\\": 0.28, "]": 0.28, "^": 0.47, "_": 0.55, "`": 0.33,
    "{": 0.33, "|": 0.26, "}": 0.33, "~": 0.58,
    "i": 0.22, "l": 0.22, "j": 0.22, "f": 0.28, "t": 0.28, "r": 0.33,
    "s": 0.50, "c": 0.50, "z": 0.50, "v": 0.50, "x": 0.50, "y": 0.50,
    "a": 0.55, "b": 0.55, "d": 0.55, "e": 0.55, "g": 0.55, "h": 0.55, "k": 0.50,
    "n": 0.55, "o": 0.55, "p": 0.55, "q": 0.55, "u": 0.55,
    "w": 0.72, "m": 0.83,
    "I": 0.28, "J": 0.50, "L": 0.55, "T": 0.61, "E": 0.66, "F": 0.61, "Z": 0.61,
    "A": 0.67, "B": 0.67, "C": 0.72, "D": 0.72, "G": 0.78, "H": 0.72, "K": 0.67,
    "N": 0.72, "P": 0.67, "R": 0.72, "S": 0.67, "U": 0.72, "V": 0.67, "X": 0.67,
    "Y": 0.67, "O": 0.78, "Q": 0.78,
    "M": 0.83, "W": 0.94
  };
  for (var _di = 0; _di <= 9; _di++) __CHAR_ADVANCES[String(_di)] = 0.55;

  /* L5: Kerning pairs (Helvetica-class). These pairs have narrower combined
     advance than the sum of individual advances because the letterforms
     interlock. This is the "shaping-lite" approximation: no full Unicode
     bidi or per-glyph shaping, but pair-level kerning that real fonts apply. */
  var __KERN_PAIRS = {
    "AV": -0.06, "AW": -0.06, "AY": -0.06, "Av": -0.04, "Aw": -0.04, "Ay": -0.04,
    "AT": -0.06, "AU": -0.05, "AV": -0.06,
    "Ta": -0.05, "Te": -0.05, "Ti": -0.05, "To": -0.05, "Tu": -0.05, "Ty": -0.05,
    "Tr": -0.04, "Tc": -0.04, "Ts": -0.03, "TA": -0.06, "TW": -0.06,
    "Wa": -0.05, "We": -0.04, "Wi": -0.05, "Wo": -0.05, "Wu": -0.05, "Wy": -0.05,
    "Wa": -0.05, "WO": -0.05, "WA": -0.06,
    "Ya": -0.05, "Ye": -0.04, "Yo": -0.05, "Yu": -0.05, "Yv": -0.04,
    "Va": -0.05, "Ve": -0.04, "Vi": -0.05, "Vo": -0.05, "Vu": -0.05, "Vy": -0.05,
    "VO": -0.05, "VA": -0.06,
    "fa": -0.03, "fe": -0.03, "fi": -0.03, "fo": -0.03, "fu": -0.03, "fy": -0.03,
    "fa": -0.03, "ff": -0.05, "fl": -0.03, "ft": -0.03,
    "Ly": -0.04, "Lu": -0.03, "Lo": -0.03, "La": -0.03,
    "F.": -0.08, "F,": -0.08, "F;": -0.06, "L.": -0.08, "L,": -0.08, "T.": -0.08, "T,": -0.08,
    "Y.": -0.08, "Y,": -0.08, "V.": -0.08, "V,": -0.08, "P.": -0.06, "P,": -0.06,
    "rn": -0.02, "rm": -0.02, "oo": -0.01, "ee": -0.01, "aa": -0.01, "cc": -0.01
  };

  function __advance(ch, fontSize) {
    if (Object.prototype.hasOwnProperty.call(__CHAR_ADVANCES, ch)) {
      return __CHAR_ADVANCES[ch] * fontSize;
    }
    var code = ch.charCodeAt(0);
    if (code >= 0x1100 && (code <= 0x115F || (code >= 0x2E80 && code <= 0x9FFF) || (code >= 0xAC00 && code <= 0xD7A3) || (code >= 0xF900 && code <= 0xFAFF))) return fontSize;
    return 0.55 * fontSize;
  }
  /* L5: Kerning-aware text width. Sums per-character advances, then
     subtracts kerning corrections for adjacent pairs that real fonts
     interlock (AV, To, Wa, etc.). letterSpacing (em units) is added
     per character when set. */
  function __textWidth(s, fontSize, letterSpacing) {
    var w = 0;
    var ls = (typeof letterSpacing === "number") ? letterSpacing * fontSize : 0;
    for (var i = 0; i < s.length; i++) {
      w += __advance(s[i], fontSize);
      if (i > 0) {
        var pair = s[i - 1] + s[i];
        if (Object.prototype.hasOwnProperty.call(__KERN_PAIRS, pair)) {
          w += __KERN_PAIRS[pair] * fontSize;
        }
      }
      if (ls && i < s.length - 1) w += ls;
    }
    return w;
  }
  /* Topic 03 H4' — the per-glyph position helper: the prefix-sum of
     __textWidth's EXACT loop (the same advances, the same kern i>0, the
     same letterSpacing i<len-1), so painted glyph x-positions agree with
     the layout's measured widths by construction. Property: positions.end
     === __textWidth(str, fontSize, letterSpacing) — tested. */
  function __glyphPositions(str, fontSize, letterSpacing) {
    str = String(str == null ? "" : str);
    var ls = (typeof letterSpacing === "number") ? letterSpacing * fontSize : 0;
    var pos = [];
    var acc = 0;
    for (var i = 0; i < str.length; i++) {
      pos[i] = acc;
      acc += __advance(str[i], fontSize);
      if (i > 0) {
        var pair = str[i - 1] + str[i];
        if (Object.prototype.hasOwnProperty.call(__KERN_PAIRS, pair)) {
          acc += __KERN_PAIRS[pair] * fontSize;
        }
      }
      if (ls && i < str.length - 1) acc += ls;
    }
    pos[str.length] = acc;
    return pos;
  }
  try { global.__glyphPositions = __glyphPositions; } catch (eGp) {}
  /* The property-test twin: __glyphPositions' last entry ≡ __textWidth —
     both pure helpers, no trust surface. */
  try { global.__textWidthProbe = __textWidth; } catch (eTw) {}
  function __ensureLayout(doc) {
    var vw = (typeof global.innerWidth === "number" && global.innerWidth > 0) ? global.innerWidth : 1280;
    if (__SNAP_wmapGet.call(__LAYOUT_CACHE, doc) && __SNAP_wmapGet.call(__LAYOUT_CACHE, doc).vw === vw && __SNAP_wmapGet.call(__LAYOUT_CACHE, doc).v === __SNAP_wmapGet.call(__LAYOUT_VERSION, doc)) return __SNAP_wmapGet.call(__LAYOUT_CACHE, doc);
    /* A fresh pass must not inherit __lines from a previous pass (which
       __clearBoxes now drops, but belt-and-braces for any element that
       never got cleared, e.g. non-rendered subtrees reached via a prior
       pass). */
    (function __resetLines(n) {
      if (!n) return;
      if (n.nodeType === 1 || n.nodeType === 9) {
        __SNAP_wmapSet.call(__LINES, n, null);
        (n.childNodes || []).forEach(function (c) { __resetLines(c); });
      }
    })(doc.documentElement || doc);
    var rules = __collectStyleRules(doc);
    var layout = { vw: vw, v: __SNAP_wmapGet.call(__LAYOUT_VERSION, doc) || 0, boxes: 0, engine: "block-flow+flex+grid+positioned" };
    function isBlockDisplay(cs) {
      return cs.display === "block" || cs.display === "list-item" || cs.display === "table" || cs.display === "flex" || cs.display === "grid" || cs.display === "inline-grid";
    }
    function layoutAbsolute(c, ccs, cx, cy, cw, ch) {
      var isFixed = (ccs.position === "fixed");
      var rx = isFixed ? 0 : cx;
      var ry = isFixed ? 0 : cy;
      var rw = isFixed ? vw : (cw || vw);
      var rh = isFixed ? 720 : (ch || 720);
      var w = __parsePx(ccs.width, rw, ccs.fontSize);
      var h = __parsePx(ccs.height, rh, ccs.fontSize);
      if (w == null) {
        if (__REPLACED_TAGS[c.nodeName]) w = 150;
        else {
          var tw = __textWidth(c.textContent || "", ccs.fontSize);
          w = Math.max(20, Math.min(rw, tw + 20));
        }
      }
      if (h == null) h = ccs.fontSize * 1.5;
      var xBox = rx;
      var yBox = ry;
      var left = __parsePx(ccs.left, rw, ccs.fontSize);
      var right = __parsePx(ccs.right, rw, ccs.fontSize);
      var top = __parsePx(ccs.top, rh, ccs.fontSize);
      var bottom = __parsePx(ccs.bottom, rh, ccs.fontSize);
      if (left != null) xBox = rx + left;
      else if (right != null) xBox = rx + rw - w - right;
      if (top != null) yBox = ry + top;
      else if (bottom != null) yBox = ry + rh - h - bottom;
      __SNAP_wmapSet.call(__BOX, c, { x: xBox, y: yBox, width: w, height: h });
      layout.boxes++;
      layoutChildren(c, ccs, xBox, yBox, w);
    }
    function layoutChildren(el, cs, x, y, contentW) {
      if (cs.display === "grid" || cs.display === "inline-grid") {
        var gap = __parsePx(cs.gap, contentW, cs.fontSize) || 0;
        var children = (el.childNodes || []).filter(function (c) {
          return c.nodeType === 1 && !__nonRendered(c);
        });
        var colCount = 1;
        var tmpl = cs.gridTemplateColumns || cs["grid-template-columns"] || "";
        var repMatch = tmpl.match(/repeat\((\d+)/i);
        if (repMatch) {
          colCount = Math.max(1, parseInt(repMatch[1], 10) || 1);
        } else if (tmpl.trim()) {
          var parts = tmpl.trim().split(/\s+/).filter(Boolean);
          if (parts.length > 1) colCount = parts.length;
        } else if (children.length > 1 && contentW >= 400) {
          colCount = 2;
        }
        var totalGaps = (colCount - 1) * gap;
        var colW = Math.max(20, Math.floor((contentW - totalGaps) / colCount));
        var curY = y;
        var rowH = 0;
        var colIdx = 0;

        children.forEach(function (c) {
          var ccs = __computedStyle(c, rules, cs.fontSize);
          if (ccs.display === "none") {
            __clearBoxes(c);
            layout.boxes++;
            return;
          }
          if (ccs.position === "absolute" || ccs.position === "fixed") {
            layoutAbsolute(c, ccs, x, curY, contentW, 0);
            return;
          }
          var margin = __parseSides(ccs.margin, colW, cs.fontSize);
          var padding = __parseSides(ccs.padding, colW, cs.fontSize);
          var itemX = x + colIdx * (colW + gap);
          var w = __parsePx(ccs.width, colW, cs.fontSize);
          if (w == null) w = Math.max(0, colW - margin[1] - margin[3]);
          var h = __parsePx(ccs.height, null, cs.fontSize);
          var itemContentW = Math.max(0, w - padding[1] - padding[3]);
          var r = layoutChildren(c, ccs, itemX + margin[3] + padding[3], curY + margin[0] + padding[0], itemContentW);
          var itemH = (h == null) ? Math.max(0, r.bottom - (curY + margin[0] + padding[0])) : h;
          var boxH = padding[0] + itemH + padding[2];
          __SNAP_wmapSet.call(__BOX, c, { x: itemX + margin[3], y: curY + margin[0], width: w, height: boxH });
          layout.boxes++;
          if (boxH + margin[0] + margin[2] > rowH) rowH = boxH + margin[0] + margin[2];

          colIdx++;
          if (colIdx >= colCount) {
            colIdx = 0;
            curY += rowH + gap;
            rowH = 0;
          }
        });
        if (colIdx > 0) curY += rowH;
        return { bottom: curY, maxW: contentW };
      }
      if (cs.display === "flex" || cs.display === "inline-flex") {
        var gap = __parsePx(cs.gap, contentW, cs.fontSize) || 0;
        var isCol = (cs.flexDirection === "column");
        var justify = (cs.justifyContent || "flex-start").toLowerCase();
        var align = (cs.alignItems || "stretch").toLowerCase();
        var children = (el.childNodes || []).filter(function (c) {
          return c.nodeType === 1 && !__nonRendered(c);
        });
        /* L3: Two-pass flex layout. Pass 1: measure items and collect into rows. */
        var rows = [];
        var curRow = [];
        var curMain = 0;
        var maxCross = 0;
        var availMain = contentW;
        children.forEach(function (c, idx) {
          var ccs = __computedStyle(c, rules, cs.fontSize);
          if (ccs.display === "none") {
            __clearBoxes(c);
            layout.boxes++;
            return;
          }
          if (ccs.position === "absolute" || ccs.position === "fixed") {
            layoutAbsolute(c, ccs, x, y, contentW, 0);
            return;
          }
          var margin = __parseSides(ccs.margin, contentW, ccs.fontSize);
          var padding = __parseSides(ccs.padding, contentW, ccs.fontSize);
          var w = __parsePx(ccs.width, contentW, cs.fontSize);
          var h = __parsePx(ccs.height, null, cs.fontSize);
          var mainSize, crossSize;
          if (isCol) {
            if (w == null) w = Math.max(0, contentW - margin[1] - margin[3]);
            crossSize = margin[3] + w + margin[1];
            var itemContentW = Math.max(0, w - padding[1] - padding[3]);
            var r = layoutChildren(c, ccs, 0, 0, itemContentW);
            var itemH = (h == null) ? Math.max(0, r.bottom) : h;
            var boxH = padding[0] + itemH + padding[2];
            mainSize = margin[0] + boxH + margin[2];
          } else {
            if (w == null) {
              if (__REPLACED_TAGS[c.nodeName]) {
                w = 100;
              } else {
                var tw = __textWidth(c.textContent || "", ccs.fontSize);
                w = Math.max(30, Math.min(contentW, tw + padding[1] + padding[3] + 20));
              }
            }
            mainSize = margin[3] + w + margin[1];
            var itemContentW = Math.max(0, w - padding[1] - padding[3]);
            var r = layoutChildren(c, ccs, 0, 0, itemContentW);
            var itemH = (h == null) ? Math.max(0, r.bottom) : h;
            var boxH = padding[0] + itemH + padding[2];
            crossSize = margin[0] + boxH + margin[2];
          }
          if (cs.flexWrap === "wrap" && curRow.length > 0 && curMain + mainSize > availMain) {
            rows.push({ items: curRow, mainSize: curMain, crossSize: maxCross });
            curRow = [];
            curMain = 0;
            maxCross = 0;
          }
          curRow.push({ el: c, ccs: ccs, w: w, h: h, mainSize: mainSize, crossSize: crossSize, margin: margin, padding: padding });
          curMain += mainSize + (curRow.length > 1 ? gap : 0);
          if (crossSize > maxCross) maxCross = crossSize;
        });
        if (curRow.length > 0) {
          rows.push({ items: curRow, mainSize: curMain, crossSize: maxCross });
        }
        /* L3: Pass 2 - position items with justify-content and align-items. */
        var rowY = y;
        var totalW = 0;
        rows.forEach(function (row) {
          var freeMain = availMain - row.mainSize;
          var mainOffset = 0;
          var mainGap = gap;
          if (justify === "flex-end") mainOffset = freeMain;
          else if (justify === "center") mainOffset = freeMain / 2;
          else if (justify === "space-between" && row.items.length > 1) {
            mainGap = gap + (freeMain / (row.items.length - 1));
          } else if (justify === "space-around" && row.items.length > 0) {
            mainOffset = freeMain / (row.items.length * 2);
            mainGap = gap + (freeMain / row.items.length);
          } else if (justify === "space-evenly" && row.items.length > 0) {
            mainOffset = freeMain / (row.items.length + 1);
            mainGap = gap + (freeMain / (row.items.length + 1));
          }
          var pos = isCol ? rowY : (x + mainOffset);
          var rowMaxW = 0;
          row.items.forEach(function (item, idx) {
            var c = item.el;
            var ccs = item.ccs;
            if (isCol) {
              var itemX = x;
              if (align === "flex-end") itemX = x + contentW - item.w - item.margin[1];
              else if (align === "center") itemX = x + (contentW - item.w) / 2;
              else if (align === "stretch") {
                item.w = contentW - item.margin[1] - item.margin[3];
                itemX = x + item.margin[3];
              } else {
                itemX = x + item.margin[3];
              }
              var itemY = pos + item.margin[0];
              var itemContentW = Math.max(0, item.w - item.padding[1] - item.padding[3]);
              var r = layoutChildren(c, ccs, itemX + item.padding[3], itemY + item.padding[0], itemContentW);
              var itemH = (item.h == null) ? Math.max(0, r.bottom - itemY - item.padding[0]) : item.h;
              var boxH = item.padding[0] + itemH + item.padding[2];
              __SNAP_wmapSet.call(__BOX, c, { x: itemX, y: itemY, width: item.w, height: boxH });
              layout.boxes++;
              pos += item.mainSize + (idx < row.items.length - 1 ? mainGap : 0);
              if (item.w + item.margin[1] + item.margin[3] > rowMaxW) rowMaxW = item.w + item.margin[1] + item.margin[3];
            } else {
              var itemX = pos + item.margin[3];
              var itemY = rowY;
              if (align === "flex-end") itemY = rowY + row.crossSize - item.crossSize;
              else if (align === "center") itemY = rowY + (row.crossSize - item.crossSize) / 2;
              else if (align === "stretch") {
                item.h = row.crossSize - item.margin[0] - item.margin[2] - item.padding[0] - item.padding[2];
              }
              itemY += item.margin[0];
              var itemContentW = Math.max(0, item.w - item.padding[1] - item.padding[3]);
              var r = layoutChildren(c, ccs, itemX + item.padding[3], itemY + item.padding[0], itemContentW);
              var itemH = (item.h == null) ? Math.max(0, r.bottom - itemY - item.padding[0]) : item.h;
              var boxH = item.padding[0] + itemH + item.padding[2];
              __SNAP_wmapSet.call(__BOX, c, { x: itemX, y: itemY, width: item.w, height: boxH });
              layout.boxes++;
              pos += item.mainSize + (idx < row.items.length - 1 ? mainGap : 0);
              if (pos - x > rowMaxW) rowMaxW = pos - x;
            }
          });
          if (isCol) {
            rowY = pos;
            if (rowMaxW > totalW) totalW = rowMaxW;
          } else {
            rowY += row.crossSize + gap;
            if (pos - x > totalW) totalW = pos - x;
          }
        });
        return { bottom: rowY, maxW: totalW };
      }
      /* L1: CSS floats. Track left/right float regions and shrink-wrap
         content around them. Floats are block-level elements that are shifted
         to the left or right, with inline content flowing around them. */
      var floats = [];
      function getFloatBounds(yPos) {
        var leftW = 0, rightW = 0;
        floats.forEach(function (f) {
          if (yPos >= f.y && yPos < f.y + f.h) {
            if (f.side === "left") leftW += f.w;
            else if (f.side === "right") rightW += f.w;
          }
        });
        return { leftW: leftW, rightW: rightW };
      }
      var cursor = y;
      var line = null;
      var maxW = 0;
      function flushLine() {
        if (!line) return;
        var h = 0;
        line.runs.forEach(function (r) { if (r.h > h) h = r.h; });
        if (h <= 0) h = cs.fontSize * 1.2;
        /* L4: For RTL, reposition runs from right edge of available width */
        if (line.isRTL) {
          var lineX = x + contentW - line.w;
          var currentX = lineX;
          /* For RTL, iterate through runs in reverse order so the first
             element in the DOM ends up on the right */
          var runs = line.runs.slice().reverse();
          runs.forEach(function (r) {
            var rec = { x: currentX, y: cursor, h: h, text: r.text || "" };
            var __ln9 = __SNAP_wmapGet.call(__LINES, r.el) || []; __SNAP_wmapSet.call(__LINES, r.el, __ln9); __ln9.push(rec);
            if (!__SNAP_wmapGet.call(__BOX, r.el)) {
              __SNAP_wmapSet.call(__BOX, r.el, { x: currentX, y: cursor, width: r.w, height: h });
              layout.boxes++;
            } else if (r.el !== el && r.el.nodeName !== "body" && r.el.nodeName !== "html") {
              var bx1 = Math.min(__SNAP_wmapGet.call(__BOX, r.el).x, currentX);
              var by1 = Math.min(__SNAP_wmapGet.call(__BOX, r.el).y, cursor);
              var bx2 = Math.max(__SNAP_wmapGet.call(__BOX, r.el).x + __SNAP_wmapGet.call(__BOX, r.el).width, currentX + r.w);
              var by2 = Math.max(__SNAP_wmapGet.call(__BOX, r.el).y + __SNAP_wmapGet.call(__BOX, r.el).height, cursor + h);
              __SNAP_wmapSet.call(__BOX, r.el, { x: bx1, y: by1, width: bx2 - bx1, height: by2 - by1 });
            }
            currentX += r.w;
          });
        } else {
          line.runs.forEach(function (r) {
            var rec = { x: r.x, y: cursor, h: h, text: r.text || "" };
            var __ln9 = __SNAP_wmapGet.call(__LINES, r.el) || []; __SNAP_wmapSet.call(__LINES, r.el, __ln9); __ln9.push(rec);
            if (!__SNAP_wmapGet.call(__BOX, r.el)) {
              __SNAP_wmapSet.call(__BOX, r.el, { x: r.x, y: cursor, width: r.w, height: h });
              layout.boxes++;
            } else if (r.el !== el && r.el.nodeName !== "body" && r.el.nodeName !== "html") {
              var bx1 = Math.min(__SNAP_wmapGet.call(__BOX, r.el).x, r.x);
              var by1 = Math.min(__SNAP_wmapGet.call(__BOX, r.el).y, cursor);
              var bx2 = Math.max(__SNAP_wmapGet.call(__BOX, r.el).x + __SNAP_wmapGet.call(__BOX, r.el).width, r.x + r.w);
              var by2 = Math.max(__SNAP_wmapGet.call(__BOX, r.el).y + __SNAP_wmapGet.call(__BOX, r.el).height, cursor + h);
              __SNAP_wmapSet.call(__BOX, r.el, { x: bx1, y: by1, width: bx2 - bx1, height: by2 - by1 });
            }
          });
        }
        cursor += h;
        if (line.w > maxW) maxW = line.w;
        line = null;
      }
      function pushRun(targetEl, text, fontSize, isRTL) {
        var words = String(text).split(/(\s+)/);
        words.forEach(function (word) {
          if (word === "") return;
          if (/^\s+$/.test(word)) {
            var sp = __textWidth(" ", fontSize);
            if (!line) line = { x: x, w: 0, runs: [], isRTL: isRTL };
            if (line.w + sp > contentW && line.w > 0) flushLine();
            if (!line) line = { x: x, w: 0, runs: [], isRTL: isRTL };
            line.runs.push({ el: targetEl, x: x + line.w, w: sp, h: fontSize * 1.2, text: " " });
            line.w += sp;
            return;
          }
          var ww = __textWidth(word, fontSize);
          if (!line) line = { x: x, w: 0, runs: [], isRTL: isRTL };
          if (line.w + ww > contentW && line.w > 0) flushLine();
          if (!line) line = { x: x, w: 0, runs: [], isRTL: isRTL };
          line.runs.push({ el: targetEl, x: x + line.w, w: ww, h: fontSize * 1.2, text: word });
          line.w += ww;
        });
      }
      function flowInline(targetEl, node, fontSize, inheritedRTL) {
        /* L4: Bidi support - direction:rtl reverses inline element ordering.
           direction is inherited: a child without its own direction property
           inherits the parent container's direction. */
        var nodeStyle = __computedStyle(node, rules, fontSize);
        var isRTL = (nodeStyle.direction === "rtl") || (nodeStyle.direction !== "ltr" && inheritedRTL);
        var children = (node.childNodes || []).slice();
        if (isRTL) {
          children.reverse();
        }
        children.forEach(function (c) {
          if (c.nodeType === 3) {
            /* CSS: whitespace-only text between elements collapses to no
               line box (the M8 cross-lane golden caught the parser-level
               divergence this caused — QuickJS kept the node, the layout
               gave it a 19.2px line; the Rust parser dropped it). */
            var __ws1 = __nodeText(c);
            if (!__ws1 || !/^\s+$/.test(__ws1)) pushRun(targetEl, __ws1, fontSize, isRTL);
            return;
          }
          if (c.nodeType !== 1) return;
          var ccs = __computedStyle(c, rules, fontSize);
          if (ccs.display === "none") { __clearBoxes(c); return; }
          if (ccs.position === "absolute" || ccs.position === "fixed") {
            layoutAbsolute(c, ccs, x, cursor, contentW, 0);
            return;
          }
          if (isBlockDisplay(ccs)) {
            flushLine();
            var cb = layoutBlock(c, x, cursor, contentW, fontSize);
            cursor = cb.bottom;
            if (cb.w > maxW) maxW = cb.w;
            return;
          }
          if (__REPLACED_TAGS[c.nodeName]) {
            flushLine();
            var rb = layoutReplaced(c, ccs, x, cursor, contentW);
            cursor = rb.bottom;
            if (rb.w > maxW) maxW = rb.w;
            return;
          }
          flowInline(c, c, ccs.fontSize, isRTL);
        });
      }
      (el.childNodes || []).forEach(function (c) {
        if (c.nodeType === 3) {
          var __ws2 = __nodeText(c);
          if (!__ws2 || !/^\s+$/.test(__ws2)) pushRun(el, __ws2, cs.fontSize, cs.direction === "rtl");
          return;
        }
        if (c.nodeType !== 1) return;
        var ccs = __computedStyle(c, rules, cs.fontSize);
        if (ccs.display === "none") { __clearBoxes(c); layout.boxes++; return; }
        if (ccs.position === "absolute" || ccs.position === "fixed") {
          layoutAbsolute(c, ccs, x, cursor, contentW, 0);
          return;
        }
        /* L1: Handle floated elements */
        if (ccs.float && ccs.float !== "none") {
          flushLine();
          var fb = layoutBlock(c, x, cursor, contentW, cs.fontSize);
          var floatW = fb.w;
          var floatH = fb.bottom - cursor;
          if (ccs.float === "left") {
            __SNAP_wmapGet.call(__BOX, c).x = x;
            floats.push({ y: cursor, h: floatH, w: floatW, side: "left" });
          } else if (ccs.float === "right") {
            __SNAP_wmapGet.call(__BOX, c).x = x + contentW - floatW;
            floats.push({ y: cursor, h: floatH, w: floatW, side: "right" });
          }
          cursor = fb.bottom;
          if (floatW > maxW) maxW = floatW;
          return;
        }
        /* L1: Handle clear property - push cursor below matching floats */
        if (ccs.clear && ccs.clear !== "none") {
          var clearSide = ccs.clear;
          floats.forEach(function (f) {
            if (clearSide === "both" || clearSide === f.side) {
              if (cursor < f.y + f.h) cursor = f.y + f.h;
            }
          });
        }
        if (isBlockDisplay(ccs)) {
          flushLine();
          var bounds = floats.length > 0 ? getFloatBounds(cursor) : { leftW: 0, rightW: 0 };
          var adjustedX = x + bounds.leftW;
          var adjustedW = contentW - bounds.leftW - bounds.rightW;
          var cb = layoutBlock(c, adjustedX, cursor, adjustedW, cs.fontSize);
          cursor = cb.bottom;
          if (cb.w > maxW) maxW = cb.w;
          return;
        }
        if (__REPLACED_TAGS[c.nodeName]) {
          flushLine();
          var rb = layoutReplaced(c, ccs, x, cursor, contentW);
          cursor = rb.bottom;
          if (rb.w > maxW) maxW = rb.w;
          return;
        }
        flowInline(c, c, ccs.fontSize, cs.direction === "rtl");
      });
      flushLine();
      return { bottom: cursor, maxW: maxW };
    }
    function layoutReplaced(el, cs, x, y, availW) {
      var w = __parsePx(cs.width, availW, cs.fontSize);
      var h = __parsePx(cs.height, null, cs.fontSize);
      if (w == null || h == null) {
        if (el.nodeName === "button" || (el.nodeName === "input" && (el.attributes.type || "").toLowerCase() === "submit")) {
          var label = el.textContent || el.attributes.value || "";
          if (w == null) w = Math.min(availW, __textWidth(label, cs.fontSize) + 24);
          if (h == null) h = cs.fontSize * 1.2 + 12;
        } else if (el.nodeName === "input" && (el.attributes.type || "").toLowerCase() === "checkbox") {
          if (w == null) w = 13; if (h == null) h = 13;
        } else {
          if (w == null) w = Math.min(availW, 300);
          if (h == null) h = 150;
        }
      }
      __SNAP_wmapSet.call(__BOX, el, { x: x, y: y, width: w, height: h });
      layout.boxes++;
      return { bottom: y + h, w: w };
    }
    function __clearBoxes(n) {
      if (!n || (n.nodeType !== 1 && n.nodeType !== 9)) return;
      /* null, not a zero box: a null box is skipped by the body-margin shift
         (so hidden elements report the spec's all-zero rect, not 8,8), skipped
         by hit-testing and the extent walk, and falls back to zeros in
         getBoundingClientRect/__elementContentSize/__maxScrollOffset. */
      __SNAP_wmapSet.call(__BOX, n, null);
      __SNAP_wmapSet.call(__CONTENT_EXTENT, n, null);
      __SNAP_wmapSet.call(__LINES, n, null);
      (n.childNodes || []).forEach(function (c) { if (c.nodeType === 1) __clearBoxes(c); });
    }
    function layoutBlock(el, x, y, availW, parentFont) {
      if (__nonRendered(el)) { __clearBoxes(el); return { bottom: y, w: 0 }; }
      if (el.nodeName === "body" && availW === vw) {
        availW = Math.max(0, vw - 16);
      }
      var cs = __computedStyle(el, rules, parentFont);
      /* A hidden subtree must not keep the boxes from the previous layout pass:
         a stale box is a phantom the agent can scroll to, hit-test, or drag
         onto, even though nothing renders there. */
      if (cs.display === "none") { __clearBoxes(el); return { bottom: y, w: 0 }; }
      var margin = __parseSides(cs.margin, availW, cs.fontSize);
      var padding = __parseSides(cs.padding, availW, cs.fontSize);
      var w = __parsePx(cs.width, availW, cs.fontSize);
      if (w == null) w = Math.max(0, availW - margin[1] - margin[3]);
      var bx = x + margin[3];
      var by = y + margin[0];
      var contentW = Math.max(0, w - padding[1] - padding[3]);
      var r = layoutChildren(el, cs, bx + padding[3], by + padding[0], contentW);
      var h = __parsePx(cs.height, null, cs.fontSize);
      var contentH = (h == null) ? Math.max(0, r.bottom - (by + padding[0])) : h;
      var totalH = padding[0] + contentH + padding[2];
      __SNAP_wmapSet.call(__BOX, el, { x: bx, y: by, width: w, height: totalH });
      __SNAP_wmapSet.call(__LAYOUT_FONT, el, cs.fontSize);
      if (cs.position === "relative") {
        var relLeft = __parsePx(cs.left, availW, cs.fontSize);
        var relRight = __parsePx(cs.right, availW, cs.fontSize);
        var relTop = __parsePx(cs.top, null, cs.fontSize);
        var relBottom = __parsePx(cs.bottom, null, cs.fontSize);
        if (relLeft != null) __SNAP_wmapGet.call(__BOX, el).x += relLeft;
        else if (relRight != null) __SNAP_wmapGet.call(__BOX, el).x -= relRight;
        if (relTop != null) __SNAP_wmapGet.call(__BOX, el).y += relTop;
        else if (relBottom != null) __SNAP_wmapGet.call(__BOX, el).y -= relBottom;
      } else if (cs.position === "sticky") {
        /* L2: position: sticky — element sticks within its containing block
           when scrolled past the offset threshold. Clamps between natural
           position and container bounds (approximated as viewport here). */
        var stickyTop = __parsePx(cs.top, null, cs.fontSize);
        var stickyBottom = __parsePx(cs.bottom, null, cs.fontSize);
        var stickyLeft = __parsePx(cs.left, availW, cs.fontSize);
        var stickyRight = __parsePx(cs.right, availW, cs.fontSize);
        var curScrollY = global.scrollY || 0;
        var curScrollX = global.scrollX || 0;
        var naturalY = __SNAP_wmapGet.call(__BOX, el).y;
        var naturalX = __SNAP_wmapGet.call(__BOX, el).x;
        if (stickyTop != null) {
          var targetY = curScrollY + stickyTop;
          if (naturalY < targetY) __SNAP_wmapGet.call(__BOX, el).y = targetY;
        } else if (stickyBottom != null) {
          var vh = Number(global.innerHeight) || 720;
          var targetY2 = curScrollY + vh - stickyBottom - totalH;
          if (naturalY > targetY2) __SNAP_wmapGet.call(__BOX, el).y = targetY2;
        }
        if (stickyLeft != null) {
          var targetX = curScrollX + stickyLeft;
          if (naturalX < targetX) __SNAP_wmapGet.call(__BOX, el).x = targetX;
        } else if (stickyRight != null) {
          var vwSticky = Number(global.innerWidth) || 1280;
          var targetX2 = curScrollX + vwSticky - stickyRight - __SNAP_wmapGet.call(__BOX, el).width;
          if (naturalX > targetX2) __SNAP_wmapGet.call(__BOX, el).x = targetX2;
        }
      }
      layout.boxes++;
      return { bottom: by + totalH + margin[2], w: margin[3] + w + margin[1] };
    }
    var root = doc.documentElement || doc;
    var bodyMargin = 8;
    /* L9: collect @keyframes and register animations before layout so
       animated property values are available to the layout pass. */
    try {
      var kf = __collectKeyframes(doc);
      if (Object.keys(kf).length > 0) {
        __SNAP_wmapSet.call(__KEYFRAMES, doc, kf);
        var authorRules = __collectStyleRules(doc);
        (function reg(n) {
          if (!n || n.nodeType !== 1) return;
          var cs2 = __computedStyle(n, authorRules, 16);
          __registerAnimations(doc, n, cs2);
          (n.childNodes || []).forEach(function (c) { if (c.nodeType === 1) reg(c); });
        })(root);
      }
    } catch (e) {}
    layoutBlock(root, 0, 0, vw, 16);
    /* Topic 03 M2 (H2b′): the +8px post-layout shift is REMOVED. The old
       blanket shift moved every box +8/+8 away from the CSS truth the
       layout pass computed — an 8px false-visibility band at every
       viewport edge (__fullyVisible verdicts flipped), boxes disagreeing
       with their own text lines (which were never shifted), and click
       coordinates 8px off the box the page sees. `__lines` are NOT shifted
       to match — painting CSS-wrong boxes as truth was the disclosed
       alternative and it is rejected; the boxes move to the CSS-correct
       position the pass computed. bodyMargin remains only as the default
       UA margin application inside the layout pass (the margin cascade),
       never as a post-hoc tree shift. */
    __SNAP_wmapSet.call(__LAYOUT_CACHE, doc, layout);
    /* Document scroll extent: the furthest right/bottom edge any laid-out
       box reaches (documentElement's own box never grows past the viewport
       width, so a 5000px-wide child used to be invisible to the scroll
       clamp — maxX computed as 0 even after an axis fix). Mirrors
       scrollWidth/scrollHeight semantics. */
    try {
      var __maxR = 0, __maxB = 0;
      /* Bottom-up so every box also learns its own subtree extent: that is the
         element-level scrollHeight/scrollWidth (a 640px child inside a 200px
         overflow:auto box is 640, not 200) and the clamp for its scrollTop. */
      (function __walkExtent(n) {
        if (!n) return { r: 0, b: 0 };
        var r = 0, b = 0;
        if (__SNAP_wmapGet.call(__BOX, n)) {
          r = __SNAP_wmapGet.call(__BOX, n).x + __SNAP_wmapGet.call(__BOX, n).width;
          b = __SNAP_wmapGet.call(__BOX, n).y + __SNAP_wmapGet.call(__BOX, n).height;
        }
        (n.childNodes || []).forEach(function (c) {
          if (c.nodeType !== 1) return;
          var sub = __walkExtent(c);
          if (sub.r > r) r = sub.r;
          if (sub.b > b) b = sub.b;
        });
        if (__SNAP_wmapGet.call(__BOX, n)) __SNAP_wmapSet.call(__CONTENT_EXTENT, n, { right: r, bottom: b });
        if (r > __maxR) __maxR = r;
        if (b > __maxB) __maxB = b;
        return { r: r, b: b };
      })(root);
      __SNAP_wmapSet.call(__SCROLL_EXTENT, doc, { width: __maxR, height: __maxB });
    } catch (e) {}
    try {
      doc.__layoutInfo = { engine: "block-flow+flex+grid+positioned", viewportWidth: vw, boxes: layout.boxes, textMetric: "proportional-advance+kern-pairs", replacedDefaults: "css-300x150" };
    } catch (e) {}
    /* A fresh layout pass can move IntersectionObserver targets in or out of
       the viewport (lazy feeds append content; the sentinel crosses the fold).
       Real IO re-evaluates on the next frame after a change: deliver the
       deferred notification via a microtask so callbacks run after the current
       pass, never re-entrantly while boxes are being computed. */
    if (typeof queueMicrotask === "function") {
      queueMicrotask(function () { try { _notifyIntersections(); } catch (e) {} });
    } else if (typeof Promise === "function") {
      Promise.resolve().then(function () { try { _notifyIntersections(); } catch (e) {} });
    }
    return layout;
  }
  Element.prototype.getBoundingClientRect = function () {
    var doc = this.ownerDocument || global.document;
    if (doc) __ensureLayout(doc);
    var b = __SNAP_wmapGet.call(__BOX, this) || { x: 0, y: 0, width: 0, height: 0 };
    return { x: b.x, y: b.y, top: b.y, left: b.x, bottom: b.y + b.height, right: b.x + b.width, width: b.width, height: b.height };
  };
  Object.defineProperty(Element.prototype, "offsetWidth", { get: function () { return this.getBoundingClientRect().width; } });
  Object.defineProperty(Element.prototype, "offsetHeight", { get: function () { return this.getBoundingClientRect().height; } });
  Object.defineProperty(Element.prototype, "clientWidth", { get: function () { return this.getBoundingClientRect().width; } });
  Object.defineProperty(Element.prototype, "clientHeight", { get: function () { return this.getBoundingClientRect().height; } });
  /* scrollWidth/scrollHeight: for the documentElement and body these are the full
     document scroll extents (laid-out boxes may overflow the viewport); for any
     other element they are the element's own subtree extent, which is what makes
     a nested overflow container report its hidden content instead of its box. */
  function __elementContentSize(el, axis) {
    var b = __SNAP_wmapGet.call(__BOX, el) || { width: 0, height: 0 };
    var ext = __SNAP_wmapGet.call(__CONTENT_EXTENT, el);
    if (axis === "y") return ext ? Math.max(b.height, ext.bottom - b.y) : b.height;
    return ext ? Math.max(b.width, ext.right - b.x) : b.width;
  }
  Object.defineProperty(Element.prototype, "scrollWidth", {
    get: function () {
      var doc = this.ownerDocument || global.document;
      if (doc) {
        __ensureLayout(doc);
        if ((doc.documentElement === this || doc.body === this) && __SNAP_wmapGet.call(__SCROLL_EXTENT, doc)) {
          var b = __SNAP_wmapGet.call(__BOX, this) || { width: 0 };
          return Math.max(b.width, __SNAP_wmapGet.call(__SCROLL_EXTENT, doc).width);
        }
      }
      return __elementContentSize(this, "x");
    },
    configurable: true
  });
  Object.defineProperty(Element.prototype, "scrollHeight", {
    get: function () {
      var doc = this.ownerDocument || global.document;
      if (doc) {
        __ensureLayout(doc);
        if ((doc.documentElement === this || doc.body === this) && __SNAP_wmapGet.call(__SCROLL_EXTENT, doc)) {
          var b = __SNAP_wmapGet.call(__BOX, this) || { height: 0 };
          return Math.max(b.height, __SNAP_wmapGet.call(__SCROLL_EXTENT, doc).height);
        }
      }
      return __elementContentSize(this, "y");
    },
    configurable: true
  });
  /* ---- nested scroll containers ----
     CSSOM View: an element establishes a scrolling box when its used overflow is
     auto/scroll/hidden (hidden is not user-scrollable but IS programmatically
     scrollable); overflow:visible/clip does not scroll. `overflow-y: auto` only
     reaches this lane because __normalizeProp maps the kebab declaration onto the
     camelCase cascade template. */
  function __overflowAxes(el) {
    var doc = el.ownerDocument || global.document;
    var cs = __computedStyle(el, doc ? __collectStyleRules(doc) : [], __SNAP_wmapGet.call(__LAYOUT_FONT, el) || 16);
    var ox = String(cs.overflowX || cs.overflow || "").toLowerCase();
    var oy = String(cs.overflowY || cs.overflow || "").toLowerCase();
    return { x: ox, y: oy };
  }
  function __scrollableOverflowValue(v) {
    return v === "auto" || v === "scroll" || v === "hidden" || v === "overlay";
  }
  function __isScrollContainer(el) {
    if (!el || el.nodeType !== 1) return false;
    var a = __overflowAxes(el);
    return __scrollableOverflowValue(a.y) || __scrollableOverflowValue(a.x);
  }
  function __maxScrollOffset(el, axis) {
    var b = __SNAP_wmapGet.call(__BOX, el) || { width: 0, height: 0 };
    if (axis === "y") return Math.max(0, __elementContentSize(el, "y") - b.height);
    return Math.max(0, __elementContentSize(el, "x") - b.width);
  }
  function __dispatchElementScroll(el) {
    if (typeof global.Event !== "function") return;
    try {
      el.dispatchEvent(new global.Event("scroll", { bubbles: false, isTrusted: true, __trusted: __HOST_TOKEN }));
    } catch (e) {}
  }
  /* Returns true when the offset actually moved. Non-containers stay at 0, as
     the spec requires (there is no scrolling box to move). */
  function __setElementScroll(el, left, top) {
    if (!el || el.nodeType !== 1) return false;
    var doc = el.ownerDocument || global.document;
    if (doc) __ensureLayout(doc);
    if (!__isScrollContainer(el)) {
      el.__scrollLeft = 0;
      el.__scrollTop = 0;
      return false;
    }
    var nx = Math.round(Math.max(0, Math.min(Number(left) || 0, __maxScrollOffset(el, "x"))));
    var ny = Math.round(Math.max(0, Math.min(Number(top) || 0, __maxScrollOffset(el, "y"))));
    var moved = nx !== (Number(el.__scrollLeft) || 0) || ny !== (Number(el.__scrollTop) || 0);
    el.__scrollLeft = nx;
    el.__scrollTop = ny;
    if (moved) {
      __dispatchElementScroll(el);
      try { _notifyIntersections(); } catch (e) {}
    }
    return moved;
  }
  function __isRootScrollTarget(el) {
    var doc = el.ownerDocument || global.document;
    return !!(doc && (doc.documentElement === el || doc.body === el));
  }
  Object.defineProperty(Element.prototype, "scrollTop", {
    get: function () {
      if (__isRootScrollTarget(this)) return scrollState ? scrollState.y : 0;
      return Number(this.__scrollTop) || 0;
    },
    set: function (v) {
      if (__isRootScrollTarget(this)) { _doScroll(scrollState ? scrollState.x : 0, v); return; }
      __setElementScroll(this, Number(this.__scrollLeft) || 0, v);
    },
    configurable: true
  });
  Object.defineProperty(Element.prototype, "scrollLeft", {
    get: function () {
      if (__isRootScrollTarget(this)) return scrollState ? scrollState.x : 0;
      return Number(this.__scrollLeft) || 0;
    },
    set: function (v) {
      if (__isRootScrollTarget(this)) { _doScroll(v, scrollState ? scrollState.y : 0); return; }
      __setElementScroll(this, v, Number(this.__scrollTop) || 0);
    },
    configurable: true
  });
  Element.prototype.scrollTo = function (x, y) {
    if (x && typeof x === "object") { y = x.top; x = x.left; }
    if (__isRootScrollTarget(this)) {
      _doScroll(x == null ? (scrollState ? scrollState.x : 0) : x,
                y == null ? (scrollState ? scrollState.y : 0) : y);
      return;
    }
    __setElementScroll(this,
      x == null ? (Number(this.__scrollLeft) || 0) : x,
      y == null ? (Number(this.__scrollTop) || 0) : y);
  };
  Element.prototype.scroll = Element.prototype.scrollTo;
  Element.prototype.scrollBy = function (x, y) {
    if (x && typeof x === "object") { y = x.top; x = x.left; }
    if (__isRootScrollTarget(this)) {
      _doScroll((scrollState ? scrollState.x : 0) + (Number(x) || 0),
                (scrollState ? scrollState.y : 0) + (Number(y) || 0));
      return;
    }
    __setElementScroll(this,
      (Number(this.__scrollLeft) || 0) + (Number(x) || 0),
      (Number(this.__scrollTop) || 0) + (Number(y) || 0));
  };
  /* ---- scrollIntoView family ----
     Scrolls every scrolling box between the element and the viewport, nearest
     container first, then the document. Ancestor scrolling moves the element
     relative to the viewport, so its document target is offset by the total
     container travel. An element with no rendered box (display:none, hidden
     ancestor, detached) is not a scroll target at all — the old code scrolled
     the window to (0,0) for exactly those, which put a phantom position in
     front of the agent. */
  function __scrollContainerChain(el) {
    var doc = el.ownerDocument || global.document;
    var chain = [];
    var n = el.parentNode;
    while (n && n.nodeType === 1) {
      if (doc && (n === doc.documentElement || n === doc.body)) break;
      if (__isScrollContainer(n)) chain.push(n);
      n = n.parentNode;
    }
    return chain;
  }
  function __alignOffset(mode, targetStart, targetSize, viewSize, current) {
    if (mode === "center") return targetStart - (viewSize - targetSize) / 2;
    if (mode === "end") return targetStart + targetSize - viewSize;
    if (mode === "nearest") {
      if (targetStart >= current && targetStart + targetSize <= current + viewSize) return current;
      if (targetStart < current) return targetStart;
      return targetStart + targetSize - viewSize;
    }
    return targetStart;
  }
  /* L6: Smooth scroll animation — ease-out (fast start, slow end) driven
     by the rAF frame clock (__advanceClock advances the frame pump). */
  function __smoothElementScroll(el, targetLeft, targetTop, steps) {
    steps = Math.max(3, Math.min(25, Number(steps) || 8));
    var startLeft = Number(el.__scrollLeft) || 0;
    var startTop = Number(el.__scrollTop) || 0;
    var dx = targetLeft - startLeft, dy = targetTop - startTop;
    if (dx === 0 && dy === 0) return;
    for (var i = 1; i <= steps; i++) {
      var progress = i / steps;
      /* ease-out cubic: 1 - (1-t)^3 */
      var ease = 1 - Math.pow(1 - progress, 3);
      __setElementScroll(el, startLeft + dx * ease, startTop + dy * ease);
      if (typeof global.__advanceClock === "function") global.__advanceClock(16);
    }
  }
  function __scrollIntoViewInternal(el, opts, ifNeeded) {
    var doc = el.ownerDocument || global.document;
    if (!doc || !el.isConnected) return;
    __ensureLayout(doc);
    var b = __SNAP_wmapGet.call(__BOX, el) || { x: 0, y: 0, width: 0, height: 0 };
    if (!b || (b.width <= 0 && b.height <= 0)) return;
    var cs = __computedStyle(el, __collectStyleRules(doc), __SNAP_wmapGet.call(__LAYOUT_FONT, el) || 16);
    if ((cs.display || "").toLowerCase() === "none") return;
    var block = opts.block || (ifNeeded ? "nearest" : "start");
    var inline = opts.inline || (ifNeeded ? "nearest" : "nearest");
    var smooth = String(opts.behavior || "auto").toLowerCase() === "smooth";
    var accX = 0, accY = 0;
    var chain = __scrollContainerChain(el);
    for (var i = 0; i < chain.length; i++) {
      var c = chain[i];
      var cb = __SNAP_wmapGet.call(__BOX, c);
      if (!cb) continue;
      var curTop = Number(c.__scrollTop) || 0;
      var curLeft = Number(c.__scrollLeft) || 0;
      var wantTop = __alignOffset(block, b.y - accY - cb.y, b.height, cb.height, curTop);
      var wantLeft = __alignOffset(inline, b.x - accX - cb.x, b.width, cb.width, curLeft);
      wantTop = Math.max(0, Math.min(wantTop, __maxScrollOffset(c, "y")));
      wantLeft = Math.max(0, Math.min(wantLeft, __maxScrollOffset(c, "x")));
      var dTop = wantTop - curTop;
      var dLeft = wantLeft - curLeft;
      if (dTop !== 0 || dLeft !== 0) {
        if (smooth) __smoothElementScroll(c, wantLeft, wantTop, 8);
        else __setElementScroll(c, wantLeft, wantTop);
      }
      accY += wantTop;
      accX += wantLeft;
    }
    var vh = (typeof global.innerHeight === "number" && global.innerHeight > 0) ? global.innerHeight : 720;
    var vw = (typeof global.innerWidth === "number" && global.innerWidth > 0) ? global.innerWidth : 1280;
    var curDocY = scrollState ? scrollState.y : 0;
    var curDocX = scrollState ? scrollState.x : 0;
    var targetY = b.y - accY;
    var targetX = b.x - accX;
    var wantDocY = __alignOffset(block, targetY, b.height, vh, curDocY);
    var wantDocX = __alignOffset(inline, targetX, b.width, vw, curDocX);
    var clamped = _clampScroll(wantDocX, wantDocY);
    if (Math.round(clamped[0]) === Math.round(curDocX) && Math.round(clamped[1]) === Math.round(curDocY)) return;
    if (smooth && typeof global.__scrollSmooth === "function") global.__scrollSmooth(clamped[0], clamped[1]);
    else _doScroll(clamped[0], clamped[1]);
  }
  Element.prototype.scrollIntoView = function (arg) {
    __scrollIntoViewInternal(this, (arg && typeof arg === "object") ? arg : (arg === false ? { block: "end" } : {}), false);
    return undefined;
  };
/* Fully visible = the element's on-screen rect (after every scrolling
     ancestor's clip) fits inside each container's window AND the document
     viewport. scrollIntoViewIfNeeded() is a no-op exactly then. */
  function __fullyVisible(el) {
    var doc = el.ownerDocument || global.document;
    if (!doc || !el.isConnected) return false;
    __ensureLayout(doc);
    var b = __SNAP_wmapGet.call(__BOX, el);
    if (!b || (b.width <= 0 && b.height <= 0)) return true;
    var accTop = 0, accLeft = 0;
    var chain = __scrollContainerChain(el);
    for (var i = 0; i < chain.length; i++) {
      var c = chain[i];
      var cb = __SNAP_wmapGet.call(__BOX, c);
      if (!cb) continue;
      var posTop = b.y - accTop - cb.y - (Number(c.__scrollTop) || 0);
      var posLeft = b.x - accLeft - cb.x - (Number(c.__scrollLeft) || 0);
      if (posTop < 0 || posLeft < 0 || posTop + b.height > cb.height || posLeft + b.width > cb.width) return false;
      accTop += Number(c.__scrollTop) || 0;
      accLeft += Number(c.__scrollLeft) || 0;
    }
    var vh = (typeof global.innerHeight === "number" && global.innerHeight > 0) ? global.innerHeight : 720;
    var vw = (typeof global.innerWidth === "number" && global.innerWidth > 0) ? global.innerWidth : 1280;
    var curY = scrollState ? scrollState.y : 0;
    var curX = scrollState ? scrollState.x : 0;
    var onTop = b.y - accTop, onLeft = b.x - accLeft;
    return onTop >= curY && onLeft >= curX && onTop + b.height <= curY + vh && onLeft + b.width <= curX + vw;
  }
  /* WebKit semantics: centerIfNeeded defaults to true — a not-fully-visible
     element is CENTERED; false scrolls the minimum (nearest). Either way it
     is a strict no-op when the element is already fully visible. */
  Element.prototype.scrollIntoViewIfNeeded = function (centerIfNeeded) {
    if (__fullyVisible(this)) return;
    var center = (centerIfNeeded === undefined) ? true : !!centerIfNeeded;
    __scrollIntoViewInternal(this,
      center ? { block: "center", inline: "center" } : { block: "nearest", inline: "nearest" },
      false);
  };
  /* ---- checkVisibility ----
     Consults the real cascade (__computedStyle over collected rules), not
     just inline styles — display:none by stylesheet rule counts.
     Per CSSOM spec:
     - Always checks display: none (and connection to document).
     - Only checks visibility: hidden/collapse if opts.checkVisibilityCSS is true.
     - Only checks opacity: 0 if opts.checkOpacity is true. */
  Element.prototype.checkVisibility = function (opts) {
    opts = opts || {};
    var doc = this.ownerDocument || global.document;
    if (!this.isConnected && (!doc || !doc.contains(this))) return false;
    var rules = doc ? __collectStyleRules(doc) : [];
    var n = this;
    while (n && n.nodeType === 1) {
      var cs = __computedStyle(n, rules, 16);
      if ((cs.display || "").toLowerCase() === "none") return false;
      if (opts.checkVisibilityCSS) {
        var vis = (cs.visibility || "").toLowerCase();
        if (vis === "hidden" || vis === "collapse") return false;
      }
      if (opts.checkOpacity && cs.opacity != null && cs.opacity !== "" && Number(cs.opacity) === 0) return false;
      n = n.parentNode;
    }
    return true;
  };
  /* Batch visibility check for the action surface: CSS-hidden controls must
     not appear actionable, and the cascade (stylesheet rules, hidden
     ancestors) — not just inline styles — decides. Returns one boolean per
     selector; a selector that does not resolve is reported visible (never
     drop a control the engine cannot verify). */
  global.__hiddenCheck = function (selectors) {
    /* Accepts an array (the session passes a JS literal) or a JSON string. */
    var sels = selectors;
    if (typeof sels === "string") {
      try { sels = JSON.parse(sels); } catch (e) { sels = []; }
    }
    if (!sels || !sels.length) return "[]";
    var out = [];
    for (var i = 0; i < sels.length; i++) {
      var hidden = false;
      try {
        var el = global.document.querySelector(sels[i]);
        if (el && typeof el.checkVisibility === "function" && !el.checkVisibility({ checkVisibilityCSS: true, checkOpacity: true })) hidden = true;
      } catch (e) { hidden = false; }
      out.push(hidden);
    }
    return JSON.stringify(out);
  };
  /* ---- Fullscreen (documented approximation) ----
     No top-layer or paint: state + events only, which is what page JS
     feature-detects and reacts to. */
  Element.prototype.requestFullscreen = function () {
    var doc = this.ownerDocument || global.document;
    if (doc) {
      doc.__fullscreenElement = this;
      try { doc.dispatchEvent(new global.Event("fullscreenchange", { bubbles: true })); } catch (e) {}
    }
    return Promise.resolve();
  };
  /* ---- Popover API subset ----
     beforetoggle is cancelable (a page may prevent showing); toggle carries
     newState/oldState like the spec. Rendering state rides the open
     attribute (there is no top layer).
     Complies with HTML Popover spec:
     - Throws NotSupportedError if element lacks popover attribute.
     - Throws InvalidStateError if already showing or disconnected when showing.
     - Throws InvalidStateError if already hidden when hiding.
     - Auto popovers close other open auto popovers on show (light dismiss). */
  Element.prototype.showPopover = function () {
    if (!this.hasAttribute || !this.hasAttribute("popover")) {
      throw new (global.DOMException || Error)(
        "Failed to execute 'showPopover' on 'Element': Not supported on elements that do not have a valid 'popover' attribute.",
        "NotSupportedError"
      );
    }
    if (this.__popoverOpen) {
      throw new (global.DOMException || Error)(
        "Failed to execute 'showPopover' on 'Element': The element is already showing.",
        "InvalidStateError"
      );
    }
    var doc = this.ownerDocument || global.document;
    if (!this.isConnected && (!doc || !doc.contains(this))) {
      throw new (global.DOMException || Error)(
        "Failed to execute 'showPopover' on 'Element': The element is not connected to a document.",
        "InvalidStateError"
      );
    }
    var popVal = (this.getAttribute("popover") || "").toLowerCase();
    var isAuto = (popVal === "" || popVal === "auto");
    if (isAuto && doc) {
      doc.__openAutoPopovers = doc.__openAutoPopovers || [];
      var list = doc.__openAutoPopovers.slice();
      for (var i = list.length - 1; i >= 0; i--) {
        var other = list[i];
        if (other !== this && other.__popoverOpen && (!other.contains || !other.contains(this))) {
          try { other.hidePopover(); } catch (e) {}
        }
      }
    }
    var ev = new global.Event("beforetoggle", { bubbles: true, cancelable: true });
    ev.oldState = "closed";
    ev.newState = "open";
    this.dispatchEvent(ev);
    if (ev.defaultPrevented) return;
    this.__popoverOpen = true;
    this.setAttribute("open", "");
    /* R4: an open popover joins the document top layer with a backdrop
       when it is modal-shaped (manual popovers join without a backdrop —
       spec: only ::modal popovers get a backdrop; we give it to all,
       disclosed). */
    try { global.__wrEnterTopLayer(this, "popover"); } catch (e) {}
    if (isAuto && doc) {
      doc.__openAutoPopovers = doc.__openAutoPopovers || [];
      if (doc.__openAutoPopovers.indexOf(this) < 0) {
        doc.__openAutoPopovers.push(this);
      }
    }
    var t = new global.Event("toggle", { bubbles: true });
    t.oldState = "closed";
    t.newState = "open";
    this.dispatchEvent(t);
  };
  Element.prototype.hidePopover = function () {
    if (!this.hasAttribute || !this.hasAttribute("popover")) {
      throw new (global.DOMException || Error)(
        "Failed to execute 'hidePopover' on 'Element': Not supported on elements that do not have a valid 'popover' attribute.",
        "NotSupportedError"
      );
    }
    if (!this.__popoverOpen) {
      throw new (global.DOMException || Error)(
        "Failed to execute 'hidePopover' on 'Element': The element is not showing.",
        "InvalidStateError"
      );
    }
    var doc = this.ownerDocument || global.document;
    if (doc && doc.__openAutoPopovers) {
      var idx = doc.__openAutoPopovers.indexOf(this);
      if (idx >= 0) doc.__openAutoPopovers.splice(idx, 1);
    }
    this.__popoverOpen = false;
    this.removeAttribute("open");
    try { global.__wrLeaveTopLayer(this); } catch (e) {}
    var t = new global.Event("toggle", { bubbles: true });
    t.oldState = "open";
    t.newState = "closed";
    this.dispatchEvent(t);
  };
  Element.prototype.togglePopover = function (prefer) {
    if (!this.hasAttribute || !this.hasAttribute("popover")) {
      throw new (global.DOMException || Error)(
        "Failed to execute 'togglePopover' on 'Element': Not supported on elements that do not have a valid 'popover' attribute.",
        "NotSupportedError"
      );
    }
    if (prefer === undefined) {
      if (this.__popoverOpen) this.hidePopover();
      else this.showPopover();
    } else if (prefer) {
      if (!this.__popoverOpen) this.showPopover();
    } else {
      if (this.__popoverOpen) this.hidePopover();
    }
  };
  Object.defineProperty(Element.prototype, "popover", {
    get: function () {
      if (!this.hasAttribute || !this.hasAttribute("popover")) return null;
      var v = (this.getAttribute("popover") || "").toLowerCase();
      return (v === "manual") ? "manual" : "auto";
    },
    set: function (v) {
      if (v === null || v === undefined) {
        if (typeof this.removeAttribute === "function") this.removeAttribute("popover");
      } else {
        if (typeof this.setAttribute === "function") this.setAttribute("popover", String(v));
      }
    },
    configurable: true
  });
  Object.defineProperty(Element.prototype, "popoverOpen", {
    get: function () { return !!this.__popoverOpen; },
    configurable: true
  });
  Object.defineProperty(Element.prototype, "offsetParent", {
    get: function () {
      if (this.nodeName === "body" || this.nodeName === "html") return null;
      var p = this.parentNode;
      while (p && p.nodeType === 1 && p.nodeName !== "body" && p.nodeName !== "html") {
        var pos = (p.style && p.style.position) || (__SNAP_wmapGet.call(__BOX, p) && __SNAP_wmapGet.call(__BOX, p).position);
        if (pos === "relative" || pos === "absolute" || pos === "fixed") return p;
        p = p.parentNode;
      }
      return (this.ownerDocument && this.ownerDocument.body) || null;
    }
  });
  Object.defineProperty(Element.prototype, "offsetLeft", {
    get: function () {
      var doc = this.ownerDocument || global.document;
      if (doc) __ensureLayout(doc);
      var b = __SNAP_wmapGet.call(__BOX, this) || { x: 0, y: 0 };
      var op = this.offsetParent;
      var opX = (op && __SNAP_wmapGet.call(__BOX, op)) ? __SNAP_wmapGet.call(__BOX, op).x : 0;
      return Math.max(0, b.x - opX);
    }
  });
  Object.defineProperty(Element.prototype, "offsetTop", {
    get: function () {
      var doc = this.ownerDocument || global.document;
      if (doc) __ensureLayout(doc);
      var b = __SNAP_wmapGet.call(__BOX, this) || { x: 0, y: 0 };
      var op = this.offsetParent;
      var opY = (op && __SNAP_wmapGet.call(__BOX, op)) ? __SNAP_wmapGet.call(__BOX, op).y : 0;
      return Math.max(0, b.y - opY);
    }
  });
  /* scrollWidth/scrollHeight are defined above with document-level extents;
     the old clientWidth-based stub here silently overrode them (later
     defineProperty wins) and hid viewport overflow from the scroll clamp. */
  Object.defineProperty(Element.prototype, "classList", {
    get: function () {
      var el = this;
      function tokens() {
        return (el.className || "").split(/\s+/).filter(Boolean);
      }
      function write(p) {
        /* The className setter routes through setAttribute, which records
           the mutation: no extra queueMutation here. */
        el.className = p.join(" ");
      }
      return {
        add: function () {
          var p = tokens();
          for (var i = 0; i < arguments.length; i++) {
            var c = String(arguments[i]);
            if (c && p.indexOf(c) < 0) p.push(c);
          }
          write(p);
        },
        remove: function () {
          var drop = Object.create(null);
          for (var i = 0; i < arguments.length; i++) drop[String(arguments[i])] = 1;
          write(tokens().filter(function (x) { return !drop[x]; }));
        },
        contains: function (c) { return tokens().indexOf(String(c)) >= 0; },
        toggle: function (c, force) {
          c = String(c);
          var has = tokens().indexOf(c) >= 0;
          var on = arguments.length < 2 ? !has : !!force;
          if (on && !has) this.add(c);
          else if (!on && has) this.remove(c);
          return on;
        },
        replace: function (oldToken, newToken) {
          oldToken = String(oldToken);
          newToken = String(newToken);
          var p = tokens();
          var i = p.indexOf(oldToken);
          if (i < 0 || !newToken) return false;
          p[i] = newToken;
          write(p);
          return true;
        },
        item: function (i) {
          var p = tokens();
          return i >= 0 && i < p.length ? p[i] : null;
        },
        get length() { return tokens().length; },
        toString: function () { return el.className || ""; }
      };
    }
  });

  function Document() {
    Node.call(this, 9, "#document", {}, []);
    this.documentElement = null;
    this.body = null;
    this.head = null;
    this.defaultView = null;
  }
  Document.prototype = Object.create(Node.prototype);
  Document.prototype.constructor = Document;

  /* HTMLCollection is a live, array-like DOM collection. In particular,
     document.scripts is [SameObject] and must keep reflecting insertions and
     removals after it is first read. Keep the collection source private and
     expose only indexed/named reads plus the Web IDL methods. */
  var __htmlCollectionRecords = new WeakMap();
  var __documentScriptsCollections = new WeakMap();
  function __htmlCollectionItems(receiver) {
    var getItems = __SNAP_wmapGet.call(__htmlCollectionRecords, receiver);
    if (!getItems) throw new TypeError("Illegal invocation");
    var items = getItems();
    return __SNAP_arrIsArray(items) ? items : [];
  }
  function __htmlCollectionNamedItem(items, name) {
    if (!name) return null;
    for (var i = 0; i < items.length; i++) {
      var el = items[i];
      if (!el || el.nodeType !== 1) continue;
      if ((el.id && String(el.id) === name) ||
          (el.getAttribute && el.getAttribute("name") === name)) return el;
    }
    return null;
  }
  function __htmlCollectionPropertyNames(items) {
    var names = [];
    for (var i = 0; i < items.length; i++) {
      var el = items[i];
      if (!el || el.nodeType !== 1) continue;
      var id = el.id != null ? String(el.id) : "";
      var name = el.getAttribute ? String(el.getAttribute("name") || "") : "";
      if (id && __SNAP_arrIndexOf.call(names, id) < 0) __SNAP_arrPush.call(names, id);
      if (name && __SNAP_arrIndexOf.call(names, name) < 0) __SNAP_arrPush.call(names, name);
    }
    return names;
  }
  function __htmlCollectionIndex(property) {
    if (typeof property !== "string" || !/^(0|[1-9][0-9]*)$/.test(property)) return -1;
    var index = Number(property);
    return index < 4294967295 ? index : -1;
  }
  function HTMLCollection() { throw new TypeError("Illegal constructor"); }
  Object.defineProperty(HTMLCollection.prototype, "length", {
    get: function () { return __htmlCollectionItems(this).length; },
    enumerable: true,
    configurable: true
  });
  HTMLCollection.prototype.item = function (index) {
    var items = __htmlCollectionItems(this);
    var number = Number(index);
    if (!isFinite(number) || number === 0) number = 0;
    else number = Math.trunc(number);
    number = ((number % 4294967296) + 4294967296) % 4294967296;
    return items[number] || null;
  };
  HTMLCollection.prototype.namedItem = function (name) {
    return __htmlCollectionNamedItem(__htmlCollectionItems(this), String(name));
  };
  Object.defineProperty(HTMLCollection.prototype, Symbol.toStringTag, {
    value: "HTMLCollection",
    configurable: true
  });
  function __createHTMLCollection(getItems) {
    var target = Object.create(HTMLCollection.prototype);
    var collection = new __SNAP_Proxy(target, {
      get: function (object, property, receiver) {
        var items = __htmlCollectionItems(receiver);
        var index = __htmlCollectionIndex(property);
        if (index >= 0 && index < items.length) return items[index];
        if (typeof property === "string" && !__SNAP_reflectHas(object, property)) {
          var named = __htmlCollectionNamedItem(items, property);
          if (named) return named;
        }
        return __SNAP_reflectGet(object, property, receiver);
      },
      has: function (object, property) {
        var items = __htmlCollectionItems(collection);
        var index = __htmlCollectionIndex(property);
        if (index >= 0 && index < items.length) return true;
        if (typeof property === "string" && !__SNAP_reflectHas(object, property) &&
            __htmlCollectionNamedItem(items, property)) return true;
        return __SNAP_reflectHas(object, property);
      },
      ownKeys: function (object) {
        var items = __htmlCollectionItems(collection);
        var keys = [];
        for (var i = 0; i < items.length; i++) __SNAP_arrPush.call(keys, String(i));
        var ownKeys = __SNAP_reflectOwnKeys(object);
        for (var oi = 0; oi < ownKeys.length; oi++) {
          if (__SNAP_arrIndexOf.call(keys, ownKeys[oi]) < 0) __SNAP_arrPush.call(keys, ownKeys[oi]);
        }
        var names = __htmlCollectionPropertyNames(items);
        for (var ni = 0; ni < names.length; ni++) {
          if (__SNAP_arrIndexOf.call(keys, names[ni]) < 0 &&
              !__SNAP_reflectHas(object, names[ni])) __SNAP_arrPush.call(keys, names[ni]);
        }
        return keys;
      },
      getOwnPropertyDescriptor: function (object, property) {
        var items = __htmlCollectionItems(collection);
        var index = __htmlCollectionIndex(property);
        if (index >= 0 && index < items.length) {
          return { value: items[index], writable: false, enumerable: true, configurable: true };
        }
        if (typeof property === "string" && !__SNAP_reflectHas(object, property)) {
          var named = __htmlCollectionNamedItem(items, property);
          if (named) return { value: named, writable: false, enumerable: false, configurable: true };
        }
        return __SNAP_gOPD(object, property);
      },
      set: function (object, property, value, receiver) {
        var index = __htmlCollectionIndex(property);
        if ((index >= 0 && index < __htmlCollectionItems(collection).length) || property === "length") return false;
        if (typeof property === "string" && !__SNAP_reflectHas(object, property) &&
            __htmlCollectionNamedItem(__htmlCollectionItems(collection), property)) return false;
        return __SNAP_reflectSet(object, property, value, receiver);
      },
      deleteProperty: function (object, property) {
        var index = __htmlCollectionIndex(property);
        if (index >= 0 && index < __htmlCollectionItems(collection).length) return false;
        if (typeof property === "string" && !__SNAP_reflectHas(object, property) &&
            __htmlCollectionNamedItem(__htmlCollectionItems(collection), property)) return false;
        return __SNAP_reflectDelete(object, property);
      }
    });
    __SNAP_wmapSet.call(__htmlCollectionRecords, collection, getItems);
    return collection;
  }
  Object.defineProperty(Document.prototype, "scripts", {
    get: function () {
      var collection = __SNAP_wmapGet.call(__documentScriptsCollections, this);
      if (!collection) {
        var doc = this;
        collection = __createHTMLCollection(function () {
          return doc.querySelectorAll("script");
        });
        __SNAP_wmapSet.call(__documentScriptsCollections, this, collection);
      }
      return collection;
    },
    enumerable: true,
    configurable: true
  });
  Object.defineProperty(Document.prototype, "title", {
    get: function () {
      var t = this.querySelector ? this.querySelector("title") : null;
      if (t) return String(t.textContent || "").trim();
      return this._title != null ? String(this._title) : "";
    },
    set: function (v) {
      var s = String(v == null ? "" : v);
      this._title = s;
      var t = this.querySelector ? this.querySelector("title") : null;
      if (t) {
        t.textContent = s;
      } else if (this.head && this.createElement) {
        var nt = this.createElement("title");
        nt.textContent = s;
        this.head.appendChild(nt);
      }
    },
    configurable: true
  });
  Object.defineProperty(Document.prototype, "currentScript", {
    get: function () { return this._currentScript || null; },
    set: function (v) { this._currentScript = v; },
    configurable: true
  });
  /* document.referrer: the empty string when the document was reached
     directly (the spec default). Without this property the value read
     as JS `undefined`, and challenge wrappers that build URLs from it
     emitted literal "undefined" into query strings (observed live on
     Booking's AWS WAF wrapper: force_referer=undefined). The host may
     set _referrer for navigations with a known initiator. */
  /* document.forms — the HTML Forms collection (spec). A live collection
     of all <form> elements in the document. Reddit's proof-of-work
     challenge accesses document.forms[0] — the crash on this property
     is why the challenge was never solved and Reddit served the fallback
     shell forever. */
  Object.defineProperty(Document.prototype, "forms", {
    get: function () {
      var self = this;
      var collection = this.querySelectorAll ? this.querySelectorAll("form") : [];
      /* Named access: form.elements.namedItem(name) and form[name] */
      collection.namedItem = function (name) {
        for (var i = 0; i < collection.length; i++) {
          var f = collection[i];
          /* Check form's name attribute, then its control names */
          if (f.getAttribute && f.getAttribute("name") === name) return f;
          if (f.elements && f.elements.namedItem) {
            var el = f.elements.namedItem(name);
            if (el) return el;
          }
        }
        return null;
      };
      collection.item = function (i) { return collection[i] || null; };
      return collection;
    },
    configurable: true,
    enumerable: true
  });

  Object.defineProperty(Document.prototype, "referrer", {
    get: function () { return this._referrer || ""; },
    set: function (v) { this._referrer = String(v == null ? "" : v); },
    configurable: true
  });
  /* document.baseURI / document.domain. reCAPTCHA builds the anchor URL with
     `new URL(src, document.baseURI)` and reads window.origin. Both were
     undefined, so the parent stored a bad expected origin and dropped the
     anchor's recaptcha-setup message. */
  Object.defineProperty(Document.prototype, "baseURI", {
    get: function () {
      var view = this.defaultView || global;
      try {
        if (view.location && view.location.href) return String(view.location.href);
      } catch (e) {}
      return "";
    },
    configurable: true
  });
  Object.defineProperty(Document.prototype, "domain", {
    get: function () {
      var view = this.defaultView || global;
      try {
        if (view.location && view.location.hostname) return String(view.location.hostname);
      } catch (e) {}
      return "";
    },
    configurable: true
  });
  /* Page Visibility API (M0 halt-list entry, owner: this slice). A real
     Chrome 124 exposes document.visibilityState / document.hidden /
     document.hasFocus() and fires visibilitychange; bot-detection VMs
     (the archived Cloudflare orchestrate among them) probe them, and a
     document where visibilityState reads `undefined` is a zero-support
     probe axis. The engine's honest state: a background-less document is
     ALWAYS visible; the host can toggle it (__setVisibility) to simulate
     tab switching, which dispatches a real visibilitychange event. */
  Object.defineProperty(Document.prototype, "visibilityState", {
    get: function () {
      return this._visibilityState === "hidden" ? "hidden" : "visible";
    },
    set: function (v) {
      this._visibilityState = (v === "hidden") ? "hidden" : "visible";
    },
    configurable: true
  });
  Object.defineProperty(Document.prototype, "hidden", {
    get: function () { return this.visibilityState === "hidden"; },
    set: function (v) { this._visibilityState = v ? "hidden" : "visible"; },
    configurable: true
  });
  /* document.dir: the document element's dir content attribute, live
     ("", "ltr", "rtl", "auto"). The widget writes element dir for RTL
     translation and probes the document surface; an undefined read narrows
     the observable surface for no reason. */
  Object.defineProperty(Document.prototype, "dir", {
    get: function () {
      try {
        var de = this.documentElement;
        var v = de && de.getAttribute ? de.getAttribute("dir") : null;
        v = String(v == null ? "" : v).toLowerCase();
        return (v === "ltr" || v === "rtl" || v === "auto") ? v : "";
      } catch (e) { return ""; }
    },
    set: function (v) {
      try {
        var s = String(v == null ? "" : v).toLowerCase();
        if (s === "ltr" || s === "rtl" || s === "auto") {
          if (this.documentElement) this.documentElement.setAttribute("dir", s);
        } else if (s === "" && this.documentElement && this.documentElement.getAttribute) {
          this.documentElement.removeAttribute("dir");
        }
      } catch (e2) {}
    },
    configurable: true
  });
  /* document.fonts — a real Chrome document always exposes a FontFaceSet
     (size/status/ready/check). Lazily created per document; its absence
     is an old/fake-browser tell (the chl_page audit reads it). */
  Object.defineProperty(Document.prototype, "fonts", {
    get: function () {
      if (!this._fontFaceSet) this._fontFaceSet = new FontFaceSet();
      return this._fontFaceSet;
    },
    configurable: true
  });
  /* window.isSecureContext — real Chrome reports true on https/wss
     pages (false on http). The CF challenge's fingerprint reads it; its
     ABSENCE (undefined) is a non-Chrome tell. */
  Object.defineProperty(global, "isSecureContext", {
    get: function () {
      try {
        return (global.location && String(global.location.protocol || "") === "https:")
          || (global.location && String(global.location.protocol || "") === "wss:")
          || String(global.location || "") === "about:blank";
      } catch (e) { return true; }
    },
    configurable: true
  });

  /* document.readyState — the Document readiness lifecycle. Per spec:
     "loading" while parsing, "interactive" once the DOM is built (deferred
     scripts see this), "complete" after load. This used to report "complete"
     from the very first read because __load builds the whole tree before
     scripts run — but scripts executing during the parse see "loading" in a
     real browser, and a state machine that advances on readyState/readystatechange
     (challenge widgets ship exactly that) takes the wrong branch when the
     first read already says "complete": it skips the steps it defers to the
     interactive phase and the later stages run against half-built state. The
     host drives the transitions in run_scripts (interactive before
     DOMContentLoaded, complete before window load); the default here is the
     spec's initial value. */
  Object.defineProperty(Document.prototype, "readyState", {
    get: function () {
      if (!this._readyState) this._readyState = "loading";
      return this._readyState;
    },
    set: function (v) {
      if (v === "loading" || v === "interactive" || v === "complete") {
        this._readyState = v;
      }
    },
    configurable: true
  });
  /* document.doctype — real Chrome exposes a DocumentType node for
     <!DOCTYPE html> (name "html", empty ids). Undefined marked this
     engine as a non-browser parser. Lazily built per document. */
  Object.defineProperty(Document.prototype, "doctype", {
    get: function () {
      if (!this._docType) {
        var dt = Object.create(null);
        try { dt = new global.Object(); } catch (eDt) {}
        dt.nodeType = 10;
        dt.nodeName = "html";
        dt.name = "html";
        dt.publicId = "";
        dt.systemId = "";
        dt.ownerDocument = this;
        dt.parentNode = this;
        dt.toString = function () { return "[object DocumentType]"; };
        try { Object.defineProperty(dt, Symbol.toStringTag, { value: "DocumentType" }); } catch (eDt2) {}
        this._docType = dt;
      }
      return this._docType;
    },
    configurable: true
  });
  Document.prototype.hasFocus = function () {
    /* The document with an active element (or the default body) has focus —
       a background-less engine has no second window to lose it to. */
    return this.visibilityState === "visible";
  };
  global.__setVisibility = function (state, doc) {
    var d = doc || global.document;
    if (!d) return false;
    var next = (state === "hidden") ? "hidden" : "visible";
    var prev = d.visibilityState;
    if (prev === next) return false;
    d._visibilityState = next;
    try {
      var ev = new global.Event("visibilitychange", { __trusted: __HOST_TOKEN });
      d.dispatchEvent(ev);
    } catch (e) {}
    return true;
  };
  Document.prototype.createNodeIterator = function (root, mask) {
    return __wrNodeIterator(root, mask);
  };
  /* document.styleSheets — the StyleSheetList. Missing entirely (zero
     occurrences): the CF api.js's feature detector reads
     document.styleSheets.length (lu), the undefined crashed the
     requestExtraParams bundle. Chrome returns the document's CSS
     stylesheets (the <style> elements and the loaded <link rel=stylesheet>
     siblings); each entry carries the CSSStyleSheet's common surface. */
  Object.defineProperty(Document.prototype, "styleSheets", {
    get: function () {
      var out = [];
      try {
        var doc = global.document || this;
        var all = doc.querySelectorAll ? doc.querySelectorAll("style, link") : [];
        for (var i = 0; i < all.length; i++) {
          var el = all[i];
          var tag = String(el.nodeName || "").toLowerCase();
          if (tag === "style" || (tag === "link" && String(el.getAttribute && el.getAttribute("rel") || "").toLowerCase() === "stylesheet")) {
            out.push({
              href: tag === "link" ? String(el.getAttribute && el.getAttribute("href") || "") : "",
              media: String(el.getAttribute && el.getAttribute("media") || ""),
              ownerNode: el,
              title: String(el.getAttribute && el.getAttribute("title") || ""),
              type: "text/css",
              disabled: false
            });
          }
        }
      } catch (eSs) {}
      var list = out;
      list.length = out.length;
      try { Object.defineProperty(list, Symbol.toStringTag, { value: "StyleSheetList" }); } catch (eTag) {}
      return list;
    },
    configurable: true
  });
  Document.prototype.createTreeWalker = function (root, mask) {
    var nodes = [];
    __wrCollectTree(root, mask === undefined ? 0xFFFFFFFF : mask, nodes);
    var idx = nodes.length;
    var walker = {
      root: root, whatToShow: mask === undefined ? 0xFFFFFFFF : mask, currentNode: root,
      nextNode: function () { idx++; if (idx < nodes.length) { this.currentNode = nodes[idx]; return nodes[idx]; } return null; },
      previousNode: function () { idx--; if (idx >= 0 && idx < nodes.length) { this.currentNode = nodes[idx]; return nodes[idx]; } return null; }
    };
    try { Object.defineProperty(walker, Symbol.toStringTag, { value: "TreeWalker" }); } catch (eTw) {}
    return walker;
  };
  Document.prototype.createElement = function (tag, options) {
    /* TEMPORARY diagnostic: the CF VM stage's exit path creates a SECOND
       iframe; this log pins whether the VM ran. */
    try {
      globalThis.__wrCeLog = globalThis.__wrCeLog || [];
      if (globalThis.__wrCeLog.length < 200) globalThis.__wrCeLog.push(String(tag));
    } catch (eCeLog) {}
    var tagLower = String(tag).toLowerCase();
    var isOption = options && options.is ? String(options.is).toLowerCase() : null;
    var ctor = customRegistry[tagLower] || (isOption ? customRegistry[isOption] : null);
    if (ctor && typeof ctor === "function") {
      try {
        var el = new ctor();
        if (el && el.nodeType === 1) {
          if (!el.tagName) el.tagName = tagLower.toUpperCase();
          if (!el.nodeName) el.nodeName = tagLower;
          return el;
        }
      } catch (e) {
        var fallback = new Element(tagLower);
        try { Object.setPrototypeOf(fallback, ctor.prototype); } catch (e2) {}
        return fallback;
      }
    }
    /* Built-in HTMLElement subclasses (HTMLDialogElement & co) so instanceof
       checks match a real browser. The registry lives in a nested scope; the
       global export is the stable handle. */
    var htmlCtorMap = global.__htmlCtorByTag;
    var htmlCtor = (htmlCtorMap && htmlCtorMap[tagLower]) || null;
    if (htmlCtor) {
      var sub = new htmlCtor(tagLower);
      if (sub && sub.nodeType === 1) return sub;
    }
    return new Element(tagLower);
  };
  Document.prototype.createTextNode = function (t) { return new Text(String(t)); };
  Document.prototype.createDocumentFragment = function () { return new DocumentFragment(); };
  Document.prototype.getElementById = function (id) {
    var found = null;
    (function walk(n) {
      if (found) return;
      n.childNodes.forEach(function (c) {
        if (c.nodeType === 1) {
          if (c.id === id || c.attributes.id === id) found = c;
          else walk(c);
        }
      });
    })(this);
    return found;
  };
  Document.prototype.getElementsByTagName = Element.prototype.getElementsByTagName;
  /* document.scrollWidth/scrollHeight mirror the documentElement's scroll
     extents (the full laid-out document, including viewport overflow). */
  Object.defineProperty(Document.prototype, "scrollWidth", {
    get: function () {
      var de = this.documentElement;
      return de ? de.scrollWidth : 0;
    },
    configurable: true
  });
  Object.defineProperty(Document.prototype, "scrollHeight", {
    get: function () {
      var de = this.documentElement;
      return de ? de.scrollHeight : 0;
    },
    configurable: true
  });
  Document.prototype.exitFullscreen = function () {
    var had = this.__fullscreenElement != null;
    this.__fullscreenElement = null;
    if (had) { try { this.dispatchEvent(new global.Event("fullscreenchange", { bubbles: true })); } catch (e) {} }
    return Promise.resolve();
  };
  Object.defineProperty(Document.prototype, "fullscreenElement", {
    get: function () { return this.__fullscreenElement || null; },
    configurable: true
  });
  Object.defineProperty(Document.prototype, "fullscreenEnabled", {
    get: function () { return true; },
    configurable: true
  });
  var htmlElements = [
    "HTMLAnchorElement", "HTMLAreaElement", "HTMLAudioElement", "HTMLBaseElement",
    "HTMLBaseFontElement", "HTMLBodyElement", "HTMLBRElement", "HTMLButtonElement",
    "HTMLCanvasElement", "HTMLDataElement", "HTMLDataListElement", "HTMLDetailsElement",
    "HTMLDialogElement", "HTMLDirectoryElement", "HTMLDivElement", "HTMLDListElement",
    "HTMLEmbedElement", "HTMLFieldSetElement", "HTMLFontElement", "HTMLFormElement",
    "HTMLFrameElement", "HTMLFrameSetElement", "HTMLHeadingElement", "HTMLHeadElement",
    "HTMLHRElement", "HTMLHtmlElement", "HTMLIFrameElement", "HTMLImageElement",
    "HTMLInputElement", "HTMLLabelElement", "HTMLLegendElement", "HTMLLIElement",
    "HTMLLinkElement", "HTMLMapElement", "HTMLMarqueeElement", "HTMLMetaElement",
    "HTMLMeterElement", "HTMLModElement", "HTMLObjectElement", "HTMLOListElement",
    "HTMLOptGroupElement", "HTMLOptionElement", "HTMLOutputElement",
    "HTMLParagraphElement", "HTMLParamElement", "HTMLPictureElement", "HTMLPreElement",
    "HTMLProgressElement", "HTMLQuoteElement", "HTMLScriptElement", "HTMLSelectElement",
    "HTMLSlotElement", "HTMLSourceElement", "HTMLSpanElement", "HTMLStyleElement",
    "HTMLTableCaptionElement", "HTMLTableCellElement", "HTMLTableColElement",
    "HTMLTableElement", "HTMLTableRowElement", "HTMLTableSectionElement",
    "HTMLTemplateElement", "HTMLTextAreaElement", "HTMLTimeElement", "HTMLTitleElement",
    "HTMLTrackElement", "HTMLUListElement", "HTMLVideoElement", "HTMLUnknownElement"
  ];
  var __htmlCtorByTag = {};
  for (var i = 0; i < htmlElements.length; i++) {
    (function (name) {
      function HtmlSubElement(tag, attrs, children) {
        Element.call(this, tag, attrs, children);
      }
      HtmlSubElement.prototype = Object.create(Element.prototype);
      HtmlSubElement.prototype.constructor = HtmlSubElement;
      global[name] = HtmlSubElement;
      /* HTMLElement subclasses must be instanceof-checkable: a page doing
         `document.createElement('dialog') instanceof HTMLDialogElement`
         got false when every element was a bare Element. Map constructor
         name -> tag so createElement can instantiate the real subclass. */
      var tag = name.replace(/^HTML/, "").replace(/Element$/, "").toLowerCase();
      __htmlCtorByTag[tag] = HtmlSubElement;
    })(htmlElements[i]);
  }
  global.__htmlCtorByTag = __htmlCtorByTag;
  /* ---- R4: Paint stack / top layer / ::backdrop ----
     A document-owned ordered top layer (last-in on top). Modal dialogs
     and open popovers are promoted; their ::backdrop pseudo gets a real
     backing box stored on the element (__backdropBox) that the layers
     inspector and the SVG painter can report. Layout renders promoted
     elements above everything (the L3 overlay stratum reports them
     first-class as TOP_LAYER entries). */
  (function () {
    var topLayer = [];
    function enter(el, kind) {
      if (!el || el.nodeType !== 1) return;
      /* dedupe: promote to top of the stack */
      for (var i = 0; i < topLayer.length; i++) {
        if (topLayer[i].el === el) { topLayer.splice(i, 1); break; }
      }
      topLayer.push({ el: el, kind: String(kind || "modal") });
      /* ::backdrop backing box: full viewport, above everything except
         its owner (the owner paints on top of its own backdrop). */
      var vw = Number(global.innerWidth) || 1280;
      var vh = Number(global.innerHeight) || 720;
      el.__backdropBox = { x: 0, y: 0, width: vw, height: vh, isBackdrop: true };
      el.__topLayerKind = String(kind || "modal");
      /* A modal dialog/popover is promoted out of normal flow stacking. */
      try {
        var doc = global.document;
        if (doc) __SNAP_wmapSet.call(__LAYOUT_VERSION, doc, (__SNAP_wmapGet.call(__LAYOUT_VERSION, doc) || 0) + 1);
      } catch (e) {}
    }
    function leave(el) {
      if (!el) return;
      for (var i = 0; i < topLayer.length; i++) {
        if (topLayer[i].el === el) { topLayer.splice(i, 1); break; }
      }
      el.__backdropBox = null;
      el.__topLayerKind = null;
      try {
        var doc = global.document;
        if (doc) __SNAP_wmapSet.call(__LAYOUT_VERSION, doc, (__SNAP_wmapGet.call(__LAYOUT_VERSION, doc) || 0) + 1);
      } catch (e) {}
    }
    global.__wrEnterTopLayer = enter;
    global.__wrLeaveTopLayer = leave;
    global.__wrTopLayer = function () {
      return topLayer.map(function (t) { return { el: t.el, kind: t.kind }; });
    };
    global.__wrTopLayerInfo = function () {
      return JSON.stringify(topLayer.map(function (t) {
        var b = (t.el.getBoundingClientRect && t.el.getBoundingClientRect()) || {};
        return {
          kind: t.kind,
          tag: String(t.el.nodeName || "").toLowerCase(),
          id: (t.el.id != null ? String(t.el.id) : ""),
          selector: (typeof __nodeSelector === "function") ? __nodeSelector(t.el) : "",
          x: Math.round(b.x || 0), y: Math.round(b.y || 0),
          width: Math.round(b.width || 0), height: Math.round(b.height || 0),
          hasBackdrop: !!(t.el.__backdropBox)
        };
      }));
    };
  })();

  /* ---- <dialog> semantics ----
     The constructor existed as a name-list shell; showModal/close threw
     "not a function" and modals could never open. Real subset: open
     attribute, show/showModal, close(returnValue), returnValue, and the
     close/cancel events. Disclosed approximation: no focus trap, no
     ::modal backdrop, no top-layer rendering (there is no paint stack). */
  var __DialogCtor = global.HTMLDialogElement;
  if (typeof __DialogCtor === "function") {
    Object.defineProperty(__DialogCtor.prototype, "open", {
      get: function () { return this.hasAttribute("open"); },
      set: function (v) {
        if (v) this.setAttribute("open", "");
        else this.removeAttribute("open");
      },
      configurable: true
    });
    __DialogCtor.prototype.show = function () {
      if (this.open) return;
      this.__isModal = false;
      this.setAttribute("open", "");
    };
    __DialogCtor.prototype.showModal = function () {
      if (this.open) {
        var err = new (global.DOMException || Error)(
          "Failed to execute 'showModal' on 'HTMLDialogElement': The element already has an 'open' attribute, and therefore cannot be opened modally.",
          "InvalidStateError"
        );
        err.name = "InvalidStateError";
        throw err;
      }
      this.__isModal = true;
      this.setAttribute("open", "");
      /* R4: promote to the document top layer (paint stack). */
      try { global.__wrEnterTopLayer(this, "modal"); } catch (e) {}
      this.dispatchEvent(new global.Event("open", { bubbles: false }));
    };
    __DialogCtor.prototype.close = function (returnValue) {
      if (!this.open) return;
      this.__isModal = false;
      this.removeAttribute("open");
      /* R4: leave the document top layer; drop the ::backdrop backing box. */
      try { global.__wrLeaveTopLayer(this); } catch (e) {}
      if (this.__backdropBox) { this.__backdropBox = null; }
      if (returnValue !== undefined) this.returnValue = String(returnValue);
      var ev = new global.Event("close", { bubbles: false });
      this.dispatchEvent(ev);
    };
    Object.defineProperty(__DialogCtor.prototype, "returnValue", {
      get: function () { return this.__returnValue || ""; },
      set: function (v) { this.__returnValue = String(v == null ? "" : v); },
      configurable: true
    });
  }

  Document.prototype.getElementsByClassName = Element.prototype.getElementsByClassName;
  Document.prototype.querySelectorAll = Element.prototype.querySelectorAll;
  Document.prototype.querySelector = Element.prototype.querySelector;
  Document.prototype.addEventListener = Element.prototype.addEventListener;
  /* MS AJAX's DOMContentLoaded bootstrap removes its own listener inside the
     handler; a Document without removeEventListener made the handler throw
     before init() and the whole WebForms client machinery stayed dead. */
  Document.prototype.removeEventListener = Element.prototype.removeEventListener;
  Document.prototype.dispatchEvent = Element.prototype.dispatchEvent;
  Object.defineProperty(Document.prototype, "activeElement", {
    get: function () {
      return this._activeElement || this.body || this.documentElement || null;
    },
    set: function (v) {
      this._activeElement = v;
    },
    configurable: true
  });
  Document.prototype.createRange = function () {
    var r = new global.Range();
    r.startContainer = this.body || this.documentElement || this;
    r.endContainer = r.startContainer;
    return r;
  };
  Document.prototype.getSelection = function () {
    return (typeof global.getSelection === "function") ? global.getSelection() : null;
  };

  /* Cloak core DOM prototypes */
  __cloakObject(Node.prototype, {
    appendChild: 1,
    removeChild: 1,
    insertBefore: 2,
    replaceChild: 2,
    cloneNode: 0,
    hasChildNodes: 0,
    contains: 1,
    addEventListener: 2,
    removeEventListener: 2,
    dispatchEvent: 1
  });
  __cloakObject(Element.prototype, {
    getAttribute: 1,
    setAttribute: 2,
    removeAttribute: 1,
    hasAttribute: 1,
    getAttributeNS: 2,
    setAttributeNS: 3,
    removeAttributeNS: 2,
    hasAttributeNS: 2,
    getAttributeNames: 0,
    closest: 1,
    matches: 1,
    querySelector: 1,
    querySelectorAll: 1,
    getElementsByTagName: 1,
    getElementsByClassName: 1,
    getBoundingClientRect: 0,
    getClientRects: 0,
    scrollIntoView: 0,
    scrollTo: 1,
    scrollBy: 1,
    focus: 0,
    blur: 0,
    click: 0,
    submit: 0,
    requestSubmit: 0,
    setPointerCapture: 1,
    releasePointerCapture: 1,
    hasPointerCapture: 1
  });
  __cloakObject(Document.prototype, {
    getElementById: 1,
    getElementsByClassName: 1,
    getElementsByTagName: 1,
    getElementsByName: 1,
    querySelector: 1,
    querySelectorAll: 1,
    createElement: 1,
    createElementNS: 2,
    createTextNode: 1,
    createComment: 1,
    createDocumentFragment: 0,
    createEvent: 1,
    createRange: 0,
    elementFromPoint: 2,
    elementsFromPoint: 2,
    hasFocus: 0,
    adoptNode: 1,
    importNode: 1,
    write: 1,
    writeln: 1,
    open: 0,
    close: 0,
    exitFullscreen: 0,
    getSelection: 0
  });

  function cssSelect(root, selector) {
    selector = String(selector || "").trim();
    if (!selector) return [];
    var parts = selector.split(",").map(function (s) { return s.trim(); }).filter(Boolean);
    var out = [];
    parts.forEach(function (part) {
      matchSelector(root, part).forEach(function (n) {
        if (out.indexOf(n) < 0) out.push(n);
      });
    });
    return out;
  }
  function matchSelector(root, sel) {
    /* Selector support: comma-free chains of simple selectors joined by the
       descendant (space) and child (>) combinators. The old tokenizer split
       on whitespace only, so `div.menu > button` died on the bare `>` token,
       and the single-class regex could not parse `button.s2.save` — which
       made every id-less combinatorial selector unresolvable and defeated
       the hidden-control filter for exactly the controls it targets. */
    var norm = String(sel || "")
      .replace(/\s*(>>>|>)\s*/g, " $1 ")
      .trim();
    if (!norm) return [];
    var tokens = norm.split(/\s+/);
    var seq = [];
    var pendingComb = null;
    for (var i = 0; i < tokens.length; i++) {
      if (tokens[i] === ">" || tokens[i] === ">>>") { pendingComb = tokens[i]; continue; }
      seq.push({ comb: pendingComb || " ", simple: tokens[i] });
      pendingComb = null;
    }
    if (!seq.length) return [];
    var hasPierce = norm.indexOf(">>>") >= 0;
    var current = [];
    collectElements(root, hasPierce).forEach(function (n) {
      if (matchSimple(n, seq[0].simple) && current.indexOf(n) < 0) current.push(n);
    });
    if (root !== global.document && root.nodeType === 1 && matchSimple(root, seq[0].simple) && current.indexOf(root) < 0) {
      current.push(root);
    }
    for (var s = 1; s < seq.length; s++) {
      var next = [];
      current.forEach(function (n) {
        if (seq[s].comb === ">") {
          (n.childNodes || []).forEach(function (c) {
            if (c.nodeType === 1 && matchSimple(c, seq[s].simple) && next.indexOf(c) < 0) next.push(c);
          });
        } else if (seq[s].comb === ">>>") {
          var searchRoot = (n._shadow && n._shadow.mode === "open") ? n._shadow : n;
          collectElements(searchRoot, true).forEach(function (c) {
            if (matchSimple(c, seq[s].simple) && next.indexOf(c) < 0) next.push(c);
          });
        } else {
          collectElements(n, false).forEach(function (c) {
            if (matchSimple(c, seq[s].simple) && next.indexOf(c) < 0) next.push(c);
          });
          if (n !== root && matchSimple(n, seq[s].simple) && next.indexOf(n) < 0) next.push(n);
        }
      });
      current = next;
    }
    return current;
  }
  /* CSS identifier unescaping (spec): `\X` is the literal character X,
     `\XXXXXX` is a hex code point. Tailwind emits class names like
     `active:scale-95`, `sm:px-12`, `w-1.5` — in a selector these appear
     ESCAPED (`.active\:scale-95`, `.w-1\.5`); comparing the raw selector
     token against the class list never matched (the live react.dev bug:
     every Tailwind-variant button click returned element_not_found). */
  function __cssUnescapeIdent(v) {
    return String(v)
      .replace(/\\([0-9a-fA-F]{1,6})[ \t]?/g, function (_, h) {
        try { return String.fromCodePoint(parseInt(h, 16)); } catch (e) { return ""; }
      })
      .replace(/\\(.)/g, "$1");
  }
  /* Split a chained class selector (".a.b.c" or "a.b\:c.w-1\.5") on
     UNESCAPED dots only — an escaped dot is part of the class name. */
  function __splitClassTokens(sel) {
    var out = [], cur = "";
    for (var i = 0; i < sel.length; i++) {
      var c = sel.charAt(i);
      if (c === "\\" && i + 1 < sel.length) { cur += c + sel.charAt(i + 1); i++; continue; }
      if (c === ".") { out.push(cur); cur = ""; continue; }
      cur += c;
    }
    out.push(cur);
    return out.filter(Boolean);
  }
  function __classTokensMatch(selClasses, className) {
    var have = String(className || "").split(/\s+/);
    for (var k = 0; k < selClasses.length; k++) {
      if (have.indexOf(selClasses[k]) < 0) return false;
    }
    return true;
  }
  function matchSimple(el, tok) {
    if (el.nodeType !== 1) return false;
    if (tok === "*") return true;
    if (tok.charAt(0) === "#") {
      var wantId = __cssUnescapeIdent(tok.slice(1));
      return el.id === wantId || el.attributes.id === wantId;
    }
    if (tok.charAt(0) === ".") {
      var dotCls = __splitClassTokens(tok.slice(1)).map(__cssUnescapeIdent);
      return __classTokensMatch(dotCls, el.className);
    }
    /* Attribute selectors with the FULL CSS operator set: =, ^=, $=,
       *=, ~=, |=. The old pattern matched only =, so [id^=cf-chl-widget]
       fell through to the tag-name fallback and matched NOTHING —
       turnstile's own widget queries use ^= exactly (cf-chl-widget-<id>).
       m[4]=attr, m[5]=operator, m[6]=value. */
    var m = tok.match(/^([a-z0-9-]+)?(?:#([a-zA-Z0-9_\\.-]+))?((?:\.(?:\\.|[a-zA-Z0-9_-])+)*)(?:\[([a-zA-Z0-9_-]+)(?:([\^$*~|]?)=["']?([^"'\]]*)["']?)?\])?$/i);
    if (!m) return el.nodeName === tok.toLowerCase();
    if (m[1] && el.nodeName !== m[1].toLowerCase()) return false;
    if (m[2]) {
      var wantId2 = __cssUnescapeIdent(m[2]);
      if (el.id !== wantId2 && el.attributes.id !== wantId2) return false;
    }
    if (m[3]) {
      var classes = __splitClassTokens(m[3]).map(__cssUnescapeIdent);
      if (!__classTokensMatch(classes, el.className)) return false;
    }
    if (m[4]) {
      if (!el.hasAttribute(m[4])) return false;
      var aOp = m[5] || "";
      var aWant = m[6];
      if (aWant != null) {
        var aHave = String(el.getAttribute(m[4]));
        if (aOp === "") { if (aHave !== aWant) return false; }
        else if (aOp === "^") { if (!aWant || aHave.indexOf(aWant) !== 0) return false; }
        else if (aOp === "$") { if (!aWant || aHave.slice(-aWant.length) !== aWant) return false; }
        else if (aOp === "*") { if (aHave.indexOf(aWant) < 0) return false; }
        else if (aOp === "~") { if (__splitClassTokens(aHave).indexOf(aWant) < 0) return false; }
        else if (aOp === "|") { if (aHave !== aWant && aHave.indexOf(aWant + "-") !== 0) return false; }
      }
    }
    return true;
  }
  function collectElements(root, pierceShadow) {
    var out = [];
    (function walk(n) {
      if (!n) return;
      (n.childNodes || []).forEach(function (c) {
        if (c.nodeType === 1) {
          out.push(c);
          if (pierceShadow && c._shadow && c._shadow.mode === "open") {
            walk(c._shadow);
          }
          walk(c);
        }
      });
    })(root);
    return out;
  }

  function hydrate(json) {
    if (!json) return [];
    if (Object.prototype.toString.call(json) === "[object Array]") {
      return json.map(hydrateOne).filter(Boolean);
    }
    return [hydrateOne(json)].filter(Boolean);
  }
  function hydrateOne(j) {
    if (!j) return null;
    if (j.t === "#text") return new Text(j.x || "");
    if (j.t === "document") {
      var docKids = (j.c || []).map(hydrateOne).filter(Boolean);
      return docKids;
    }
    var kids = (j.c || []).map(hydrateOne).filter(Boolean);
    /* Parsed elements get the real HTMLElement subclass (dialog instanceof
       HTMLDialogElement must hold for markup too, not just createElement).
       The registry lives in a nested scope; the global export is the
       stable handle. */
    var ctorMap = global.__htmlCtorByTag;
    var ctor = (ctorMap && ctorMap[j.t]) || null;
    return ctor ? new ctor(j.t, j.a || {}, kids) : new Element(j.t, j.a || {}, kids);
  }
  /* === Interactivity & Synthetic Framework Hook Introspection === */
  var INTERACT_CLICK      = 1 << 0;  // 1
  var INTERACT_MOUSEDOWN  = 1 << 1;  // 2
  var INTERACT_KEYDOWN    = 1 << 2;  // 4
  var INTERACT_CHANGE     = 1 << 3;  // 8
  var INTERACT_SUBMIT     = 1 << 4;  // 16
  var INTERACT_INLINE     = 1 << 5;  // 32
  var INTERACT_REACT      = 1 << 6;  // 64
  var INTERACT_VUE        = 1 << 7;  // 128
  var INTERACT_ANGULAR    = 1 << 8;  // 256
  var INTERACT_SVELTE     = 1 << 9;  // 512
  var INTERACT_POINTER_CS = 1 << 10; // 1024 (cursor: pointer)

  function __inspectNodeInteractivity(el) {
    if (!el || el.nodeType !== 1) return 0;
    var flags = 0;
    if (el._listeners) {
      if (el._listeners["click"] && el._listeners["click"].length) flags |= INTERACT_CLICK;
      if (el._listeners["mousedown"] && el._listeners["mousedown"].length) flags |= INTERACT_MOUSEDOWN;
      if (el._listeners["keydown"] && el._listeners["keydown"].length) flags |= INTERACT_KEYDOWN;
      if (el._listeners["input"] || el._listeners["change"]) flags |= INTERACT_CHANGE;
      if (el._listeners["submit"]) flags |= INTERACT_SUBMIT;
    }
    if (typeof el.onclick === "function") flags |= (INTERACT_CLICK | INTERACT_INLINE);
    if (typeof el.onkeydown === "function") flags |= (INTERACT_KEYDOWN | INTERACT_INLINE);
    if (el.attributes && el.attributes.onclick) flags |= (INTERACT_CLICK | INTERACT_INLINE);

    for (var k in el) {
      if (k.charCodeAt(0) === 95 && k.charCodeAt(1) === 95) {
        if (k.indexOf("__reactProps$") === 0 || k.indexOf("__reactEventHandlers$") === 0) {
          var rp = el[k];
          if (rp) {
            if (rp.onClick || rp.onClickCapture) flags |= (INTERACT_CLICK | INTERACT_REACT);
            if (rp.onMouseDown || rp.onPointerDown) flags |= (INTERACT_MOUSEDOWN | INTERACT_REACT);
            if (rp.onChange || rp.onInput) flags |= (INTERACT_CHANGE | INTERACT_REACT);
            if (rp.onKeyDown) flags |= (INTERACT_KEYDOWN | INTERACT_REACT);
          }
        } else if (k.indexOf("__reactFiber$") === 0) {
          var rf = el[k];
          if (rf && rf.memoizedProps) {
            var mp = rf.memoizedProps;
            if (mp.onClick) flags |= (INTERACT_CLICK | INTERACT_REACT);
            if (mp.onChange) flags |= (INTERACT_CHANGE | INTERACT_REACT);
          }
        }
      }
    }
    if (el._vei && (el._vei.onClick || el._vei.click)) flags |= (INTERACT_CLICK | INTERACT_VUE);
    if (el.__vueParentComponent && el.__vnode && el.__vnode.props) {
      if (el.__vnode.props.onClick) flags |= (INTERACT_CLICK | INTERACT_VUE);
    }
    if (el.__zone_symbol__clickfalse || el.__zone_symbol__addEventListener) {
      flags |= (INTERACT_CLICK | INTERACT_ANGULAR);
    }
    if (el.__click || el._svelte) flags |= (INTERACT_CLICK | INTERACT_SVELTE);
    if (el.style && el.style.cursor === "pointer") {
      flags |= INTERACT_POINTER_CS;
    }
    return flags;
  }

  function serializeNode(n, parentTag) {
    if (!n) return "";
    if (n.nodeType === 3) {
      if (parentTag === "script" || parentTag === "style") return n._text || "";
      return escapeHtml(n._text || "");
    }
    var attrs = "";
    Object.keys(n.attributes || {}).forEach(function (k) {
      attrs += " " + k + "=\"" + escapeHtml(String(n.attributes[k])) + "\"";
    });
    var flags = __inspectNodeInteractivity(n);
    if (flags > 0 && !(n.attributes && n.attributes["data-dosh-interact"])) {
      attrs += " data-dosh-interact=\"" + flags + "\"";
    }
    var voidTags = { area:1,base:1,br:1,col:1,embed:1,hr:1,img:1,input:1,link:1,meta:1,param:1,source:1,track:1,wbr:1 };
    var inner = n.childNodes.map(function (c) { return serializeNode(c, n.nodeName); }).join("");
    if (voidTags[n.nodeName]) return "<" + n.nodeName + attrs + ">";
    return "<" + n.nodeName + attrs + ">" + inner + "</" + n.nodeName + ">";
  }
  function escapeHtml(s) {
    return String(s).replace(/&/g,"&amp;").replace(/</g,"&lt;").replace(/>/g,"&gt;").replace(/"/g,"&quot;");
  }
  function parseHtmlFragment(html) {
    /* Host parses fragments; fallback: single text node. */
    if (typeof host_parse_html === "function") {
      try { return JSON.parse(host_parse_html(String(html))); } catch (e) {}
    }
    return [{ t: "#text", x: html }];
  }

  var timers = [];
  var __timerSeq = 1;
  var __timerNow = 0;
  /* The virtual timer clock may run AHEAD of wall time so agent work does not
     wait in real seconds, but never more than __wrClockLeadCap ahead. A real
     browser's clock IS wall time; a page that measures elapsed time (challenge
     watchdogs, request timeouts, animation budgets) reads a runaway clock as a
     broken client. Measured before this cap existed: the clock ran ~16-20x
     wall time (the CF turnstile widget's own 120 s watchdog expired 7 s in,
     and its challenge fetch looked ~20x slower than it was, tripping a false
     request timeout). The lead is the agent affordance; the cap is the parity.
     Anchored lazily on first use so it is correct even if this file is
     re-evaluated / the host Date is replaced later. */
  var __clockWallAnchor = null;
  var __wrClockLeadCap = 5000;
  var __timerDead = {};
  function __timerDrop(id) {
    var n = Number(id);
    if (!n) return;
    __timerDead[n] = true;
    timers = timers.filter(function (t) { return t.id !== n; });
  }
  global.setTimeout = function (fn, ms) {
    var id = __timerSeq++;
    var delay = Number(ms) || 0;
    /* HTML spec: setTimeout(fn, delay, ...args) passes the trailing
       arguments to the callback on fire. The old 2-param signature
       silently DROPPED them — the CF challenge hands its fo-POST URL to
       the yO callback as a timer arg (setTimeout(yO, 0, Vjb[1], ikb)),
       so every stage-machine continuation received `undefined`. */
    var tArgs = arguments.length > 2 ? Array.prototype.slice.call(arguments, 2) : null;
    timers.push({ id: id, fn: fn, ms: delay, due: __timerNow + delay, args: tArgs });
    return id;
  };
  global.clearTimeout = function (id) { __timerDrop(id); };
  global.setInterval = function (fn, ms) {
    var id = __timerSeq++;
    var delay = Number(ms) || 0;
    var iArgs = arguments.length > 2 ? Array.prototype.slice.call(arguments, 2) : null;
    timers.push({ id: id, fn: fn, ms: delay, due: __timerNow + delay, repeat: true, args: iArgs });
    return id;
  };
  global.clearInterval = function (id) { __timerDrop(id); };
  /* L8: the real frame clock. Animation callbacks step deterministically
     instead of firing on every timer drain: a requested frame belongs to the
     next frame boundary (16.6 ms, ~60 fps). Nested rAF requests inside a
     draining callback wait for a later boundary, never in the same batch.
     The immediate-shim stays reachable for hosts that drain without an
     advancing clock: __setRafFrameInterval(0) fires any pending frame on
     the next drain (the old behavior). */
  var __rafSeq = 1;
  var __rafQueue = [];
  var __rafDrainNow = null;      /* frame timestamp of the drain in flight */
  var __rafFrameInterval = 16.6; /* ms between frame boundaries; 0 = shim  */
  function __engineNow() {
    return (global.performance && typeof global.performance.now === "function")
      ? global.performance.now() : __timerNow;
  }
  global.requestAnimationFrame = function (fn) {
    if (typeof fn !== "function") throw new TypeError("Argument 1 to Window.requestAnimationFrame must be a function");
    var id = __rafSeq++;
    /* Frames are scheduled on the VIRTUAL timer clock (__timerNow), the same
       clock the host advances via __advanceTimerClock and that setTimeout
       eligibility uses. Wall-clock performance.now() has a 150 ms boot
       baseline and would desync the frame clock from timer deadlines. */
    var at = __timerNow;
    /* Requests during a drainOfFrames are scheduled from the boundary that is
       just firing — never the boundary we're inside (spec: next frame). */
    var base = (__rafDrainNow !== null && __rafDrainNow > at) ? __rafDrainNow : at;
    __rafQueue.push({
      id: id,
      fn: fn,
      scheduledAt: at,
      due: (__rafFrameInterval > 0) ? base + __rafFrameInterval : base,
    });
    return id;
  };
  global.cancelAnimationFrame = function (id) {
    __rafQueue = __rafQueue.filter(function (item) { return item.id !== id; });
  };
  global.__setRafFrameInterval = function (ms) {
    __rafFrameInterval = Math.max(0, Number(ms) || 0);
  };
  global.__getRafFrameInterval = function () { return __rafFrameInterval; };
  global.__drainRaf = function (frameTime) {
    if (__rafQueue.length === 0) return 0;
    var now = (frameTime !== undefined) ? frameTime : __timerNow;
    var prevDrain = __rafDrainNow;
    __rafDrainNow = now;
    var batch = [];
    var rest = [];
    for (var i = 0; i < __rafQueue.length; i++) {
      var item = __rafQueue[i];
      if (now >= item.due) { batch.push(item); } else { rest.push(item); }
    }
    __rafQueue = rest;
    var executed = 0;
    try {
      for (var b = 0; b < batch.length; b++) {
        try {
          batch[b].fn(now);
          executed++;
        } catch (e) {
          if (typeof global.__recordError === "function") global.__recordError(e);
        }
      }
      return executed;
    } finally {
      __rafDrainNow = prevDrain;
    }
  };
  global.queueMicrotask = function (fn) {
    if (_nativePromiseResolve) {
      _nativePromiseResolve().then(fn);
    } else {
      global.setTimeout(fn, 0);
    }
  };
  global.__drainTimers = function () {
    global.__drainRaf(__timerNow);
    var q = timers.slice(); timers = [];
    q.sort(function (a, b) { return a.due - b.due || a.id - b.id; });
    q.forEach(function (t) {
      /* A clearTimeout during an earlier callback must cancel a later one
         already copied into this batch. The widget's click arms a 20ms
         abort; the reply cancels it. Running the copy anyway cleared the
         checkbox after the click. */
      if (__timerDead[t.id]) return;
      if (t.due > __timerNow) {
        timers.push(t);
        return;
      }
      try {
        if (t.args) { t.fn.apply(null, t.args); }
        else { t.fn(); }
      } catch (e) {
        try {
          globalThis.__wrTimerErrors = globalThis.__wrTimerErrors || [];
          if (globalThis.__wrTimerErrors.length < 30) {
            globalThis.__wrTimerErrors.push(
              String((e && e.stack) || e).slice(0, 500) + " |fn=" + String(t.fn).slice(0, 160)
            );
          }
        } catch (eTE) {}
      }
      if (t.repeat && !__timerDead[t.id] && timers.length < 2000) {
        t.due = __timerNow + t.ms;
        timers.push(t);
      }
    });
    return timers.length;
  };
  /* Release timers whose delay has elapsed on the virtual clock. One
     __drainTimers pass only runs what is already due, so a 20ms abort does
     not fire in the same turn as the click that armed it. */
  global.__advanceTimerClock = function (ms) {
    var want = Math.max(0, Number(ms) || 0);
    /* Pace to wall time under a bounded lead (see __wrClockLeadCap). The
       request is clamped, never rejected: a short advance always lands. */
    try {
      var wall = Date.now();
      if (__clockWallAnchor === null) __clockWallAnchor = wall;
      var wallElapsed = wall - __clockWallAnchor;
      var allowed = wallElapsed + __wrClockLeadCap;
      if (__timerNow + want > allowed) {
        want = allowed > __timerNow ? allowed - __timerNow : 0;
      }
    } catch (ePace) {}
    __timerNow += want;
    return global.__drainTimers();
  };
  global.__setClockLeadCap = function (ms) {
    __wrClockLeadCap = Math.max(0, Number(ms) || 0);
    return __wrClockLeadCap;
  };
  global.__clockState = function () {
    var wall = Date.now();
    if (__clockWallAnchor === null) __clockWallAnchor = wall;
    return JSON.stringify({
      virtual: __timerNow,
      wall: wall - __clockWallAnchor,
      lead: __timerNow - (wall - __clockWallAnchor),
      cap: __wrClockLeadCap
    });
  };
  /* Quiescence probe for the host's settle loop, which fast-forwards the
     virtual clock a step at a time while the page has unfinished work. Two
     exclusions, both learned from a real failure:
       - a REPEATING interval does not mean unfinished work, it means the page
         is alive; an interval re-arms on every drain, so including it made the
         list permanently non-empty and each drain burned its whole 12 s
         virtual budget (the CF widget's 120 s watchdog expired 7 s in);
       - a one-shot armed far in the future is not work that is "about to
         run": jumping to it spends the page's whole timing budget to fast
         forward an idle timer.
     Real browsers do not fast-forward at all, so anything this skips is work
     the page would still be waiting on in a browser. */
  global.__wrTimerDelays = function () {
    var out = [];
    for (var i = 0; i < timers.length && out.length < 20; i++) {
      var t = timers[i];
      if (t.repeat) continue;
      if (t.due - __timerNow > 5000) continue;
      out.push(t.ms);
    }
    return JSON.stringify(out);
  };
  global.__wrTimerQueue = function () {
    var out = [];
    for (var i = 0; i < timers.length && out.length < 40; i++) {
      out.push({ ms: timers[i].ms, repeat: !!timers[i].repeat, in: timers[i].due - __timerNow });
    }
    return JSON.stringify(out);
  };

  /* Parse an absolute URL string into plain fields on `u`; returns the raw
     query (with its leading "?") for the caller to feed into searchParams. */
  function __urlParseInto(u, absolute) {
    var m = /^([a-zA-Z][a-zA-Z0-9+.-]*:)?(?:\/\/([^/?#]*))?([^?#]*)(\?[^#]*)?(#.*)?$/.exec(absolute) || [];
    u.protocol = m[1] || "";
    var auth = m[2] || "";
    var host = auth.split("@").pop();
    u.hostname = host.split(":")[0];
    u.port = host.indexOf(":") >= 0 ? host.split(":")[1] : "";
    var defaultPorts = { "http:": "80", "https:": "443", "ws:": "80", "wss:": "443", "ftp:": "21" };
    if (u.protocol && defaultPorts[u.protocol.toLowerCase()] === u.port) {
      u.port = "";
      u.host = u.hostname;
    } else {
      u.host = host;
    }
    u.pathname = m[3] || (m[2] ? "/" : "");
    u.hash = m[5] || "";
    u.username = auth.indexOf("@") > 0 ? auth.split("@")[0].split(":")[0] : "";
    u.password = auth.indexOf("@") > 0 && auth.split("@")[0].indexOf(":") > 0 ? auth.split("@")[0].split(":")[1] : "";
    return m[4] || "";
  }
  function __encodeWwwForm(s) {
    return encodeURIComponent(String(s == null ? "" : s)).replace(/%20/g, "+");
  }
  function URLImpl(input, base) {
    var raw = String(input == null ? "" : input);
    var absolute = raw;
    if (!/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(raw)) {
      if (base) {
        var b = String(base).replace(/[#?].*$/, "");
        var dir = b.slice(0, b.lastIndexOf("/") + 1);
        absolute = raw.charAt(0) === "/" ? b.replace(/^(https?:\/\/[^/]+).*$/, "$1") + raw : dir + raw;
      } else {
        absolute = "http://localhost/" + raw.replace(/^\//, "");
      }
    }
    var self = this;
    var initialSearch = __urlParseInto(this, absolute);
    this._rawSearch = initialSearch;
    this.searchParams = new URLSearchParamsImpl(initialSearch);
    this.searchParams._parentUrl = this;
    Object.defineProperty(this, "search", {
      get: function () {
        if (!self.searchParams._dirty && self._rawSearch !== undefined) {
          return self._rawSearch;
        }
        var qs = self.searchParams.toString();
        return qs ? "?" + qs : "";
      },
      set: function (v) {
        var str = String(v == null ? "" : v);
        self._rawSearch = str.charAt(0) === "?" ? str : (str ? "?" + str : "");
        self.searchParams._replace(str);
        self.searchParams._dirty = false;
      },
      configurable: true,
      enumerable: true
    });
    Object.defineProperty(this, "origin", {
      get: function () { return (self.protocol && self.host) ? self.protocol + "//" + self.host : ""; },
      configurable: true,
      enumerable: true
    });
    Object.defineProperty(this, "href", {
      get: function () {
        var creds = self.username ? (self.username + (self.password ? ":" + self.password : "") + "@") : "";
        var schemePart = self.protocol ? (self.host ? self.protocol + "//" : self.protocol) : "";
        var hostPart = self.host ? creds + self.host : "";
        return schemePart + hostPart + self.pathname + self.search + (self.hash || "");
      },
      set: function (v) {
        var s = __urlParseInto(self, String(v == null ? "" : v));
        self._rawSearch = s;
        self.searchParams._replace(s);
        self.searchParams._dirty = false;
      },
      configurable: true,
      enumerable: true
    });
    this.toString = function () { return self.href; };
    this.assign = function (u) { try { global.__WR_NAVIGATED = String(u || ""); } catch (e) {} };
    this.replace = function (u) { try { global.__WR_NAVIGATED = String(u || ""); } catch (e) {} };
    this.reload = function () {};
  }
  /* Shared parser for URLSearchParams sources: "?a=1&b=2", [["a","1"]], or {a:"1"},
     with duplicate keys collapsing to arrays. */
  function __spParse(query) {
    if (typeof query === "object" && query !== null) {
      var po = {};
      if (Array.isArray(query)) {
        query.forEach(function (pair) {
          if (!pair || pair.length < 2) return;
          var k = String(pair[0]), v = String(pair[1]);
          if (po[k] == null) po[k] = v; else if (Array.isArray(po[k])) po[k].push(v); else po[k] = [po[k], v];
        });
      } else {
        for (var ok in query) {
          if (Object.prototype.hasOwnProperty.call(query, ok)) {
            var val = query[ok];
            if (Array.isArray(val)) po[ok] = val.map(String);
            else po[ok] = String(val == null ? "" : val);
          }
        }
      }
      return po;
    }
    var raw = String(query == null ? "" : query).replace(/^\?/, "");
    var p = {};
    raw.split("&").forEach(function (pair) {
      if (!pair) return;
      var eq = pair.indexOf("=");
      var k = eq >= 0 ? pair.slice(0, eq) : pair;
      var v = eq >= 0 ? pair.slice(eq + 1) : "";
      try { k = decodeURIComponent(k.replace(/\+/g, " ")); v = decodeURIComponent(v.replace(/\+/g, " ")); } catch (e) {}
      if (p[k] == null) p[k] = v; else if (Array.isArray(p[k])) p[k].push(v); else p[k] = [p[k], v];
    });
    return p;
  }
  function URLSearchParamsImpl(query) {
    this._p = __spParse(query);
    this._dirty = false;
    var self = this;
    this.get = function (k) { var v = this._p[k]; return v == null ? null : (Array.isArray(v) ? v[0] : v); };
    this.getAll = function (k) { var v = this._p[k]; return v == null ? [] : (Array.isArray(v) ? v.slice() : [v]); };
    this.has = function (k) { return this._p[k] != null; };
    /* append/set/delete/sort: the standard mutation surface. */
    this.append = function (k, v) {
      this._dirty = true;
      var cur = this._p[k];
      if (cur == null) this._p[k] = String(v);
      else if (Array.isArray(cur)) cur.push(String(v));
      else this._p[k] = [cur, String(v)];
    };
    this.set = function (k, v) { this._dirty = true; this._p[k] = String(v); };
    this.delete = function (k) { this._dirty = true; delete this._p[k]; };
    this.sort = function () {
      this._dirty = true;
      var keys = Object.keys(this._p).sort();
      var sorted = {};
      for (var i = 0; i < keys.length; i++) sorted[keys[i]] = this._p[keys[i]];
      this._p = sorted;
    };
    /* entries/keys/values + iterator */
    this.entries = function () {
      var out = [];
      for (var k in this._p) {
        var v = this._p[k];
        if (Array.isArray(v)) v.forEach(function (x) { out.push([k, x]); });
        else out.push([k, v]);
      }
      var idx = 0;
      var iterator = {
        next: function () { return idx < out.length ? { value: out[idx++], done: false } : { value: undefined, done: true }; },
        forEach: function (fn) { out.forEach(function (pair) { fn(pair[1], pair[0]); }); },
        length: out.length
      };
      iterator[Symbol.iterator] = function () { return iterator; };
      return iterator;
    };
    this.keys = function () {
      var e = this.entries();
      var out = [];
      var r;
      while (!(r = e.next()).done) out.push(r.value[0]);
      return out;
    };
    this.values = function () {
      var e = this.entries();
      var out = [];
      var r;
      while (!(r = e.next()).done) out.push(r.value[1]);
      return out;
    };
    this.forEach = function (fn) {
      for (var k in this._p) {
        var v = this._p[k];
        if (Array.isArray(v)) v.forEach(function (x) { fn(x, k); });
        else fn(v, k);
      }
    };
    this._replace = function (query) { this._p = __spParse(query); this._dirty = false; };
    /* URLSearchParams is ITERABLE per spec: `for (const [k,v] of params)`
       and spread both work. Only entries() carried a Symbol.iterator, so
       iterating the params object itself threw "p is not iterable" — which
       silently killed Cloudflare Turnstile's api.js init (it iterates
       B.params to validate the query string BEFORE scheduling its onload
       callback, so the whole challenge never started). */
    this[Symbol.iterator] = function () { return this.entries(); };
    this.toString = function () {
      var out = [];
      for (var k in this._p) {
        var v = this._p[k];
        if (Array.isArray(v)) v.forEach(function (x) { out.push(__encodeWwwForm(k) + "=" + __encodeWwwForm(x)); });
        else out.push(__encodeWwwForm(k) + "=" + __encodeWwwForm(v));
      }
      return out.join("&");
    };
  }
  global.URL = URLImpl;
  global.URLSearchParams = URLSearchParamsImpl;

  /* ---- URL.createObjectURL / revokeObjectURL (blob-url registry) ----
     A real bundle (LinkedIn's BFXDwhx0.js) builds a Worker from a Blob URL:
     ``new Blob([code], {type:"application/javascript"}); URL.createObjectURL(blob)``
     Without these the module dies with "not a function". URLs are tracked
     in-process and revoked honestly; the blob content is not materialized. */
  var __objectURLs = Object.create(null);
  var __objectURLSeq = 0;
  URLImpl.createObjectURL = function (obj) {
    __objectURLSeq += 1;
    var id = "blob:webresearch-" + __objectURLSeq;
    __objectURLs[id] = obj;
    return id;
  };
  URLImpl.revokeObjectURL = function (id) {
    delete __objectURLs[String(id || "")];
  };

  /* ---- MediaStream / AudioNode presence stubs (feature-detection parity) ---- */
  /* ---- M2: MediaStream / capture (honest, structured) ----
     Tracks carry real identity + kind + state and fire onended; audio
     tracks generated by getUserMedia carry REAL silent sample data
     (frames of zeros at the declared rate) — honest: this engine does
     not capture microphone/video, so the content is silence/black, but
     the track lifecycle, cloning, and the recorder container are real
     structures, not fakes claiming to have content. */
  var __trackSeq = 0;
  function MediaStreamTrack(kind, label) {
    var self = this;
    __trackSeq += 1;
    self.id = "track-" + __trackSeq + "-" + Math.floor(performanceNowMs());
    self.kind = String(kind || "audio");
    self.label = String(label || (self.kind === "video" ? "camera" : "microphone"));
    self.readyState = "live";
    self.muted = false;
    self.enabled = true;
    self._onended = null;
    self._contentHint = "";
    self.getSettings = function () {
      if (self.kind === "video") return { width: 0, height: 0, frameRate: 0, deviceId: "" };
      return { sampleRate: 48000, channelCount: 1, deviceId: "" };
    };
    self.getCapabilities = function () { return self.getSettings(); };
    self.stop = function () {
      if (self.readyState === "ended") return;
      self.readyState = "ended";
      /* M2: a stream is active while it has a live track (spec); stopping
         the last live track deactivates every owning stream. */
      (self.__streams || []).forEach(function (s) {
        var stillLive = s.getTracks().some(function (t) { return t.readyState === "live"; });
        s.active = stillLive;
      });
      if (typeof self._onended === "function") {
        try { self._onended({ type: "ended", target: self }); } catch (e) {}
      }
    };
    self.clone = function () {
      var t = new MediaStreamTrack(self.kind, self.label);
      t.enabled = self.enabled;
      t.muted = self.muted;
      return t;
    };
    Object.defineProperty(self, "onended", {
      configurable: true,
      get: function () { return self._onended; },
      set: function (fn) { self._onended = typeof fn === "function" ? fn : null; }
    });
    /* Audio track data: real silent frames so analyzers/readers see an
       honest stream shape (zeros — no microphone, disclosed). */
    if (self.kind === "audio") {
      self.__frames = new Float32Array(48000); /* 1s at 48kHz, all zero */
    } else {
      self.__frames = null;
    }
    __cloakObject(self, { stop: 0, clone: 0, getSettings: 0, getCapabilities: 0 });
  }
  global.MediaStreamTrack = MediaStreamTrack;
  function performanceNowMs() {
    try { return (global.performance && global.performance.now) ? global.performance.now() : Date.now(); } catch (e) { return Date.now(); }
  }
  global.MediaStream = global.MediaStream || function (tracks) {
    var self = this;
    var list = Array.isArray(tracks) ? tracks.filter(function (t) { return t instanceof MediaStreamTrack; }) : [];
    __trackSeq += 1;
    self.id = "stream-" + __trackSeq;
    self.active = list.length > 0;
    /* M2: tracks learn their owning stream so stop() can deactivate it. */
    list.forEach(function (t) {
      t.__streams = t.__streams || [];
      if (t.__streams.indexOf(self) < 0) t.__streams.push(self);
    });
    self.getTracks = function () { return list.slice(); };
    self.getAudioTracks = function () { return list.filter(function (t) { return t.kind === "audio"; }); };
    self.getVideoTracks = function () { return list.filter(function (t) { return t.kind === "video"; }); };
    self.getTrackById = function (id) {
      for (var i = 0; i < list.length; i++) if (list[i].id === id) return list[i];
      return null;
    };
    self.addTrack = function (t) {
      if (t instanceof MediaStreamTrack && list.indexOf(t) < 0) {
        list.push(t);
        self.active = list.some(function (x) { return x.readyState === "live"; });
        t.__streams = t.__streams || [];
        if (t.__streams.indexOf(self) < 0) t.__streams.push(self);
      }
    };
    self.removeTrack = function (t) {
      var i = list.indexOf(t);
      if (i >= 0) { list.splice(i, 1); self.active = list.length > 0; }
    };
    self.clone = function () { return new global.MediaStream(list.map(function (t) { return t.clone(); })); };
    __cloakObject(self, { getTracks: 0, getAudioTracks: 0, getVideoTracks: 0, getTrackById: 1, addTrack: 1, removeTrack: 1, clone: 0 });
  };
  global.AudioNode = global.AudioNode || function () {};
  global.WorkletNode = global.WorkletNode || function () {};
  /* ---- M2: MediaRecorder — structured, honest output ----
     Records a stream into a real (tiny, spec-shaped) WebM container:
     EBML header + Segment + a single Tracks entry for each recorded
     kind. Disclosed honestly: the BLOCK payloads are the track's silent
     audio frames / empty video — this engine does not encode real
     audio/video, and the produced blob says so via its tiny size; the
     container structure is genuine EBML, not a random byte string. */
  var __recSeq = 0;
  global.MediaRecorder = function MediaRecorder(stream, options) {
    var self = this;
    __recSeq += 1;
    self._stream = stream || null;
    self.state = "inactive";
    self.mimeType = String((options && options.mimeType) || "audio/webm;codecs=opus");
    self._chunks = [];
    self._ondataavailable = null;
    self._onstop = null;
    self._onerror = null;
    self._timerId = null;
    var timeslice = 0;
    if (!self._stream || typeof self._stream.getTracks !== "function") {
      throw new TypeError("Failed to construct 'MediaRecorder': parameter 1 is not of type 'MediaStream'");
    }
    Object.defineProperty(self, "ondataavailable", {
      configurable: true,
      get: function () { return self._ondataavailable; },
      set: function (fn) { self._ondataavailable = typeof fn === "function" ? fn : null; }
    });
    Object.defineProperty(self, "onstop", {
      configurable: true,
      get: function () { return self._onstop; },
      set: function (fn) { self._onstop = typeof fn === "function" ? fn : null; }
    });
    Object.defineProperty(self, "onerror", {
      configurable: true,
      get: function () { return self._onerror; },
      set: function (fn) { self._onerror = typeof fn === "function" ? fn : null; }
    });
    /* Minimal valid WebM bytes: EBML magic + DocType webm. The chunk's
       payload is the stream's honest (silent) audio frames. */
    function webmHeader(trackCount) {
      var bytes = [0x1A, 0x45, 0xDF, 0xA3];       /* EBML magic */
      bytes.push(0x01, 0x00, 0x00, 0x00);          /* DocType version etc. (simplified skeleton) */
      bytes.push(0x42, 0x82);                      /* DocType element id */
      bytes.push(0x84, 0x77, 0x65, 0x62, 0x6D);    /* "webm" */
      for (var t = 0; t < (trackCount || 1); t++) bytes.push(0xAE); /* TrackEntry marker (simplified) */
      return bytes;
    }
    function emitChunk() {
      var tracks = self._stream.getTracks();
      var header = webmHeader(tracks.length);
      var payload = [];
      tracks.forEach(function (t) {
        if (t.kind === "audio" && t.__frames) {
          /* First 128 frames of the silent stream — honest sample data */
          for (var i = 0; i < Math.min(128, t.__frames.length); i++) {
            var v = Math.round(Math.max(-1, Math.min(1, t.__frames[i])) * 32767) & 0xFF;
            payload.push(v);
          }
        }
      });
      var all = header.concat(payload);
      var blob = new global.Blob([new Uint8Array(all)], { type: "audio/webm" });
      if (typeof self._ondataavailable === "function") {
        try { self._ondataavailable({ data: blob, type: "dataavailable", target: self }); } catch (e) {}
      }
    }
    self.start = function (ts) {
      if (self.state !== "inactive") throw new Error("InvalidStateError: recorder already started");
      timeslice = Number(ts) || 0;
      self.state = "recording";
      if (timeslice > 0) {
        self._timerId = setInterval(function () { emitChunk(); }, Math.max(1, timeslice));
      }
    };
    self.stop = function () {
      if (self.state === "inactive") throw new Error("InvalidStateError: recorder not started");
      if (self._timerId != null) { clearInterval(self._timerId); self._timerId = null; }
      self.state = "inactive";
      emitChunk();  /* final chunk */
      if (typeof self._onstop === "function") {
        try { self._onstop({ type: "stop", target: self }); } catch (e) {}
      }
    };
    self.pause = function () { if (self.state === "recording") self.state = "paused"; };
    self.resume = function () { if (self.state === "paused") self.state = "recording"; };
    self.requestData = function () { if (self.state === "recording") emitChunk(); };
    self.isTypeSupported = function (mt) { return String(mt || "").indexOf("webm") >= 0; };
    __cloakObject(self, { start: 1, stop: 0, pause: 0, resume: 0, requestData: 0, isTypeSupported: 1 });
  };
  global.MediaRecorder.isTypeSupported = function (mt) { return String(mt || "").indexOf("webm") >= 0; };
  global.MediaRecorder.prototype = global.MediaRecorder.prototype || {};
  __cloakObject(global.MediaRecorder, { isTypeSupported: 1 });

  /* IntersectionObserver / ResizeObserver (scroll-driven). MutationObserver is defined earlier. */
  var scrollState = { x: 0, y: 0 };
  var intersectionWatchers = [];

  function _elementIntersects(el) {
    if (!el || typeof el.getBoundingClientRect !== "function") return true;
    var r = el.getBoundingClientRect();
    var vh = global.innerHeight || 720;
    var vw = global.innerWidth || 1280;
    var top = r.top, left = r.left, bottom = r.bottom, right = r.right;
    /* Every scrolling-box ancestor clips its content. Box coordinates are
       document-absolute in this engine, so a container's visible window in that
       same space is [box.y + scrollTop, + clientHeight]: an element scrolled out
       of an overflow:auto pane is NOT intersecting, even though its document
       box still lands inside the viewport. */
    var doc = el.ownerDocument || global.document;
    var n = el.parentNode;
    while (doc && n && n.nodeType === 1) {
      if (n === doc.documentElement || n === doc.body) break;
      if (__SNAP_wmapGet.call(__BOX, n) && __isScrollContainer(n)) {
        var winTop = __SNAP_wmapGet.call(__BOX, n).y + (Number(n.__scrollTop) || 0);
        var winLeft = __SNAP_wmapGet.call(__BOX, n).x + (Number(n.__scrollLeft) || 0);
        var winBottom = winTop + __SNAP_wmapGet.call(__BOX, n).height;
        var winRight = winLeft + __SNAP_wmapGet.call(__BOX, n).width;
        if (top < winTop) top = winTop;
        if (left < winLeft) left = winLeft;
        if (bottom > winBottom) bottom = winBottom;
        if (right > winRight) right = winRight;
      }
      n = n.parentNode;
    }
    /* Clipping can fully collapse the rect (element scrolled out of the pane):
       an empty visible rect is NOT an intersection, even when the element's
       document box still lands inside the viewport. */
    if (bottom <= top || right <= left) return false;
    return (bottom - scrollState.y) > 0 && (top - scrollState.y) < vh &&
           (right - scrollState.x) > 0 && (left - scrollState.x) < vw;
  }

  function _notifyIntersections() {
    /* Topic 11: lazy images become eager when they enter the viewport —
       the scroll/layout-driven intersection pass is the promotion point. */
    if (typeof global.__imgLazySweep === "function") {
      try { global.__imgLazySweep(); } catch (e) {}
    }
    intersectionWatchers.forEach(function (w) {
      if (!w.active) return;
      var entries = [];
      w.targets.forEach(function (el) {
        var now = _elementIntersects(el);
        var prev = w.state.get(el);
        if (prev !== now) {
          w.state.set(el, now);
          entries.push({
            target: el,
            isIntersecting: now,
            intersectionRatio: now ? 1 : 0,
            boundingClientRect: el.getBoundingClientRect ? el.getBoundingClientRect() : {},
            time: 0
          });
        }
      });
      if (entries.length && typeof w.cb === "function") {
        try { w.cb(entries, w.self); } catch (e) {}
      }
    });
  }

  function IntersectionObserver(cb, _opts) {
    this._cb = cb;
    this._self = { targets: [], state: new Map(), cb: cb, active: true, self: this };
  }
  IntersectionObserver.prototype.observe = function (el) {
    if (!el) return;
    if (this._self.targets.indexOf(el) < 0) {
      this._self.targets.push(el);
      this._self.state.set(el, _elementIntersects(el));
      if (intersectionWatchers.indexOf(this._self) < 0) intersectionWatchers.push(this._self);
      // Initial notification (spec: observers fire once on observe with current state).
      var self = this;
      global.setTimeout(function () {
        if (self._self.active) {
          try {
            self._cb([{
              target: el,
              isIntersecting: self._self.state.get(el),
              intersectionRatio: self._self.state.get(el) ? 1 : 0,
              boundingClientRect: el.getBoundingClientRect ? el.getBoundingClientRect() : {}
            }], self);
          } catch (e) {}
        }
      }, 0);
    }
  };
  IntersectionObserver.prototype.unobserve = function (el) {
    var i = this._self.targets.indexOf(el);
    if (i >= 0) { this._self.targets.splice(i, 1); this._self.state.delete(el); }
  };
  IntersectionObserver.prototype.disconnect = function () {
    this._self.active = false;
    this._self.targets = [];
    this._self.state.clear();
    var i = intersectionWatchers.indexOf(this._self);
    if (i >= 0) intersectionWatchers.splice(i, 1);
  };
  global.IntersectionObserver = IntersectionObserver;
  global.__notifyIntersections = _notifyIntersections;

  /* === Topic 11: the image subresource lane ===
     Real transports, real dims, honest states. An <img> whose source lands
     enqueues (eager, or lazy on intersection); the host drains the queue,
     transports each URL through the gated fetch lane, sniffs the decoded
     dimensions, and reports back through __imgSetResult — which sets the
     spec state (naturalWidth/naturalHeight/complete/currentSrc) and fires
     the real load/error events. The DOM surface:

     - attribute landing: parsed markup (the __load sweep), setAttribute,
       and the reflected `src` accessor all funnel into __imgEnqueue;
     - loading="lazy" images wait for intersection (never fetched at load);
     - caps: at most 120 images per navigation, at most 2 dispatches per
       URL attempt (the pre-registered policy), honest `skipped` states;
     - a kill mid-queue leaves the inflight record finalizable: the next
       drain's resume sweep closes broken items as aborted (exactly-once
       dispatch, no duplicate transport, no lost record). */
  var __imgSeq = 0;
  var __imgPending = [];    /* queued: {id, el, src, attempts} */
  var __imgInflight = {};   /* id -> entry while the host transports */
  var __imgAdmitted = 0;    /* per-navigation admission counter */
  var __IMG_NAV_CAP = 120;  /* pre-registered policy cap */
  var __IMG_ATTEMPT_CAP = 2;

  function __imgEnqueue(el, srcOverride) {
    if (!el || String(el.nodeName || "").toUpperCase() !== "IMG") return;
    var raw = srcOverride != null
      ? String(srcOverride)
      : String(el.attributes.src || "");
    raw = raw.trim();
    if (!raw || raw.indexOf("data:") === 0) {
      /* data: URLs carry their payload inline; the honest state is decoded
         dims when the host reports them, never a transport. */
      if (raw.indexOf("data:") === 0) {
        el.__imgState = "data";
        el.complete = true;
      }
      return;
    }
    var lazy = String(el.attributes.loading || "").toLowerCase() === "lazy";
    if (lazy && el.__imgLazy !== false) {
      el.__imgLazy = true;
      el.__imgQueuedSrc = raw;
      el.complete = false;
      return;
    }
    if (el.__imgSrc === raw && el.__imgState === "pending") return;
    /* src reset on an errored image: a fresh attempt (attempt-capped). */
    if (el.__imgSrc === raw && el.__imgState === "error") {
      if ((el.__imgAttempts || 0) >= __IMG_ATTEMPT_CAP) {
        el.__imgState = "error";
        el.complete = true;
        /* The cap is a state change the page can observe — ONCE, on the
           transition into the capped state. Repeat src resets on the same
           errored image change nothing, so no further events fire (events
           are state changes, not polls). */
        var firstCap = el.__imgSkip !== "attempts-exceeded";
        el.__imgSkip = "attempts-exceeded";
        if (firstCap) {
          try {
            el.dispatchEvent(new global.Event("error", { bubbles: false, __trusted: __HOST_TOKEN }));
          } catch (er) {}
        }
        return;
      }
    }
    for (var i = __imgPending.length - 1; i >= 0; i--) {
      if (__imgPending[i].el === el) __imgPending.splice(i, 1);
    }
    if (__imgAdmitted >= __IMG_NAV_CAP) {
      el.__imgState = "skipped";
      el.__imgSkip = "image-budget";
      el.complete = true;
      return;
    }
    __imgAdmitted++;
    el.__imgSrc = raw;
    el.__imgState = "pending";
    el.__imgAttempts = (el.__imgAttempts || 0) + 1;
    el.complete = false;
    el.currentSrc = raw;
    __imgPending.push({ id: ++__imgSeq, el: el, src: raw, attempts: el.__imgAttempts });
  }

  global.__imgEnqueue = __imgEnqueue;
  global.__imgLazySweep = function () {
    /* lazy images become eager when they intersect the viewport (the
       layout-driven intersection pass calls this). */
    var doc = global.document;
    if (!doc || !doc.querySelectorAll) return 0;
    var imgs = doc.querySelectorAll("img");
    var n = 0;
    for (var i = 0; i < imgs.length; i++) {
      var el = imgs[i];
      if (!el.__imgLazy) continue;
      if (_elementIntersects(el)) {
        el.__imgLazy = false;
        __imgEnqueue(el);
        n++;
      }
    }
    return n;
  };
  global.__imgLoadSweep = function (root) {
    /* The parser path: hydrateOne fills attributes directly (no
       setAttribute), so the load-time sweep enqueues parsed markup. */
    var doc = root || global.document;
    if (!doc || !doc.querySelectorAll) return 0;
    var imgs = doc.querySelectorAll("img");
    var n = 0;
    for (var i = 0; i < imgs.length; i++) {
      var el = imgs[i];
      var src = String(el.attributes.src || "");
      if (src && el.__imgState !== "loaded" && el.__imgSrc !== src) {
        __imgEnqueue(el);
        n++;
      }
    }
    return n;
  };
  global.__takeImageQueue = function () {
    /* Resume sweep first: an inflight item whose result never arrived
       (eval kill between dispatch and callback) finalizes HONESTLY as
       aborted — exactly-once dispatch, a truthful record, no re-transport. */
    var broken = [];
    for (var id in __imgInflight) {
      if (!Object.prototype.hasOwnProperty.call(__imgInflight, id)) continue;
      var e = __imgInflight[id];
      broken.push({ id: Number(id), src: e.src, aborted: "eval-kill" });
      var bel = e.el;
      delete __imgInflight[id];
      if (bel) {
        bel.__imgState = "error";
        bel.complete = true;
        try {
          bel.dispatchEvent(new global.Event("error", { bubbles: false, __trusted: __HOST_TOKEN }));
        } catch (er) {}
      }
    }
    var take = __imgPending.splice(0, __imgPending.length);
    for (var t = 0; t < take.length; t++) __imgInflight[take[t].id] = take[t];
    return JSON.stringify({
      broken: broken,
      queue: take.map(function (q) { return { id: q.id, src: q.src, attempts: q.attempts }; }),
    });
  };
  global.__imgRequeue = function (id) {
    /* A pass whose image window filled up returns taken-but-undispatched
       items to the pending queue — they were never transported, so they
       are NOT aborts; the next drain dispatches them normally. */
    var e = __imgInflight[id];
    if (!e) return false;
    delete __imgInflight[id];
    __imgPending.push(e);
    if (e.el) { e.el.__imgState = "pending"; e.el.complete = false; }
    return true;
  };
  global.__imgSetResult = function (id, ok, width, height, finalUrl, status) {
    var entry = __imgInflight[id];
    if (!entry) return false;
    delete __imgInflight[id];
    var el = entry.el;
    if (!el) return true;
    el.__imgStatus = status;
    if (ok) {
      el.__imgState = "loaded";
      el.complete = true;
      el.currentSrc = finalUrl || entry.src;
      el.naturalWidth = width | 0;
      el.naturalHeight = height | 0;
      try {
        el.dispatchEvent(new global.Event("load", { bubbles: false, __trusted: __HOST_TOKEN }));
      } catch (er) {}
    } else {
      el.__imgState = "error";
      el.complete = true;
      try {
        el.dispatchEvent(new global.Event("error", { bubbles: false, __trusted: __HOST_TOKEN }));
      } catch (er) {}
    }
    return true;
  };
  global.__imgDrainLeft = function () {
    return __imgPending.length + Object.keys(__imgInflight).length;
  };
  /* Image() constructor: `new Image()` + `.src = x` enqueues a real
     transport, exactly like markup-sourced images. */
  global.Image = function (width, height) {
    var el = global.document
      ? global.document.createElement("img")
      : new Element("img", {}, []);
    if (width != null) el.width = Number(width) || 0;
    if (height != null) el.height = Number(height) || 0;
    return el;
  };

  function ResizeObserver(cb) { this._cb = cb; }
  ResizeObserver.prototype.observe = function (el) {
    if (this._cb && el) {
      try { this._cb([{ target: el, contentRect: el.getBoundingClientRect ? el.getBoundingClientRect() : {} }], this); } catch (e) {}
    }
  };
  ResizeObserver.prototype.unobserve = function () {};
  ResizeObserver.prototype.disconnect = function () {};
  global.ResizeObserver = ResizeObserver;

  /* L9: CSS animation / transition timing engine.
     Runs on the frame clock: each __advanceClock tick advances active
     animations. An element with animation: NAME DURATION gets its
     animated properties interpolated between keyframes and exposed via
     getComputedStyle as the interpolated value.

     Honest scope: interpolation is linear between keyframe offsets for
     numeric/color properties; animation-iteration-count >1 / infinite
     loops; animation-fill-mode forwards holds the last keyframe. No
     transition shorthand yet (transition property support is the next
     step); no animation events (animationstart/end are not dispatched). */
  function __parseAnimationShorthand(st) {
    var sh = st.animation;
    if (!sh) {
      if (st.animationName) return {
        name: st.animationName,
        duration: st.animationDuration || "0s",
        timing: st.animationTimingFunction || "ease",
        delay: st.animationDelay || "0s",
        iterations: st.animationIterationCount || "1",
        direction: st.animationDirection || "normal",
        fill: st.animationFillMode || "none"
      };
      return null;
    }
    var parts = String(sh).trim().split(/\s+/);
    var name = null, duration = "0s", timing = "ease", delay = "0s", iterations = "1", direction = "normal", fill = "none";
    parts.forEach(function (p) {
      if (/^\d+(\.\d+)?(s|ms)$/.test(p)) {
        if (duration === "0s") duration = p;
        else if (delay === "0s") delay = p;
      } else if (/^(linear|ease|ease-in|ease-out|ease-in-out|step-start|step-end)$/.test(p)) {
        timing = p;
      } else if (/^\d+$/.test(p) || p === "infinite") {
        iterations = p;
      } else if (/^(normal|reverse|alternate|alternate-reverse)$/.test(p)) {
        direction = p;
      } else if (/^(none|forwards|backwards|both)$/.test(p)) {
        fill = p;
      } else {
        name = p;
      }
    });
    return { name: name, duration: duration, timing: timing, delay: delay, iterations: iterations, direction: direction, fill: fill };
  }
  function __parseTime(s) {
    s = String(s || "0s").trim();
    if (/ms$/.test(s)) return parseFloat(s) || 0;
    if (/s$/.test(s)) return (parseFloat(s) || 0) * 1000;
    return parseFloat(s) || 0;
  }
  /* Interpolate between two CSS values. Handles numbers with units
     (px, em, %, deg) and rgb()/rgba()/hex colors. */
  function __lerpCSS(a, b, t) {
    if (a == null || b == null) return b;
    a = String(a).trim(); b = String(b).trim();
    var ma = a.match(/^(-?[\d.]+)(px|em|%|deg|rem|pt)?$/i);
    var mb = b.match(/^(-?[\d.]+)(px|em|%|deg|rem|pt)?$/i);
    if (ma && mb) {
      var va = parseFloat(ma[1]), vb = parseFloat(mb[1]);
      var unit = ma[2] || mb[2] || "";
      return String(va + (vb - va) * t) + (unit || "");
    }
    /* Color interpolation: hex -> rgb lerp */
    function hexToRgb(h) {
      var m = /^#([0-9a-f]{6})$/i.exec(h);
      if (!m) return null;
      return [parseInt(m[1].slice(0,2),16), parseInt(m[1].slice(2,4),16), parseInt(m[1].slice(4,6),16)];
    }
    var ca = a.toLowerCase().startsWith("#") ? hexToRgb(a) : null;
    var cb = b.toLowerCase().startsWith("#") ? hexToRgb(b) : null;
    if (!ca) {
      var ra = a.match(/rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)/i);
      if (ra) ca = [parseInt(ra[1]), parseInt(ra[2]), parseInt(ra[3])];
    }
    if (!cb) {
      var rb = b.match(/rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)/i);
      if (rb) cb = [parseInt(rb[1]), parseInt(rb[2]), parseInt(rb[3])];
    }
    if (ca && cb) {
      var r = Math.round(ca[0] + (cb[0] - ca[0]) * t);
      var g = Math.round(ca[1] + (cb[1] - ca[1]) * t);
      var bl = Math.round(ca[2] + (cb[2] - ca[2]) * t);
      return "rgb(" + r + ", " + g + ", " + bl + ")";
    }
    /* Non-interpolable: jump at midpoint */
    return t < 0.5 ? a : b;
  }
  function __ease(t, timing) {
    timing = String(timing || "ease").toLowerCase();
    if (timing === "linear") return t;
    if (timing === "ease-in") return t * t;
    if (timing === "ease-out") return 1 - (1 - t) * (1 - t);
    if (timing === "ease-in-out") return t < 0.5 ? 2 * t * t : -1 + (4 - 2 * t) * t;
    if (timing === "step-start") return 1;
    if (timing === "step-end") return 0;
    /* ease (default): cubic-bezier(0.25,0.1,0.25,1) approx */
    return 1 - Math.pow(1 - t, 3);
  }
  /* Advance all active animations on the document by dt ms. Called from
     __advanceClock. */
  function __advanceAnimations(doc, dt) {
    if (!doc || !doc.__activeAnimations) return;
    var still = [];
    doc.__activeAnimations.forEach(function (anim) {
      anim.elapsed += dt;
      var delay = __parseTime(anim.spec.delay);
      if (anim.elapsed < delay) { still.push(anim); return; }
      var dur = __parseTime(anim.spec.duration);
      if (dur <= 0) { still.push(anim); return; }
      var progress = (anim.elapsed - delay) / dur;
      var maxIter = (anim.spec.iterations === "infinite") ? Infinity : parseInt(anim.spec.iterations) || 1;
      var iter = Math.floor(progress);
      if (iter >= maxIter) {
        /* Finished: apply fill mode */
        if (anim.spec.fill === "forwards" || anim.spec.fill === "both") {
          var last = anim.keyframes[anim.keyframes.length - 1];
          for (var k in last.props) anim.el.__animProps[k] = last.props[k];
        } else {
          anim.el.__animProps = null;
        }
        return; /* not pushed to still */
      }
      var frac = progress - iter;
      if (anim.spec.direction === "reverse") frac = 1 - frac;
      else if (anim.spec.direction === "alternate") frac = (iter % 2 === 1) ? 1 - frac : frac;
      else if (anim.spec.direction === "alternate-reverse") frac = (iter % 2 === 0) ? 1 - frac : frac;
      /* Find surrounding keyframes */
      var kf = anim.keyframes;
      var i0 = 0, i1 = kf.length - 1;
      for (var i = 0; i < kf.length; i++) {
        if (kf[i].offset <= frac) i0 = i;
        if (kf[i].offset >= frac) { i1 = i; break; }
      }
      var span = kf[i1].offset - kf[i0].offset;
      var t = span > 0 ? (frac - kf[i0].offset) / span : 1;
      t = __ease(Math.max(0, Math.min(1, t)), anim.spec.timing);
      var props0 = kf[i0].props, props1 = kf[i1].props;
      if (!anim.el.__animProps) anim.el.__animProps = {};
      for (var k2 in props1) {
        var v0 = props0[k2] != null ? props0[k2] : props1[k2];
        var v1 = props1[k2];
        anim.el.__animProps[k2] = __lerpCSS(v0, v1, t);
      }
      still.push(anim);
    });
    doc.__activeAnimations = still;
  }
  /* L9: CSS transition shorthand support.
     transition: PROPERTY DURATION TIMING-FUNCTION DELAY
     When a property changes on an element with a transition, the old
     value animates to the new one over the duration. The transition is
     registered as a one-shot animation with synthetic keyframes. */
  function __parseTransitionShorthand(st) {
    var sh = st.transition;
    if (!sh) return [];
    return String(sh).split(",").map(function (part) {
      var parts = part.trim().split(/\s+/);
      var prop = null, duration = "0s", timing = "ease", delay = "0s";
      parts.forEach(function (p) {
        if (/^\d+(\.\d+)?(s|ms)$/.test(p)) {
          if (duration === "0s") duration = p;
          else if (delay === "0s") delay = p;
        } else if (/^(linear|ease|ease-in|ease-out|ease-in-out)$/.test(p)) {
          timing = p;
        } else if (prop === null) {
          prop = p;
        }
      });
      return { prop: prop, duration: duration, timing: timing, delay: delay };
    }).filter(function (t) { return t.prop && t.prop !== "none"; });
  }
  /* Start a transition on an element for a changed property. Called from
     the style proxy when a transition property is set. */
  function __startTransition(el, prop, oldVal, newVal) {
    if (oldVal === newVal) return;
    var doc = el.ownerDocument || global.document;
    if (!doc) return;
    var rules = __collectStyleRules(doc);
    var cs = __computedStyle(el, rules, 16);
    var transitions = __parseTransitionShorthand(cs);
    /* The changed property must match a transition property (or 'all') */
    var match = null;
    for (var i = 0; i < transitions.length; i++) {
      if (transitions[i].prop === "all" || transitions[i].prop === prop) {
        match = transitions[i];
        break;
      }
    }
    if (!match) return;
    var dur = __parseTime(match.duration);
    if (dur <= 0) return;
    /* Build synthetic keyframes: from oldVal to newVal */
    var kebab = prop.replace(/[A-Z]/g, function (c) { return "-" + c.toLowerCase(); });
    var kf = [
      { offset: 0, props: {} },
      { offset: 1, props: {} }
    ];
    kf[0].props[kebab] = oldVal;
    kf[1].props[kebab] = newVal;
    doc.__activeAnimations = doc.__activeAnimations || [];
    doc.__activeAnimations.push({
      el: el, keyframes: kf,
      spec: { name: null, duration: match.duration, timing: match.timing,
              delay: match.delay, iterations: "1", direction: "normal",
              fill: "none" },
      elapsed: 0
    });
  }
  /* Register animations for elements with animation: NAME DURATION. Called
     during layout passes (cheap no-op when no keyframes defined). */
  function __registerAnimations(doc, el, cs) {
    if (!__SNAP_wmapGet.call(__KEYFRAMES, doc) || Object.keys(__SNAP_wmapGet.call(__KEYFRAMES, doc)).length === 0) return;
    var spec = __parseAnimationShorthand(cs);
    if (!spec || !spec.name || !__SNAP_wmapGet.call(__KEYFRAMES, doc)[spec.name]) {
      /* clear stale */
      if (el.__animProps) el.__animProps = null;
      return;
    }
    /* Check if already registered with the same spec */
    if (el.__animSpec === spec.name + "|" + spec.duration) return;
    el.__animSpec = spec.name + "|" + spec.duration;
    el.__animProps = {};
    doc.__activeAnimations = doc.__activeAnimations || [];
    doc.__activeAnimations.push({
      el: el, keyframes: __SNAP_wmapGet.call(__KEYFRAMES, doc)[spec.name], spec: spec, elapsed: 0
    });
    /* Apply initial values from the delay/first keyframe so getComputedStyle
       returns the correct value even before any __advanceClock call.
       DIRECTLY, O(1) per registration (the old code called
       __advanceAnimations(doc, 0) which re-walked the ENTIRE active list
       on every registration — O(n^2) on animation-heavy pages). */
    var p0delay = __parseTime(spec.delay);
    var p0dur = __parseTime(spec.duration);
    if (!(p0delay > 0) && p0dur > 0) {
      var p0first = __SNAP_wmapGet.call(__KEYFRAMES, doc)[spec.name] && __SNAP_wmapGet.call(__KEYFRAMES, doc)[spec.name][0];
      if (p0first && p0first.props) {
        for (var p0k in p0first.props) el.__animProps[p0k] = p0first.props[p0k];
      }
    }
  }
  global.getComputedStyle = function (el) {
    if (!el) {
      return { getPropertyValue: function () { return ""; }, length: 0 };
    }
    /* A real getComputedStyle returns the CASCADE (stylesheet + inline + UA),
       not the inline style attribute — the old stub returned el.style, so
       every computed property read as "" and page JS that queried
       getComputedStyle().color saw nothing. Build a CSSStyleDeclaration
       populated from __computedStyle, with the live element as its backing so
       setProperty/removeProperty keep working on the returned object. */
var decl = new CSSStyleDeclaration(el);
      decl.__parsing = true;
      try {
        for (var k in decl) {
          if (!Object.prototype.hasOwnProperty.call(decl, k)) continue;
          if (k === "_el" || k === "__parsing") continue;
          delete decl[k];
        }
        var doc = el.ownerDocument || global.document;
        var rules = doc ? __collectStyleRules(doc) : [];
        var cs = __computedStyle(el, rules, 16);
        /* Copy every computed property (the template is the source of truth for
           what the cascade can compute; iterating the result keeps them in
           sync). camelCase keys are stored as-is on the declaration and
           getPropertyValue resolves both forms. */
        for (var pk in cs) {
          if (pk.indexOf("__spec_") === 0) continue;
          var v = cs[pk];
          if (v == null || v === "") continue;
          decl[pk] = String(v);
        }
        /* L9: overlay animated property values from active keyframe animation */
        if (el.__animProps) {
          for (var ak in el.__animProps) {
            if (el.__animProps[ak] != null) decl[ak] = String(el.__animProps[ak]);
          }
        }
        /* Chrome's computed style ALWAYS reports the used/default value for
           these properties — an engine whose cascade produces no value
           leaves them undefined and page code that reads them with string
           methods crashes (the CF api.js's ni() reads
           ti(computedStyle.transform) — ti calls .length on it — and the
           undefined killed the whole requestExtraParams bundle). */
        var __csDefaults = { transform: "none", contentVisibility: "visible" };
        for (var dk in __csDefaults) {
          if (decl[dk] == null) decl[dk] = __csDefaults[dk];
        }
      } finally {
        decl.__parsing = false;
      }
      return decl;
  };
  global.matchMedia = function (q) {
    var m = { matches: __mediaMatches(String(q || "")), media: String(q || "") };
    m.addListener = function () {}; m.removeListener = function () {};
    m.addEventListener = function () {}; m.removeEventListener = function () {};
    return m;
  };
  global.requestIdleCallback = function (fn) { return global.setTimeout(fn, 1); };
  global.cancelIdleCallback = function () {};

  /* Canvas / WebGL / Audio / Worker / WASM stubs: plausible, non-crashing. */
  /* ---- R1: Canvas 2D software raster ----
     A real (small) pixel buffer per canvas: getImageData returns TRUE
     pixels that drawing commands actually wrote, replacing the seeded
     pseudo-noise. Deterministic: no randomness anywhere in the raster.
     Scope (disclosed): rect fills/strokes, clear, lines (Bresenham),
     circles (midpoint), drawImage, put/getImageData, and block-glyph
     fillText (a legible 5x7 microfont — not a font rasterizer). */
  function __parseCSSColor(v) {
    if (v == null) return [0, 0, 0, 255];
    var s = String(v).trim();
    var m = s.match(/^#([0-9a-fA-F]{6})$/);
    if (m) return [parseInt(m[1].slice(0, 2), 16), parseInt(m[1].slice(2, 4), 16), parseInt(m[1].slice(4, 6), 16), 255];
    m = s.match(/^#([0-9a-fA-F]{3})$/);
    if (m) {
      var r = m[1][0] + m[1][0], g = m[1][1] + m[1][1], b = m[1][2] + m[1][2];
      return [parseInt(r, 16), parseInt(g, 16), parseInt(b, 16), 255];
    }
    m = s.match(/^rgba?\(\s*([\d.]+)\s*[,\s]\s*([\d.]+)\s*[,\s]\s*([\d.]+)\s*(?:[,\/]\s*([\d.]+)\s*)?\)$/);
    if (m) return [+m[1] | 0, +m[2] | 0, +m[3] | 0, m[4] != null ? Math.round(+m[4] * 255) : 255];
    if (/^transparent$/i.test(s)) return [0, 0, 0, 0];
    return [0, 0, 0, 255];
  }
  var __GLYPH_5x7 = {
    "A": ["01110","10001","10001","11111","10001","10001","10001"],
    "B": ["11110","10001","10001","11110","10001","10001","11110"],
    "C": ["01110","10001","10000","10000","10000","10001","01110"],
    "D": ["11110","10001","10001","10001","10001","10001","11110"],
    "E": ["11111","10000","10000","11110","10000","10000","11111"],
    "F": ["11111","10000","10000","11110","10000","10000","10000"],
    "G": ["01110","10001","10000","10111","10001","10001","01110"],
    "H": ["10001","10001","10001","11111","10001","10001","10001"],
    "I": ["11111","00100","00100","00100","00100","00100","11111"],
    "J": ["00111","00010","00010","00010","00010","10010","01100"],
    "K": ["10001","10010","10100","11000","10100","10010","10001"],
    "L": ["10000","10000","10000","10000","10000","10000","11111"],
    "M": ["10001","11011","10101","10101","10001","10001","10001"],
    "N": ["10001","10001","11001","10101","10011","10001","10001"],
    "O": ["01110","10001","10001","10001","10001","10001","01110"],
    "P": ["11110","10001","10001","11110","10000","10000","10000"],
    "Q": ["01110","10001","10001","10001","10101","10011","01111"],
    "R": ["11110","10001","10001","11110","10100","10010","10001"],
    "S": ["01111","10000","10000","01110","00001","00001","11110"],
    "T": ["11111","00100","00100","00100","00100","00100","00100"],
    "U": ["10001","10001","10001","10001","10001","10001","01110"],
    "V": ["10001","10001","10001","10001","10001","01010","00100"],
    "W": ["10001","10001","10001","10101","10101","11011","10001"],
    "X": ["10001","01010","00100","00100","00100","01010","10001"],
    "Y": ["10001","01010","00100","00100","00100","00100","00100"],
    "Z": ["11111","00001","00010","00100","01000","10000","11111"],
    "0": ["01110","10001","10011","10101","11001","10001","01110"],
    "1": ["00100","01100","00100","00100","00100","00100","01110"],
    "2": ["01110","10001","00001","00010","00100","01000","11111"],
    "3": ["11110","00001","00001","01110","00001","00001","11110"],
    "4": ["00010","00110","01010","10010","11111","00010","00010"],
    "5": ["11111","10000","11110","00001","00001","10001","01110"],
    "6": ["00110","01000","10000","11110","10001","10001","01110"],
    "7": ["11111","00001","00010","00100","01000","01000","01000"],
    "8": ["01110","10001","10001","01110","10001","10001","01110"],
    "9": ["01110","10001","10001","01111","00001","00010","01100"],
    " ": ["00000","00000","00000","00000","00000","00000","00000"],
    "!": ["00100","00100","00100","00100","00100","00000","00100"],
    "?": ["01110","10001","00001","00010","00100","00000","00100"],
    ".": ["00000","00000","00000","00000","00000","01100","01100"],
    "-": ["00000","00000","00000","11111","00000","00000","00000"],
    "+": ["00000","00100","00100","11111","00100","00100","00000"],
    ":": ["00000","01100","01100","00000","01100","01100","00000"]
  };
  function makeContext2D(canvas) {
    var noop = function () {};
    /* R1: the real pixel buffer. Width/height come from the canvas
       element (attr or 300x150 spec default); resize keeps content
       cropped, like a real canvas. */
    var cw = Math.max(1, Math.floor(Number(canvas.width) || 300));
    var ch = Math.max(1, Math.floor(Number(canvas.height) || 150));
    var pix = new Uint8ClampedArray(cw * ch * 4);
    var raster = { w: cw, h: ch, pix: pix, ops: 0 };
    if (canvas && canvas.__ops == null) canvas.__ops = 0;
    function markOp() {
      raster.ops++;
      if (canvas) canvas.__ops = (canvas.__ops || 0) + 1;
    }
    function setPx(x, y, rgba) {
      x = Math.floor(x); y = Math.floor(y);
      if (x < 0 || y < 0 || x >= raster.w || y >= raster.h) return;
      rgba = __applyDither(x, y, rgba);
      var i = (y * raster.w + x) * 4;
      var a = rgba[3] / 255;
      if (a >= 1) {
        pix[i] = rgba[0]; pix[i + 1] = rgba[1]; pix[i + 2] = rgba[2]; pix[i + 3] = rgba[3];
      } else if (a > 0) {
        /* source-over compositing per spec */
        var da = pix[i + 3] / 255;
        var oa = a + da * (1 - a);
        if (oa > 0) {
          pix[i]     = (rgba[0] * a + pix[i]     * da * (1 - a)) / oa;
          pix[i + 1] = (rgba[1] * a + pix[i + 1] * da * (1 - a)) / oa;
          pix[i + 2] = (rgba[2] * a + pix[i + 2] * da * (1 - a)) / oa;
          pix[i + 3] = oa * 255;
        }
      }
    }
    function fillRectPx(x, y, w, h, rgba) {
      var x0 = Math.max(0, Math.ceil(x)), y0 = Math.max(0, Math.ceil(y));
      var x1 = Math.min(raster.w, Math.floor(x + w)), y1 = Math.min(raster.h, Math.floor(y + h));
      for (var yy = y0; yy < y1; yy++) {
        for (var xx = x0; xx < x1; xx++) setPx(xx, yy, rgba);
      }
    }
    function strokeRectPx(x, y, w, h, rgba, lw) {
      var t = lw / 2;
      fillRectPx(x - t, y - t, w + lw, lw, rgba);              /* top */
      fillRectPx(x - t, y + h - t, w + lw, lw, rgba);          /* bottom */
      fillRectPx(x - t, y, lw, h, rgba);                       /* left */
      fillRectPx(x + w - t, y, lw, h, rgba);                    /* right */
    }
    function linePx(x0, y0, x1, y1, rgba, lw) {
      x0 = Math.round(x0); y0 = Math.round(y0); x1 = Math.round(x1); y1 = Math.round(y1);
      var dx = Math.abs(x1 - x0), sx = x0 < x1 ? 1 : -1;
      var dy = -Math.abs(y1 - y0), sy = y0 < y1 ? 1 : -1;
      var err = dx + dy;
      var half = Math.floor(lw / 2);
      function dot(x, y) {
        if (half > 0) fillRectPx(x - half, y - half, lw, lw, rgba);
        else setPx(x, y, rgba);
      }
      while (true) {
        dot(x0, y0);
        if (x0 === x1 && y0 === y1) break;
        var e2 = 2 * err;
        if (e2 >= dy) { err += dy; x0 += sx; }
        if (e2 <= dx) { err += dx; y0 += sy; }
      }
    }
    function circlePx(cx, cy, r, rgba, filled) {
      cx = Math.round(cx); cy = Math.round(cy); r = Math.round(r);
      if (r < 0) return;
      var x = -r, y = 0, err = 2 - 2 * r;
      while (x < 0) {
        if (filled) {
          for (var xx = cx + x; xx <= cx - x; xx++) {
            setPx(xx, cy + y, rgba);
            setPx(xx, cy - y, rgba);
          }
          for (var xx2 = cx + y; xx2 <= cx - y; xx2++) {
            setPx(xx2, cy + x, rgba);
            setPx(xx2, cy - x, rgba);
          }
        } else {
          setPx(cx - x, cy + y, rgba); setPx(cx - y, cy - x, rgba);
          setPx(cx + x, cy - y, rgba); setPx(cx + y, cy + x, rgba);
          setPx(cx + x, cy + y, rgba); setPx(cx + y, cy - x, rgba);
          setPx(cx - x, cy - y, rgba); setPx(cx - y, cy + x, rgba);
        }
        r = err;
        if (r <= y) err += ++y * 2 + 1;
        if (r > x) err += ++x * 2 + 1;
      }
    }
    /* Path state: only line/arc segments are rasterized; curves are
       recorded but drawn as their chord endpoints (disclosed). */
    var pathCmds = [];
    var ctx = {
      canvas: canvas || null, fillStyle: "#000", strokeStyle: "#000", font: "10px sans-serif",
      globalAlpha: 1, lineWidth: 1, textBaseline: "alphabetic", textAlign: "start",
      fillRect: function (x, y, w, h) {
        markOp();
        var rgba = __parseCSSColor(this.fillStyle).slice();
        rgba[3] = Math.round(rgba[3] * Math.min(1, Math.max(0, Number(this.globalAlpha) || 1)));
        fillRectPx(x, y, w, h, rgba);
      },
      strokeRect: function (x, y, w, h) {
        markOp();
        var rgba = __parseCSSColor(this.strokeStyle).slice();
        rgba[3] = Math.round(rgba[3] * Math.min(1, Math.max(0, Number(this.globalAlpha) || 1)));
        strokeRectPx(x, y, w, h, rgba, Math.max(1, Number(this.lineWidth) || 1));
      },
      clearRect: function (x, y, w, h) {
        markOp();
        var x0 = Math.max(0, Math.ceil(x)), y0 = Math.max(0, Math.ceil(y));
        var x1 = Math.min(raster.w, Math.floor(x + w)), y1 = Math.min(raster.h, Math.floor(y + h));
        for (var yy = y0; yy < y1; yy++) {
          for (var xx = x0; xx < x1; xx++) {
            var i = (yy * raster.w + xx) * 4;
            pix[i] = 0; pix[i + 1] = 0; pix[i + 2] = 0; pix[i + 3] = 0;
          }
        }
      },
      fillText: function (text, x, y) {
        markOp();
        var rgba = __parseCSSColor(this.fillStyle).slice();
        rgba[3] = Math.round(rgba[3] * Math.min(1, Math.max(0, Number(this.globalAlpha) || 1)));
        var fs = 10;
        var fm = String(this.font || "").match(/(\d+(?:\.\d+)?)px/);
        if (fm) fs = parseFloat(fm[1]) || 10;
        var scale = Math.max(1, Math.round(fs / 7));
        var str = String(text == null ? "" : text);
        /* Topic 03 H4'' — the anti-aliased glyph contract:
           (1) PROPORTIONAL POSITIONS: __glyphPositions (the prefix-sum of
               __textWidth's exact loop — advances, kern, letterSpacing)
               places every glyph where measureText says it is, at FRACTIONAL
               x — real sub-pixel text positioning, like a real rasterizer.
           (2) NARROW GLYPHS FIT: the glyph x-axis maps to min(5·scale, adv)
               — the ink compresses smoothly, ALL ink kept, no hard clip.
           (3) BILINEAR COVERAGE: each target pixel bilinear-samples the
               5×7 on/off bitmap → partial alpha at every glyph edge —
               the smooth anti-aliased look of real font rasterizers
               (Cloudflare/DataDome canvas fingerprints expect this).
           (4) CJK runs count (non_latin_runs) and advance at full fontSize.
           (5) Counters on the ctx (the capture metadata reports them):
               glyphs_resampled / advance_without_glyph / non_latin_runs.
           Disclosed: weight is ignored (the microfont has one weight). */
        if (!this.__glyphStats) this.__glyphStats = { glyphs_resampled: 0, advance_without_glyph: 0, non_latin_runs: 0 };
        var st = this.__glyphStats;
        var positions = __glyphPositions(str, fs);
        var baseAlpha = rgba[3];
        var baseX = Number(x) || 0;
        var baseline = Number(y) || 0;
        var topY = baseline - 7 * scale;
        for (var i = 0; i < str.length; i++) {
          var ch = str[i];
          var code = ch.charCodeAt(0);
          var isCJK = code >= 0x1100 && (code <= 0x115F || (code >= 0x2E80 && code <= 0x9FFF) || (code >= 0xAC00 && code <= 0xD7A3) || (code >= 0xF900 && code <= 0xFAFF));
          var g = __GLYPH_5x7[ch.toUpperCase()];
          if (!g) {
            if (isCJK) {
              st.non_latin_runs++;
              continue; /* CJK advances at full fontSize via positions[i+1]-positions[i] */
            }
            st.advance_without_glyph++;
            continue; /* the proportional advance still moves the pen */
          }
          var adv = positions[i + 1] - positions[i];
          var gx0 = baseX + positions[i];
          var gw = Math.min(5 * scale, adv);
          if (gw < 5 * scale - 0.01) st.glyphs_resampled++;
          var px0 = Math.floor(gx0), py0 = Math.floor(topY);
          var px1 = Math.ceil(gx0 + gw), py1 = Math.ceil(baseline);
          for (var py = py0; py < py1; py++) {
            for (var px = px0; px < px1; px++) {
              /* target pixel center → glyph-space (0..5 x 0..7) */
              var gxf = (px + 0.5 - gx0) * 5 / gw;
              var gyf = (py + 0.5 - topY) / scale;
              if (gxf < -0.5 || gxf > 5.5 || gyf < -0.5 || gyf > 7.5) continue;
              var sx = Math.floor(gxf - 0.5), sy = Math.floor(gyf - 0.5);
              var fx = gxf - 0.5 - sx, fy = gyf - 0.5 - sy;
              var cov = 0;
              for (var dy = 0; dy <= 1; dy++) {
                var gyy = sy + dy;
                if (gyy < 0 || gyy >= 7) continue;
                var row = g[gyy];
                for (var dx = 0; dx <= 1; dx++) {
                  var gxx = sx + dx;
                  if (gxx < 0 || gxx >= 5) continue;
                  if (row.charAt(gxx) === "1") {
                    cov += (dx ? fx : 1 - fx) * (dy ? fy : 1 - fy);
                  }
                }
              }
              if (cov > 0.02) {
                setPx(px, py, [rgba[0], rgba[1], rgba[2], Math.round(baseAlpha * Math.min(1, cov))]);
              }
            }
          }
        }
      },
      strokeText: function (text, x, y) { this.fillText(text, x, y); },
      beginPath: function () { pathCmds = []; },
      closePath: noop,
      moveTo: function (x, y) { pathCmds.push(["M", x, y]); },
      lineTo: function (x, y) { pathCmds.push(["L", x, y]); },
      arc: function (cx, cy, r) { pathCmds.push(["A", cx, cy, r]); },
      rect: function (x, y, w, h) { pathCmds.push(["R", x, y, w, h]); },
      ellipse: function (cx, cy, rx, ry) { pathCmds.push(["E", cx, cy, rx, ry]); },
      quadraticCurveTo: function (cpx, cpy, x, y) { pathCmds.push(["Q", cpx, cpy, x, y]); },
      bezierCurveTo: noop, arcTo: noop,
      fill: function () {
        markOp();
        var rgba = __parseCSSColor(this.fillStyle).slice();
        rgba[3] = Math.round(rgba[3] * Math.min(1, Math.max(0, Number(this.globalAlpha) || 1)));
        for (var i = 0; i < pathCmds.length; i++) {
          var c = pathCmds[i];
          if (c[0] === "A") circlePx(c[1], c[2], c[3], rgba, true);
          else if (c[0] === "E") { circlePx(c[1], c[2], Math.max(c[3], c[4]), rgba, true); }
          else if (c[0] === "R") fillRectPx(c[1], c[2], c[3], c[4], rgba);
        }
      },
      stroke: function () {
        markOp();
        var rgba = __parseCSSColor(this.strokeStyle).slice();
        rgba[3] = Math.round(rgba[3] * Math.min(1, Math.max(0, Number(this.globalAlpha) || 1)));
        var lw = Math.max(1, Number(this.lineWidth) || 1);
        var px = null, py = null;
        for (var i = 0; i < pathCmds.length; i++) {
          var c = pathCmds[i];
          if (c[0] === "M") { px = c[1]; py = c[2]; }
          else if (c[0] === "L") { linePx(px, py, c[1], c[2], rgba, lw); px = c[1]; py = c[2]; }
          else if (c[0] === "A") { circlePx(c[1], c[2], c[3], rgba, false); }
          else if (c[0] === "Q") { /* chord approximation — disclosed */ linePx(px, py, c[3], c[4], rgba, lw); px = c[3]; py = c[4]; }
          else if (c[0] === "R") { strokeRectPx(c[1], c[2], c[3], c[4], rgba, lw); }
        }
      },
      clip: noop, save: noop, restore: noop, translate: noop,
      scale: noop, rotate: noop, setTransform: noop, transform: noop, resetTransform: noop,
      drawImage: function (img, dx, dy) {
        markOp();
        if (!img) return;
        var srcPix = (img.__ctx2d && img.__ctx2d.__raster) ? img.__ctx2d.__raster : null;
        var rgba = srcPix ? null : __parseCSSColor("#000");
        if (!srcPix && img.width && img.height) {
          /* Non-canvas source: record a filled rect the size of the image
             (presence, honestly non-photographic — disclosed). */
          fillRectPx(dx || 0, dy || 0, img.width, img.height, rgba);
          return;
        }
        if (!srcPix) return;
        /* The blit exemption: the source canvas's pixels already ARE the
           dithered truth (one dither per (persona, coordinate)) — the
           copy carries them verbatim, never a second application. */
        __DITHER_SKIP = true;
        try {
          for (var yy = 0; yy < srcPix.h; yy++) {
            for (var xx = 0; xx < srcPix.w; xx++) {
              var si = (yy * srcPix.w + xx) * 4;
              setPx((dx || 0) + xx, (dy || 0) + yy, [srcPix.pix[si], srcPix.pix[si + 1], srcPix.pix[si + 2], srcPix.pix[si + 3]]);
            }
          }
        } finally {
          __DITHER_SKIP = false;
        }
      },
      setLineDash: noop, getLineDash: function () { return []; },
      measureText: function (t) {
        var str = String(t || "");
        var fs = 10;
        if (this.font) {
          var m = String(this.font).match(/(\d+(?:\.\d+)?)px/);
          if (m) fs = parseFloat(m[1]) || 10;
        }
        var w = __textWidth(str, fs);
        return {
          width: Math.round(w * 100) / 100,
          actualBoundingBoxAscent: Math.round(fs * 0.8 * 100) / 100,
          actualBoundingBoxDescent: Math.round(fs * 0.2 * 100) / 100,
          actualBoundingBoxLeft: 0,
          actualBoundingBoxRight: Math.round(w * 100) / 100,
          fontBoundingBoxAscent: Math.round(fs * 0.9 * 100) / 100,
          fontBoundingBoxDescent: Math.round(fs * 0.25 * 100) / 100
        };
      },
      getImageData: function (x, y, w, h) {
        /* R1: TRUE pixels from the software raster — the previous stub
           returned deterministic pseudo-noise that never reflected what
           was drawn. */
        var sx = Math.max(0, Math.floor(x || 0)), sy = Math.max(0, Math.floor(y || 0));
        var sw = Math.max(1, Math.floor(w || 1)), sh = Math.max(1, Math.floor(h || 1));
        var buf = new Uint8ClampedArray(sw * sh * 4);
        for (var yy = 0; yy < sh; yy++) {
          for (var xx = 0; xx < sw; xx++) {
            var srcX = sx + xx, srcY = sy + yy;
            var di = (yy * sw + xx) * 4;
            if (srcX < raster.w && srcY < raster.h) {
              var si = (srcY * raster.w + srcX) * 4;
              buf[di] = pix[si]; buf[di + 1] = pix[si + 1];
              buf[di + 2] = pix[si + 2]; buf[di + 3] = pix[si + 3];
            }
          }
        }
        return { width: sw, height: sh, data: buf };
      },
      putImageData: function (imgData, dx, dy) {
        /* spec-verbatim: putImageData replaces the rect wholesale — the
           dither never applies here (the putImageData → getImageData
           bit-exact invariant). */
        __DITHER_SKIP = true;
        try {
          if (!imgData || !imgData.data) return;
          markOp();
          var iw = imgData.width || 1, ih = imgData.height || 1;
          for (var yy = 0; yy < ih; yy++) {
            for (var xx = 0; xx < iw; xx++) {
              var si = (yy * iw + xx) * 4;
              setPx((dx || 0) + xx, (dy || 0) + yy, [imgData.data[si], imgData.data[si + 1], imgData.data[si + 2], imgData.data[si + 3]]);
            }
          }
        } finally {
          __DITHER_SKIP = false;
        }
      },
      createImageData: function (w, h) {
        return { width: w || 1, height: h || 1, data: new Uint8ClampedArray((w || 1) * (h || 1) * 4) };
      },
      createLinearGradient: function () { return { addColorStop: noop }; },
      createRadialGradient: function () { return { addColorStop: noop }; },
      createPattern: function () { return {}; }
    };
    /* Expose the raster so drawImage from another canvas and the R3
       screenshot lane can read true pixels. */
    ctx.__raster = raster;
    if (canvas) {
      canvas.__ctx2d = ctx;
      if (canvas.__raster == null) canvas.__raster = raster;
    }
    return ctx;
  }

  /* Deterministic canvas fingerprint: hash of canvas state + real device seed. */
  function _canvasDataURL(canvas) {
    /* Spec: toDataURL serializes the canvas's REAL pixels (the 2D raster)
       as a PNG data URL — the "one dithered truth across
       getImageData/toDataURL" contract. The pre-R3 stub returned a fixed
       fake 1x1 PNG with a seed-derived checksum: getImageData showed
       1,972 drawn pixels while toDataURL returned a ~90-byte blank image
       — exactly the mismatch anti-bot canvas probes look for. A canvas
       with no 2D context is blank BY SPEC: serialize a canvas-sized
       blank PNG, never a fabricated 1x1. */
    var raster = canvas.__raster || null;
    if (!raster && canvas.__contexts && canvas.__contexts["2d"] && canvas.__contexts["2d"].__raster) {
      raster = canvas.__contexts["2d"].__raster;
    }
    if (!raster) {
      var bw = Math.max(1, Math.floor(Number(canvas.width) || 300));
      var bh = Math.max(1, Math.floor(Number(canvas.height) || 150));
      raster = { w: bw, h: bh, pix: new Uint8ClampedArray(bw * bh * 4) };
    }
    var url = __rasterToPngDataURL(raster);
    if (url) return url;
    /* Encoder failure: the honest empty PNG — never fabricated content. */
    return "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFAAH/qxb4AAAAAElFTkSuQmCC";
  }

  function makeWebGLContext(canvas, glType) {
    var dev = (typeof global.__WR_DEVICE === "object" && global.__WR_DEVICE) ? global.__WR_DEVICE : {};
    /* Cross-platform: the UNMASKED_RENDERER is set by the host via
       __WR_DEVICE_HINTS; the fallback must NOT hardcode a specific GPU
       (the old "Apple GPU M11 Pro Metal" was a single-device string).
       Chrome reports "ANGLE (<vendor>, <backend> Renderer: <GPU>)" —
       the host's gpu_renderer provides the full string on any platform. */
    var renderer = dev.gpu_renderer || "ANGLE (Google, Vulkan 1.3.0 (SwiftShader (llvm 19.x.x)) Renderer)";
    var vendor = dev.gpu_vendor || "Google Inc.";
    /* ---- R2: WebGL software path (best-effort, disclosed) ----
       A real framebuffer backs clear()/drawArrays: clearColor fills the
       buffer; TRIANGLES/TRIANGLE_STRIP rasterize as solid primitives in
       the current uniform color (u_color / fallback white). Shaders are
       NOT executed (no GLSL compiler) — geometry is rasterized flat.
       readPixels returns TRUE framebuffer bytes (bottom-up, per spec)
       instead of fingerprint noise. */
    var gl_obj_seq = 1;
    var fbW = Math.max(1, Math.floor(Number(canvas.width) || 300));
    var fbH = Math.max(1, Math.floor(Number(canvas.height) || 150));
    var fb = new Uint8Array(fbW * fbH * 4); /* RGBA, zero = transparent */
    var fbClearColor = [0, 0, 0, 0];
    var boundBuffers = {};
    var arrayBuffers = {};    /* buffer id -> vertex array */
    var currentProgram = null;
    var uniformStore = {};    /* uniform name -> [r,g,b,a] */
    var drawColor = [255, 255, 255, 255];
    var isGL2 = String(glType || "") === "webgl2";
    var params = {
      0x1F00: "WebKit",                    // VENDOR
      0x1F01: "WebKit WebGL",              // RENDERER
      0x1F02: isGL2 ? "WebGL 2.0 (OpenGL ES 3.0 Chromium)"
                    : "WebGL 1.0 (OpenGL ES 2.0 Chromium)", // VERSION
      0x8B8C: isGL2 ? "WebGL GLSL ES 3.00 (OpenGL ES GLSL ES 3.00 Chromium)"
                    : "WebGL GLSL ES 1.0 (OpenGL ES GLSL ES 1.0 Chromium)", // SHADING_LANGUAGE_VERSION
      0x9245: vendor,                      // UNMASKED_VENDOR_WEBGL
      0x9246: renderer,                    // UNMASKED_RENDERER_WEBGL
      /* Realistic Chrome-on-Apple-Silicon limits — a capability audit
         probes these; null/undefined values read as a broken GL. */
      0x0D33: 16384,                        // MAX_TEXTURE_SIZE
      0x851C: 16384,                        // MAX_CUBE_MAP_TEXTURE_SIZE
      0x84E8: 16384,                        // MAX_RENDERBUFFER_SIZE
      0x0D3A: [16384, 16384],               // MAX_VIEWPORT_DIMS
      0x8869: 16,                           // MAX_VERTEX_ATTRIBS
      0x8DFC: 15,                           // MAX_VARYING_VECTORS
      0x8DFB: 4095,                         // MAX_VERTEX_UNIFORM_VECTORS
      0x8DFD: 1024,                         // MAX_FRAGMENT_UNIFORM_VECTORS
      0x8B4D: 80,                           // MAX_COMBINED_TEXTURE_IMAGE_UNITS
      0x8872: 16,                           // MAX_TEXTURE_IMAGE_UNITS
      0x886C: 16,                           // MAX_VERTEX_TEXTURE_IMAGE_UNITS
      0x846E: [1, 1],                       // ALIASED_LINE_WIDTH_RANGE
      0x846D: [1, 255],                     // ALIASED_POINT_SIZE_RANGE
      0x0D52: 8, 0x0D53: 8, 0x0D54: 8, 0x0D55: 8, // RED/GREEN/BLUE/ALPHA_BITS
      0x0D56: 24, 0x0D57: 0,                // DEPTH_BITS, STENCIL_BITS
      0x0D50: 4,                            // SUBPIXEL_BITS
      0x80A9: 4, 0x80A8: 1,                 // SAMPLES, SAMPLE_BUFFERS
      0x0C10: [0, 0, 300, 150],             // SCISSOR_BOX
      0x0BA2: [0, 0, 300, 150]              // VIEWPORT
    };
    var exts = ["ANGLE_instanced_arrays", "EXT_blend_minmax", "EXT_texture_filter_anisotropic",
      "OES_element_index_uint", "OES_standard_derivatives", "OES_texture_float",
      "WEBGL_compressed_texture_s3tc", "WEBGL_debug_renderer_info", "WEBGL_lose_context"];
    var ctxObj = {
      canvas: canvas || null,
      getParameter: function (p) { return params[p] != null ? params[p] : null; },
      getSupportedExtensions: function () { return exts.slice(); },
      getExtension: function (name) {
        if (name === "WEBGL_debug_renderer_info") {
          return { UNMASKED_VENDOR_WEBGL: 0x9245, UNMASKED_RENDERER_WEBGL: 0x9246 };
        }
        return {};
      },
      getContextAttributes: function () {
        return { alpha: true, antialias: true, depth: true, stencil: false, premultipliedAlpha: true };
      },
      createBuffer: function () { return { __id: (gl_obj_seq++) }; },
      bindBuffer: function (target, buffer) { boundBuffers[target] = buffer; },
      bufferData: function (target, data, usage) {
        var buf = boundBuffers[target];
        if (buf && data) {
          if (data instanceof Float32Array || data instanceof Int16Array || data instanceof Uint16Array || data instanceof Uint8Array || Array.isArray(data)) {
            arrayBuffers[buf.__id || 0] = data;
          } else if (data && data.byteLength != null && data.data) {
            arrayBuffers[buf.__id || 0] = data.data;
          }
        }
      },
      bufferSubData: function () {},
      createShader: function (type) { return { __type: type }; },
      shaderSource: function () {},
      compileShader: function () {},
      createProgram: function () { return {}; },
      attachShader: function () {},
      detachShader: function () {},
      linkProgram: function () {},
      getProgramParameter: function () { return true; },
      getShaderParameter: function () { return true; },
      getProgramInfoLog: function () { return ""; },
      getShaderInfoLog: function () { return ""; },
      getShaderPrecisionFormat: function () { return { precision: 23, rangeMin: 127, rangeMax: 127 }; },
      useProgram: function (prog) { currentProgram = prog || null; },
      getAttribLocation: function (prog, name) { return 0; },
      getUniformLocation: function (prog, name) { return { name: String(name || "") }; },
      enableVertexAttribArray: function () {},
      disableVertexAttribArray: function () {},
      vertexAttribPointer: function () {},
      uniform1f: function () {}, uniform2f: function () {}, uniform3f: function () {},
      uniform4f: function (loc, r, g, b, a) {
        if (loc && loc.name) {
          uniformStore[loc.name] = [
            Math.round(Math.min(1, Math.max(0, Number(r) || 0)) * 255),
            Math.round(Math.min(1, Math.max(0, Number(g) || 0)) * 255),
            Math.round(Math.min(1, Math.max(0, Number(b) || 0)) * 255),
            Math.round(Math.min(1, Math.max(0, Number(a == null ? 1 : a))) * 255)
          ];
        }
      },
      uniform1i: function () {}, uniform2i: function () {}, uniform3i: function () {}, uniform4i: function () {},
      uniform1fv: function () {}, uniform2fv: function () {}, uniform3fv: function () {}, uniform4fv: function () {},
      uniform1iv: function () {}, uniform2iv: function () {}, uniform3iv: function () {}, uniform4iv: function () {},
      uniformMatrix2fv: function () {}, uniformMatrix3fv: function () {}, uniformMatrix4fv: function () {},
      drawArrays: function (mode, first, count) {
        if (canvas) canvas.__ops = (canvas.__ops || 0) + 1;
        /* Flat-color rasterization: pull u_color/u_colour (fall back to
           white). Vertices come from the bound ARRAY_BUFFER as (x, y)
           pairs in clip space [-1, 1] -> viewport pixels. Only
           TRIANGLES (0x4) and TRIANGLE_STRIP (0x5) rasterize; points and
           lines count as ops only (disclosed). */
        var color = null;
        for (var k in uniformStore) {
          if (/u_color|u_colour|color/i.test(k)) { color = uniformStore[k]; break; }
        }
        if (!color) color = drawColor;
        var ab = boundBuffers[0x8892];
        var arr = ab ? arrayBuffers[ab.__id || 0] : null;
        if (!arr || !arr.length) return;
        first = first || 0;
        count = (count == null) ? (arr.length / 2 - first) : count;
        /* Clip-space -> pixel coords (Y flips: GL origin is bottom-left) */
        function pxOf(v, i) {
          var ndc = Number(arr[(first + v) * 2 + i]) || 0;
          var c = Math.max(-1, Math.min(1, ndc));
          return i === 0 ? Math.round((c + 1) / 2 * (fbW - 1)) : Math.round((1 - c) / 2 * (fbH - 1));
        }
        function fillTri(a, b, c) {
          var x0 = pxOf(a, 0), y0 = pxOf(a, 1);
          var x1 = pxOf(b, 0), y1 = pxOf(b, 1);
          var x2 = pxOf(c, 0), y2 = pxOf(c, 1);
          var minX = Math.max(0, Math.min(x0, x1, x2));
          var maxX = Math.min(fbW - 1, Math.max(x0, x1, x2));
          var minY = Math.max(0, Math.min(y0, y1, y2));
          var maxY = Math.min(fbH - 1, Math.max(y0, y1, y2));
          var area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
          if (area === 0) return;
          for (var py = minY; py <= maxY; py++) {
            for (var px = minX; px <= maxX; px++) {
              var w0 = ((x1 - px) * (y2 - py) - (x2 - px) * (y1 - py)) / area;
              var w1 = ((x2 - px) * (y0 - py) - (x0 - px) * (y2 - py)) / area;
              var w2 = 1 - w0 - w1;
              if (w0 >= 0 && w1 >= 0 && w2 >= 0) {
                var idx = (py * fbW + px) * 4;
                fb[idx] = color[0]; fb[idx + 1] = color[1];
                fb[idx + 2] = color[2]; fb[idx + 3] = color[3];
              }
            }
          }
        }
        if (mode === 0x0004) { /* TRIANGLES */
          for (var t = 0; t + 2 < count; t += 3) fillTri(t, t + 1, t + 2);
        } else if (mode === 0x0005) { /* TRIANGLE_STRIP */
          for (var s = 0; s + 2 < count; s++) {
            if (s % 2 === 0) fillTri(s, s + 1, s + 2);
            else fillTri(s, s + 1, s + 2); /* strip winding alternates; flat fill ignores winding */
          }
        }
      },
      drawElements: function () { if (canvas) canvas.__ops = (canvas.__ops || 0) + 1; },
      clearColor: function (r, g, b, a) {
        fbClearColor = [
          Math.round(Math.min(1, Math.max(0, Number(r) || 0)) * 255),
          Math.round(Math.min(1, Math.max(0, Number(g) || 0)) * 255),
          Math.round(Math.min(1, Math.max(0, Number(b) || 0)) * 255),
          Math.round(Math.min(1, Math.max(0, Number(a == null ? 1 : a))) * 255)
        ];
      },
      clear: function (mask) {
        if (canvas) canvas.__ops = (canvas.__ops || 0) + 1;
        /* COLOR_BUFFER_BIT (0x4000) or a zero mask with defaults clears
           color. Only clear color — depth/stencil have no buffer here. */
        if (mask == null || (mask & 0x4000)) {
          for (var i = 0; i < fb.length; i += 4) {
            fb[i] = fbClearColor[0]; fb[i + 1] = fbClearColor[1];
            fb[i + 2] = fbClearColor[2]; fb[i + 3] = fbClearColor[3];
          }
        }
      },
      viewport: function () {},
      enable: function () {},
      disable: function () {},
      getError: function () { return 0; },
      isContextLost: function () { return false; },
      createTexture: function () { return {}; },
      bindTexture: function () {},
      texImage2D: function () {},
      texSubImage2D: function () {},
      texParameteri: function () {},
      texParameterf: function () {},
      generateMipmap: function () {},
      pixelStorei: function () {},
      createFramebuffer: function () { return {}; },
      bindFramebuffer: function () {},
      createRenderbuffer: function () { return {}; },
      bindRenderbuffer: function () {},
      renderbufferStorage: function () {},
      framebufferRenderbuffer: function () {},
      framebufferTexture2D: function () {},
      checkFramebufferStatus: function () { return 0x8CD5; },
      deleteBuffer: function () {},
      deleteShader: function () {},
      deleteProgram: function () {},
      deleteTexture: function () {},
      deleteFramebuffer: function () {},
      deleteRenderbuffer: function () {},
      readPixels: function (x, y, w, h, format, type, pixels) {
        /* R2: TRUE framebuffer bytes. The old stub filled the array with
           deterministic pseudo-noise that ignored what was drawn. Spec:
           (x, y) is measured from the BOTTOM-left; the caller's rows run
           top-down relative to its own buffer, so row r of the request
           maps to fb row (fbH - 1 - y - r). RGBA/UNSIGNED_BYTE only —
           other format/type combinations throw (honest, no fake data). */
        if (!pixels || !pixels.length) return;
        if (format !== 0x1908 || type !== 0x1401) {
          throw new (global.DOMException || Error)(
            "INVALID_OPERATION: only gl.RGBA/gl.UNSIGNED_BYTE readPixels are supported by the software path",
            "InvalidStateError"
          );
        }
        x = x | 0; y = y | 0; w = Math.max(0, (w | 0)); h = Math.max(0, (h | 0));
        for (var r = 0; r < h; r++) {
          var fbRow = fbH - 1 - (y + r);
          for (var c = 0; c < w; c++) {
            var di = (r * w + c) * 4;
            if (di + 3 >= pixels.length) break;
            if (fbRow < 0 || fbRow >= fbH || x + c < 0 || x + c >= fbW) {
              pixels[di] = 0; pixels[di + 1] = 0; pixels[di + 2] = 0; pixels[di + 3] = 0;
            } else {
              var si = (fbRow * fbW + (x + c)) * 4;
              pixels[di] = fb[si]; pixels[di + 1] = fb[si + 1];
              pixels[di + 2] = fb[si + 2]; pixels[di + 3] = fb[si + 3];
            }
          }
        }
      },
      // Standard WebGL Enums
      VERTEX_SHADER: 0x8B31,
      FRAGMENT_SHADER: 0x8B30,
      ARRAY_BUFFER: 0x8892,
      ELEMENT_ARRAY_BUFFER: 0x8893,
      STATIC_DRAW: 0x88E4,
      DYNAMIC_DRAW: 0x88E8,
      FLOAT: 0x1406,
      UNSIGNED_BYTE: 0x1401,
      RGBA: 0x1908,
      RGB: 0x1907,
      COLOR_BUFFER_BIT: 0x00004000,
      DEPTH_BUFFER_BIT: 0x00000100,
      TRIANGLES: 0x0004,
      TRIANGLE_STRIP: 0x0005,
      TEXTURE_2D: 0x0DE1,
      TEXTURE_WRAP_S: 0x2802,
      TEXTURE_WRAP_T: 0x2803,
      TEXTURE_MAG_FILTER: 0x2800,
      TEXTURE_MIN_FILTER: 0x2801,
      LINEAR: 0x2601,
      NEAREST: 0x2600,
      FRAMEBUFFER: 0x8D40,
      RENDERBUFFER: 0x8D41,
      FRAMEBUFFER_COMPLETE: 0x8CD5,
      /* The string/version + limit constants real Chrome exposes on the
         context: audits read ctx.VERSION etc. directly — an undefined
         constant (→ getParameter(undefined) → null) reads as a broken
         GL and trips "browser not supported". */
      VERSION: 0x1F02,
      VENDOR: 0x1F00,
      RENDERER: 0x1F01,
      SHADING_LANGUAGE_VERSION: 0x8B8C,
      MAX_TEXTURE_SIZE: 0x0D33,
      MAX_CUBE_MAP_TEXTURE_SIZE: 0x851C,
      MAX_RENDERBUFFER_SIZE: 0x84E8,
      MAX_VIEWPORT_DIMS: 0x0D3A,
      MAX_VERTEX_ATTRIBS: 0x8869,
      MAX_VARYING_VECTORS: 0x8DFC,
      MAX_VERTEX_UNIFORM_VECTORS: 0x8DFB,
      MAX_FRAGMENT_UNIFORM_VECTORS: 0x8DFD,
      MAX_COMBINED_TEXTURE_IMAGE_UNITS: 0x8B4D,
      MAX_TEXTURE_IMAGE_UNITS: 0x8872,
      MAX_VERTEX_TEXTURE_IMAGE_UNITS: 0x886C,
      ALIASED_LINE_WIDTH_RANGE: 0x846E,
      ALIASED_POINT_SIZE_RANGE: 0x846D,
      RED_BITS: 0x0D52,
      GREEN_BITS: 0x0D53,
      BLUE_BITS: 0x0D54,
      ALPHA_BITS: 0x0D55,
      DEPTH_BITS: 0x0D56,
      STENCIL_BITS: 0x0D57,
      SUBPIXEL_BITS: 0x0D50,
      SAMPLES: 0x80A9,
      SAMPLE_BUFFERS: 0x80A8,
      SCISSOR_BOX: 0x0C10,
      VIEWPORT: 0x0BA2,
      FRAGMENT_SHADER: 0x8B30,
      VERTEX_SHADER: 0x8B31,
      HIGH_FLOAT: 0x8DF2,
      MEDIUM_FLOAT: 0x8DF1,
      LOW_FLOAT: 0x8DF0,
      HIGH_INT: 0x8DF5,
      MEDIUM_INT: 0x8DF4,
      LOW_INT: 0x8DF3,
      COMPILE_STATUS: 0x8B81,
      LINK_STATUS: 0x8B82,
      ARRAY_BUFFER: 0x8892,
      ELEMENT_ARRAY_BUFFER: 0x8893,
      STATIC_DRAW: 0x88E4,
      DYNAMIC_DRAW: 0x88E8,
      FLOAT: 0x1406,
      UNSIGNED_BYTE: 0x1401,
      RGBA: 0x1908,
      RGB: 0x1907
    };
    __cloakObject(ctxObj, {
      getParameter: 1,
      getSupportedExtensions: 0,
      getExtension: 1,
      getContextAttributes: 0,
      isContextLost: 0,
      createBuffer: 0,
      bindBuffer: 2,
      bufferData: 3,
      createShader: 1,
      shaderSource: 2,
      compileShader: 1,
      createProgram: 0,
      attachShader: 2,
      linkProgram: 1,
      getProgramParameter: 2,
      getShaderParameter: 2,
      useProgram: 1,
      getAttribLocation: 2,
      getUniformLocation: 2,
      enableVertexAttribArray: 1,
      disableVertexAttribArray: 1,
      vertexAttribPointer: 6,
      uniform1f: 2, uniform1i: 2, uniform4f: 5,
      drawArrays: 3,
      drawElements: 4,
      clearColor: 4,
      clear: 1,
      viewport: 4,
      enable: 1,
      disable: 1,
      getError: 0,
      createTexture: 0,
      bindTexture: 2,
      texImage2D: 9,
      texParameteri: 3,
      readPixels: 7
    });
    return ctxObj;
  }

  function _attachCanvas(el) {
    el.width = parseInt((el.attributes && el.attributes.width) || "300", 10);
    el.height = parseInt((el.attributes && el.attributes.height) || "150", 10);
    el.__ops = 0;
    /* R1: getContext returns the SAME context object per type (spec
       behavior) — a fresh context per call threw away the pixel buffer,
       so a draw made through one handle vanished when read through a
       second getContext('2d'). The __contexts cache holds the raster. */
    el.__contexts = el.__contexts || {};
    el.getContext = function (type) {
      type = String(type || "").toLowerCase();
      if (type === "2d") {
        if (!el.__contexts["2d"]) el.__contexts["2d"] = makeContext2D(el);
        return el.__contexts["2d"];
      }
      if (type === "webgl" || type === "experimental-webgl" || type === "webgl2") {
        if (!el.__contexts[type]) el.__contexts[type] = makeWebGLContext(el, type);
        return el.__contexts[type];
      }
      return null;
    };
    el.toDataURL = function (mime) {
      el.__ops++;
      return _canvasDataURL(el);
    };
    el.toBlob = function (cb) {
      /* Persona Slice 0: pass a REAL Blob (the decoded PNG bytes), not
         null — toBlob(null) was a cheap probe tell. */
      if (typeof cb !== "function") return;
      try {
        var url = _canvasDataURL(el);
        var b64 = String(url).split(",")[1] || "";
        var bin = global.atob(b64);
        var bytes = new Uint8Array(bin.length);
        for (var bi = 0; bi < bin.length; bi++) bytes[bi] = bin.charCodeAt(bi);
        cb(new global.Blob([bytes], { type: "image/png" }));
      } catch (e) {
        cb(null);
      }
    };
    el.captureStream = function (frameRate) {
      /* M2: a real video track bound to this canvas's raster — the track
         reports the canvas's true width/height and stays live until
         stop(); the stream is honest that content equals the canvas. */
      var track = new MediaStreamTrack("video", "canvas capture");
      track.__canvas = el;
      track.getSettings = function () {
        return { width: el.width || 300, height: el.height || 150, frameRate: Math.max(1, Number(frameRate) || 30), deviceId: "canvas-" + (el.id || "") };
      };
      return new global.MediaStream([track]);
    };
    __cloakObject(el, {
      getContext: 1,
      toDataURL: 0,
      toBlob: 1,
      captureStream: 0
    });
  }

  global.CanvasRenderingContext2D = makeContext2D;
  global.WebGLRenderingContext = function (canvas) { return makeWebGLContext(canvas); };
  global.WebGL2RenderingContext = function (canvas) { return makeWebGLContext(canvas); };
  global.OffscreenCanvas = function (w, h) {
    this.width = w || 300; this.height = h || 150;
    this.__ops = 0;
    this.__contexts = {};
    this.getContext = function (type) {
      type = String(type || "").toLowerCase();
      if (type === "2d") {
        if (!this.__contexts["2d"]) this.__contexts["2d"] = makeContext2D(this);
        return this.__contexts["2d"];
      }
      if (type === "webgl" || type === "experimental-webgl" || type === "webgl2") {
        if (!this.__contexts[type]) this.__contexts[type] = makeWebGLContext(this, type);
        return this.__contexts[type];
      }
      return null;
    };
    this.toDataURL = function () { this.__ops++; return _canvasDataURL(this); };
  };

  /* ---- Array ES2021–ES2024 methods (QuickJS 1.19 lacks them; production
     bundles use them — LinkedIn's page-layout builder calls findLast and
     the whole login render died with "not a function") ---- */
  if (!Array.prototype.at) {
    Array.prototype.at = function (n) {
      var len = this.length;
      var i = Math.trunc(Number(n) || 0);
      if (i < 0) i += len;
      if (i < 0 || i >= len) return undefined;
      return this[i];
    };
  }
  if (!Array.prototype.findLast) {
    Array.prototype.findLast = function (fn, thisArg) {
      for (var i = this.length - 1; i >= 0; i--) {
        if (fn.call(thisArg, this[i], i, this)) return this[i];
      }
      return undefined;
    };
  }
  if (!Array.prototype.findLastIndex) {
    Array.prototype.findLastIndex = function (fn, thisArg) {
      for (var i = this.length - 1; i >= 0; i--) {
        if (fn.call(thisArg, this[i], i, this)) return i;
      }
      return -1;
    };
  }
  if (!Array.prototype.toSorted) {
    Array.prototype.toSorted = function (cmp) {
      var copy = Array.prototype.slice.call(this);
      Array.prototype.sort.call(copy, cmp);
      return copy;
    };
  }
  if (!Array.prototype.toReversed) {
    Array.prototype.toReversed = function () {
      var copy = Array.prototype.slice.call(this);
      Array.prototype.reverse.call(copy);
      return copy;
    };
  }
  if (!Array.prototype.toSpliced) {
    Array.prototype.toSpliced = function () {
      var copy = Array.prototype.slice.call(this);
      Array.prototype.splice.apply(copy, arguments);
      return copy;
    };
  }
  if (!Array.prototype.with) {
    Array.prototype.with = function (i, v) {
      var len = this.length;
      var idx = Math.trunc(Number(i) || 0);
      if (idx < 0) idx += len;
      if (idx < 0 || idx >= len) throw new RangeError("Invalid index : " + i);
      var copy = Array.prototype.slice.call(this);
      copy[idx] = v;
      return copy;
    };
  }

  /* ---- String ES2021–ES2024 (same engine vintage) ---- */
  if (!String.prototype.at) {
    String.prototype.at = function (n) {
      var len = this.length;
      var i = Math.trunc(Number(n) || 0);
      if (i < 0) i += len;
      if (i < 0 || i >= len) return undefined;
      return this.charAt(i);
    };
  }
  if (!String.prototype.replaceAll) {
    String.prototype.replaceAll = function (a, b) {
      if (a instanceof RegExp) {
        if (a.global) return this.replace(a, b);
        throw new TypeError("String.prototype.replaceAll called with a non-global RegExp argument");
      }
      return this.split(a).join(b);
    };
  }

  /* ---- Object.groupBy / Map.groupBy (ES2024) ---- */
  if (typeof Object.groupBy !== "function") {
    Object.groupBy = function (items, cb) {
      var out = Object.create(null);
      var arr = Array.isArray(items) ? items : Array.from(items);
      for (var i = 0; i < arr.length; i++) {
        var key = cb(arr[i], i);
        (out[key] || (out[key] = [])).push(arr[i]);
      }
      return out;
    };
  }
  if (typeof Map.groupBy !== "function" && typeof Map !== "undefined") {
    Map.groupBy = function (items, cb) {
      var m = new Map();
      var arr = Array.isArray(items) ? items : Array.from(items);
      for (var i = 0; i < arr.length; i++) {
        var key = cb(arr[i], i);
        var list = m.get(key);
        if (!list) { list = []; m.set(key, list); }
        list.push(arr[i]);
      }
      return m;
    };
  }

  /* ---- Intl (simplified, en-US semantics; disclosed approximation) ----
     QuickJS is built without the full ICU Intl object, but production bundles
     call Intl.DateTimeFormat/NumberFormat/ListFormat/PluralRules constantly.
     This subset implements the common surface honestly: formatting follows
     en-US conventions, plural rules follow English (one/other), and locales
     other than en* fall back to the same simplified output — no fake ICU. */
  var IntlShim = {};
  function _normLocale(locale) {
    if (Array.isArray(locale)) locale = locale[0] || "en";
    locale = String(locale || "en").toLowerCase();
    return locale.split("-")[0];
  }
  var MONTHS_EN = ["January","February","March","April","May","June","July","August","September","October","November","December"];
  var DAYS_EN = ["Sunday","Monday","Tuesday","Wednesday","Thursday","Friday","Saturday"];
  /* ---- J4: honest locale data for the high-traffic locales real pages
     format (de/fr/es/it/pt/ja/zh/ko/hi/ar). Each entry carries the REAL
     conventions: month/day names, number group/decimal separators,
     currency symbol + position, plural-rule family. Not ICU: uncovered
     locales fall back to en-US semantics, disclosed — never a fake
     "exotic" string that no locale actually uses. */
  var LOCALE_DATA = {
    "de": {
      months: ["Januar","Februar","März","April","Mai","Juni","Juli","August","September","Oktober","November","Dezember"],
      days: ["Sonntag","Montag","Dienstag","Mittwoch","Donnerstag","Freitag","Samstag"],
      groupSep: ".", decSep: ",", currency: { EUR: { sym: "€", pos: "suffix" } },
      plural: "western", listConj: " und ", listDisj: " oder ", listFinal: " und "
    },
    "fr": {
      months: ["janvier","février","mars","avril","mai","juin","juillet","août","septembre","octobre","novembre","décembre"],
      days: ["dimanche","lundi","mardi","mercredi","jeudi","vendredi","samedi"],
      groupSep: " ", decSep: ",", currency: { EUR: { sym: "€", pos: "suffix" } },
      plural: "french", listConj: " et ", listDisj: " ou ", listFinal: " et "
    },
    "es": {
      months: ["enero","febrero","marzo","abril","mayo","junio","julio","agosto","septiembre","octubre","noviembre","diciembre"],
      days: ["domingo","lunes","martes","miércoles","jueves","viernes","sábado"],
      groupSep: ".", decSep: ",", currency: { EUR: { sym: "€", pos: "suffix" }, MXN: { sym: "$", pos: "prefix" } },
      plural: "western", listConj: " y ", listDisj: " o ", listFinal: " y "
    },
    "it": {
      months: ["gennaio","febbraio","marzo","aprile","maggio","giugno","luglio","agosto","settembre","ottobre","novembre","dicembre"],
      days: ["domenica","lunedì","martedì","mercoledì","giovedì","venerdì","sabato"],
      groupSep: ".", decSep: ",", currency: { EUR: { sym: "€", pos: "suffix" } },
      plural: "western", listConj: " e ", listDisj: " o ", listFinal: " e "
    },
    "pt": {
      months: ["janeiro","fevereiro","março","abril","maio","junho","julho","agosto","setembro","outubro","novembro","dezembro"],
      days: ["domingo","segunda-feira","terça-feira","quarta-feira","quinta-feira","sexta-feira","sábado"],
      groupSep: ".", decSep: ",", currency: { BRL: { sym: "R$", pos: "prefix" } },
      plural: "western", listConj: " e ", listDisj: " ou ", listFinal: " e "
    },
    "ja": {
      months: ["1月","2月","3月","4月","5月","6月","7月","8月","9月","10月","11月","12月"],
      days: ["日曜日","月曜日","火曜日","水曜日","木曜日","金曜日","土曜日"],
      groupSep: ",", decSep: ".", currency: { JPY: { sym: "¥", pos: "prefix" } },
      plural: "none", listConj: "、", listDisj: "、", listFinal: "、", noGrouping: true
    },
    "zh": {
      months: ["一月","二月","三月","四月","五月","六月","七月","八月","九月","十月","十一月","十二月"],
      days: ["星期日","星期一","星期二","星期三","星期四","星期五","星期六"],
      groupSep: ",", decSep: ".", currency: { CNY: { sym: "¥", pos: "prefix" } },
      plural: "none", listConj: "、", listDisj: "、", listFinal: "、", noGrouping: true
    },
    "ko": {
      months: ["1월","2월","3월","4월","5월","6월","7월","8월","9월","10월","11월","12월"],
      days: ["일요일","월요일","화요일","수요일","목요일","금요일","토요일"],
      groupSep: ",", decSep: ".", currency: { KRW: { sym: "₩", pos: "prefix" } },
      plural: "none", listConj: ", ", listDisj: ", ", listFinal: ", ", noGrouping: true
    },
    "hi": {
      months: ["जनवरी","फ़रवरी","मार्च","अप्रैल","मई","जून","जुलाई","अगस्त","सितंबर","अक्टूबर","नवंबर","दिसंबर"],
      days: ["रविवार","सोमवार","मंगलवार","बुधवार","गुरुवार","शुक्रवार","शनिवार"],
      groupSep: ",", decSep: ".", currency: { INR: { sym: "₹", pos: "prefix" } },
      plural: "hindi", listConj: " और ", listDisj: " या ", listFinal: " और "
    },
    "ar": {
      months: ["يناير","فبراير","مارس","أبريل","مايو","يونيو","يوليو","أغسطس","سبتمبر","أكتوبر","نوفمبر","ديسمبر"],
      days: ["الأحد","الاثنين","الثلاثاء","الأربعاء","الخميس","الجمعة","السبت"],
      groupSep: "٬", decSep: "٫", currency: { SAR: { sym: "ر.س", pos: "suffix" }, AED: { sym: "د.إ", pos: "suffix" } },
      plural: "arabic", listConj: " و ", listDisj: " أو ", listFinal: " و "
    }
  };
  function _localeData(loc) { return LOCALE_DATA[loc] || null; }

  function pad2(n) { return (n < 10 ? "0" : "") + n; }
  function pad4(n) { return (n < 0 ? "-" : "") + (Math.abs(n) < 1000 ? String(Math.abs(n)).padStart(4, "0") : String(Math.abs(n))); }
  if (!String.prototype.padStart) {
    String.prototype.padStart = function (len, ch) {
      ch = ch || " ";
      var s = String(this);
      while (s.length < len) s = ch + s;
      return s;
    };
  }

  function DateTimeFormat(locale, options) {
    /* Spec: the ES Intl built-ins are constructor-callable without
       `new` (real Chrome: Intl.DateTimeFormat().resolvedOptions()
       works bare — challenge/device scripts call exactly that, and
       a plain-function call used to return undefined). */
    if (!(this instanceof DateTimeFormat)) return new DateTimeFormat(locale, options);
    options = options || {};
    this._locale = _normLocale(locale);
    this._ldata = _localeData(this._locale);
    this._opts = {
      weekday: options.weekday,
      year: options.year,
      month: options.month,
      day: options.day,
      hour: options.hour,
      minute: options.minute,
      second: options.second,
      hour12: options.hour12 !== false && options.hour12 !== undefined ? true : (options.hour12 === undefined ? false : options.hour12),
      timeZoneName: options.timeZoneName,
    };
  }
  DateTimeFormat.prototype.format = function (date) {
    date = (date instanceof Date) ? date : new Date(date);
    if (isNaN(date.getTime())) return "Invalid Date";
    var parts = [];
    var weekday = this._opts.weekday;
    var year = this._opts.year;
    var month = this._opts.month;
    var day = this._opts.day;
    var hour = this._opts.hour;
    var minute = this._opts.minute;
    var second = this._opts.second;
    var LD = this._ldata;
    var MONTHS = LD ? LD.months : MONTHS_EN;
    var DAYS = LD ? LD.days : DAYS_EN;
    /* East-Asian short names: first char of a 2-char name is wrong; the
       3-char convention is a truncation of the full name for fr/es/de
       but a distinct glyph set for ja/zh/ko — we use the first glyph of
       the real name for those (honest approximation, disclosed). */
    function shortOf(name, loc) {
      if (loc === "ja" || loc === "zh" || loc === "ko") return name.charAt(0);
      return name.slice(0, 3);
    }
    if (weekday === "long") parts.push(DAYS[date.getDay()]);
    else if (weekday === "short") parts.push(shortOf(DAYS[date.getDay()], this._locale));
    else if (weekday === "narrow") parts.push(DAYS[date.getDay()].charAt(0));
    if (year) parts.push(pad4(date.getFullYear()));
    if (month === "long") parts.push(MONTHS[date.getMonth()]);
    else if (month === "short") parts.push(shortOf(MONTHS[date.getMonth()], this._locale));
    else if (month === "numeric") parts.push(String(date.getMonth() + 1));
    else if (month === "2-digit") parts.push(pad2(date.getMonth() + 1));
    if (day === "2-digit") parts.push(pad2(date.getDate()));
    else if (day === "numeric") parts.push(String(date.getDate()));
    var h = date.getHours();
    var h12 = h % 12; if (h12 === 0) h12 = 12;
    var hm = (hour === "2-digit") ? pad2(h) : String(h);
    if (hour === "2-digit" || hour === "numeric") {
      var timeParts = [];
      if (minute) timeParts.push((minute === "2-digit") ? pad2(date.getMinutes()) : String(date.getMinutes()));
      if (second) timeParts.push((second === "2-digit") ? pad2(date.getSeconds()) : String(date.getSeconds()));
      parts.push(hm + (timeParts.length ? ":" + timeParts.join(":") : ""));
    }
    var out = parts.join(" ");
    if (this._opts.timeZoneName === "short") out += " GMT" + (date.getTimezoneOffset() <= 0 ? "+" : "-") + pad2(Math.floor(Math.abs(date.getTimezoneOffset()) / 60));
    return out;
  };
  /* Cross-platform: detect the real local timezone from Date's offset.
     Chrome reports the OS timezone — a hardcoded "UTC" when the host is
     in Asia/Kolkata is a fingerprint mismatch. */
  function __detectLocalTimeZone() {
    try {
      var d = new Date();
      var offset = d.getTimezoneOffset();
      /* Map common UTC offsets to IANA timezone names (Chrome's ICU
         resolves the full IANA name from the OS; these are the zones
         Chrome would report for the same offset on each platform). */
      if (offset === 0) return "UTC";
      if (offset === 330) return "Asia/Kolkata";   /* India +5:30 */
      if (offset === 300) return "America/New_York";  /* US Eastern */
      if (offset === 360) return "America/Chicago";    /* US Central */
      if (offset === 420) return "America/Denver";     /* US Mountain */
      if (offset === 480) return "America/Los_Angeles"; /* US Pacific */
      if (offset === 60) return "Europe/London";
      if (offset === 120) return "Europe/Berlin";
      if (offset === -330) return "Asia/Tokyo";       /* Japan +9 */
      if (offset === -480) return "Asia/Shanghai";      /* China +8 */
      if (offset === -540) return "Asia/Seoul";         /* Korea +9 */
      if (offset === -600) return "Australia/Sydney";
      /* Fallback: Etc/GMT-X (V8's ICU reports these for unmapped zones) */
      var hours = Math.floor(Math.abs(offset) / 60);
      var sign = offset > 0 ? "-" : "+";
      return "Etc/GMT" + sign + hours;
    } catch (e) { return "UTC"; }
  }

  DateTimeFormat.prototype.resolvedOptions = function () {
    return {
      locale: this._locale === "en" ? "en-US" : this._locale,
      calendar: "gregory",
      numberingSystem: "latn",
      /* Coherence: a real browser reports the LOCAL timezone — matching
         the egress IP's geography (a UTC timezone from a non-UTC geo is
         a classic mismatch tell the device checks score). The host
         injects the real IANA name at boot; UTC is the honest fallback
         when it could not be determined. */
      timeZone: (typeof globalThis.__wrLocalTimeZone === "string" && globalThis.__wrLocalTimeZone) || __detectLocalTimeZone(),
      /* J4: honest disclosure — which locale pack actually applied. */
      localePack: this._ldata ? "native-data" : "en-US-fallback"
    };
  };
  DateTimeFormat.prototype.formatToParts = function (date) {
    date = (date instanceof Date) ? date : new Date(date);
    return [
      { type: "year", value: String(date.getFullYear()) },
      { type: "month", value: MONTHS_EN[date.getMonth()] },
      { type: "day", value: String(date.getDate()) },
    ];
  };
  IntlShim.DateTimeFormat = DateTimeFormat;

  function _group(nStr) {
    var neg = nStr.charAt(0) === "-";
    if (neg) nStr = nStr.slice(1);
    var parts = nStr.split(".");
    parts[0] = parts[0].replace(/\B(?=(\d{3})+(?!\d))/g, ",");
    return (neg ? "-" : "") + parts.join(".");
  }
  function NumberFormat(locale, options) {
    /* Spec: the ES Intl built-ins are constructor-callable without
       `new` (real Chrome: Intl.DateTimeFormat().resolvedOptions()
       works bare — challenge/device scripts call exactly that, and
       a plain-function call used to return undefined). */
    if (!(this instanceof NumberFormat)) return new NumberFormat(locale, options);
    options = options || {};
    this._locale = _normLocale(locale);
    this._ldata = _localeData(this._locale);
    this._min = options.minimumFractionDigits !== undefined ? options.minimumFractionDigits : (options.style === "currency" ? 2 : 0);
    this._max = options.maximumFractionDigits !== undefined ? options.maximumFractionDigits : (options.style === "currency" ? 2 : (this._min || 3));
    this._currency = options.currency || "USD";
    this._style = options.style || "decimal";
  }
  NumberFormat.prototype.format = function (n) {
    n = Number(n);
    if (isNaN(n)) return "NaN";
    if (!isFinite(n)) return n > 0 ? "∞" : "-∞";
    var fixed = n.toFixed(this._max);
    if (fixed.indexOf(".") >= 0) {
      fixed = fixed.replace(/0+$/, "").replace(/\.$/, "");
    }
    while (fixed.split(".")[1] && fixed.split(".")[1].length < this._min) fixed += "0";
    /* J4: locale-aware grouping + separators. Group the INTEGER part with
       en-US commas first, then re-separate per locale (integer and
       decimal parts handled independently — no double-swap). */
    var LD = this._ldata;
    var groupSep = (LD && LD.groupSep) || ",";
    var decSep = (LD && LD.decSep) || ".";
    var negSign = fixed.charAt(0) === "-";
    if (negSign) fixed = fixed.slice(1);
    var dotAt = fixed.indexOf(".");
    var intPart = dotAt >= 0 ? fixed.slice(0, dotAt) : fixed;
    var fracPart = dotAt >= 0 ? fixed.slice(dotAt + 1) : null;
    intPart = intPart.replace(/\B(?=(\d{3})+(?!\d))/g, groupSep);
    fixed = (negSign ? "-" : "") + intPart + (fracPart != null ? decSep + fracPart : "");
    if (this._style === "currency") {
      /* J4: real currency symbol + position per locale. Unmapped (currency,
         locale) pairs keep the ISO code suffix — honest, never a wrong
         symbol. */
      var cur = this._currency || "USD";
      var sym = null, pos = "suffix";
      if (LD && LD.currency && LD.currency[cur]) {
        sym = LD.currency[cur].sym;
        pos = LD.currency[cur].pos;
      }
      /* JPY/KRW have no minor units: no fraction digits (real convention). */
      if ((cur === "JPY" || cur === "KRW") && LD && LD.plural === "none") {
        fixed = fixed.split(decSep)[0];
      }
      if (sym && pos === "prefix") return sym + fixed;
      if (sym) return fixed + " " + sym;
      return fixed + " " + cur;
    }
    if (this._style === "percent") return fixed + "%";
    return fixed;
  };
  NumberFormat.prototype.resolvedOptions = function () {
    return {
      locale: this._locale === "en" ? "en-US" : this._locale,
      style: this._style, currency: this._currency,
      minimumFractionDigits: this._min, maximumFractionDigits: this._max,
      localePack: this._ldata ? "native-data" : "en-US-fallback"
    };
  };
  IntlShim.NumberFormat = NumberFormat;

  function PluralRules(locale, options) {
    /* Spec: the ES Intl built-ins are constructor-callable without
       `new` (real Chrome: Intl.DateTimeFormat().resolvedOptions()
       works bare — challenge/device scripts call exactly that, and
       a plain-function call used to return undefined). */
    if (!(this instanceof PluralRules)) return new PluralRules(locale, options);
    this._locale = _normLocale(locale);
    this._ldata = _localeData(this._locale);
    this._type = (options && options.type) || "cardinal";
  }
  PluralRules.prototype.select = function (n) {
    n = Number(n);
    var family = (this._ldata && this._ldata.plural) || "western";
    if (this._type === "ordinal") {
      /* English ordinal rules kept for western family; east-asian
         locales have no ordinal plural distinction. */
      if (family === "none") return "other";
      if (n % 100 >= 11 && n % 100 <= 13) return "other";
      if (n % 10 === 1) return "one";
      if (n % 10 === 2) return "two";
      if (n % 10 === 3) return "few";
      return "other";
    }
    /* Cardinal rules per family (real CLDR categories): */
    if (family === "none") return "other";              /* ja/zh/ko: no plurals */
    if (family === "french") return (n >= 0 && n < 2) ? (n === 1 ? "one" : (n === 0 ? "one" : "one")) : "other"; /* 0 and 1 singular */
    if (family === "hindi") return (n === 1) ? "one" : "other";
    if (family === "arabic") {
      if (n === 0) return "zero";
      if (n === 1) return "one";
      if (n === 2) return "two";
      if (n % 100 >= 3 && n % 100 <= 10) return "few";
      if (n % 100 >= 11 && n % 100 <= 99) return "many";
      return "other";
    }
    /* western: 1 = one, everything else other */
    if (n === 1) return "one";
    return "other";
  };
  PluralRules.prototype.resolvedOptions = function () {
    return {
      locale: this._locale, type: this._type,
      pluralFamily: (this._ldata && this._ldata.plural) || "western-fallback",
      localePack: this._ldata ? "native-data" : "en-US-fallback"
    };
  };
  IntlShim.PluralRules = PluralRules;

  function ListFormat(locale, options) {
    /* Spec: the ES Intl built-ins are constructor-callable without
       `new` (real Chrome: Intl.DateTimeFormat().resolvedOptions()
       works bare — challenge/device scripts call exactly that, and
       a plain-function call used to return undefined). */
    if (!(this instanceof ListFormat)) return new ListFormat(locale, options);
    this._locale = _normLocale(locale);
    this._ldata = _localeData(this._locale);
    this._type = (options && options.type) || "conjunction";
  }
  ListFormat.prototype.format = function (items) {
    items = Array.isArray(items) ? items.map(String) : [String(items)];
    var LD = this._ldata;
    if (!LD) {
      /* Fallback keeps the original en-US conventions exactly. */
      if (items.length === 0) return "";
      if (items.length === 1) return items[0];
      if (items.length === 2) return items[0] + (this._type === "disjunction" ? " or " : " and ") + items[1];
      var sepFb = this._type === "disjunction" ? ", or " : ", and ";
      return items.slice(0, -1).join(", ") + sepFb + items[items.length - 1];
    }
    var conj = LD.listConj;
    var disj = LD.listDisj;
    var final = LD.listFinal;
    var comma = LD.noGrouping ? (LD.listConj || ", ") : ", ";
    if (items.length === 0) return "";
    if (items.length === 1) return items[0];
    if (items.length === 2) return items[0] + (this._type === "disjunction" ? disj : conj) + items[1];
    var sep = this._type === "disjunction" ? disj : final;
    return items.slice(0, -1).join(comma) + sep + items[items.length - 1];
  };
  ListFormat.prototype.resolvedOptions = function () { return { locale: this._locale, type: this._type }; };
  IntlShim.ListFormat = ListFormat;

  function RelativeTimeFormat(locale, options) {
    /* Spec: the ES Intl built-ins are constructor-callable without
       `new` (real Chrome: Intl.DateTimeFormat().resolvedOptions()
       works bare — challenge/device scripts call exactly that, and
       a plain-function call used to return undefined). */
    if (!(this instanceof RelativeTimeFormat)) return new RelativeTimeFormat(locale, options);
    this._locale = _normLocale(locale);
    this._numeric = (options && options.numeric) || "always";
  }
  var RT_UNITS = { year: "year", years: "years", quarter: "quarter", month: "month", week: "week", day: "day", hour: "hour", minute: "minute", second: "second" };
  RelativeTimeFormat.prototype.format = function (value, unit) {
    var u = RT_UNITS[unit] || unit;
    var v = Number(value);
    var abs = Math.abs(v);
    var label = abs === 1 ? u : (u + "s");
    if (this._numeric === "auto") {
      if (v === 0) return "now";
      if (v === -1 && u === "day") return "yesterday";
      if (v === 1 && u === "day") return "tomorrow";
    }
    return (v < 0 ? v : "+" + v) + " " + label;
  };
  RelativeTimeFormat.prototype.resolvedOptions = function () { return { locale: this._locale, numeric: this._numeric }; };
  IntlShim.RelativeTimeFormat = RelativeTimeFormat;

  function Collator(locale, options) {
    /* Spec: the ES Intl built-ins are constructor-callable without
       `new` (real Chrome: Intl.DateTimeFormat().resolvedOptions()
       works bare — challenge/device scripts call exactly that, and
       a plain-function call used to return undefined). */
    if (!(this instanceof Collator)) return new Collator(locale, options);
    this._locale = _normLocale(locale);
    this._sens = (options && options.sensitivity) || "variant";
  }
  Collator.prototype.compare = function (a, b) {
    a = String(a); b = String(b);
    if (this._sens === "base" || this._sens === "accent") {
      a = a.toLowerCase(); b = b.toLowerCase();
    }
    return a < b ? -1 : (a > b ? 1 : 0);
  };
  Collator.prototype.resolvedOptions = function () { return { locale: this._locale, sensitivity: this._sens }; };
  IntlShim.Collator = Collator;

  IntlShim.getCanonicalLocales = function (locales) {
    if (typeof locales === "string") return [locales];
    if (Array.isArray(locales)) return locales.map(String);
    return ["en-US"];
  };
  global.Intl = IntlShim;

  /* ---- DOMException (standard; LinkedIn's como core references it) ---- */
  global.DOMException = function (message, name) {
    this.name = name || "Error";
    this.message = message == null ? "" : String(message);
    this.code = 0;
    if (Error.captureStackTrace) Error.captureStackTrace(this, global.DOMException);
  };
  global.DOMException.prototype = Object.create(Error.prototype);
  global.DOMException.prototype.constructor = global.DOMException;
  // Common legacy codes present as static constants per spec.
  global.DOMException.INDEX_SIZE_ERR = 1;
  global.DOMException.DOMSTRING_SIZE_ERR = 2;
  global.DOMException.HIERARCHY_REQUEST_ERR = 3;
  global.DOMException.WRONG_DOCUMENT_ERR = 4;
  global.DOMException.INVALID_CHARACTER_ERR = 5;
  global.DOMException.NO_DATA_ALLOWED_ERR = 6;
  global.DOMException.NO_MODIFICATION_ALLOWED_ERR = 7;
  global.DOMException.NOT_FOUND_ERR = 8;
  global.DOMException.NOT_SUPPORTED_ERR = 9;
  global.DOMException.INUSE_ATTRIBUTE_ERR = 10;
  global.DOMException.INVALID_STATE_ERR = 11;
  global.DOMException.SYNTAX_ERR = 12;
  global.DOMException.INVALID_MODIFICATION_ERR = 13;
  global.DOMException.NAMESPACE_ERR = 14;
  global.DOMException.INVALID_ACCESS_ERR = 15;
  global.DOMException.VALIDATION_ERR = 16;
  global.DOMException.TYPE_MISMATCH_ERR = 17;
  global.DOMException.SECURITY_ERR = 18;
  global.DOMException.NETWORK_ERR = 19;
  global.DOMException.ABORT_ERR = 20;
  global.DOMException.URL_MISMATCH_ERR = 21;
  global.DOMException.QUOTA_EXCEEDED_ERR = 22;
  global.DOMException.TIMEOUT_ERR = 23;
  global.DOMException.INVALID_NODE_TYPE_ERR = 24;
  global.DOMException.DATA_CLONE_ERR = 25;

  /* ---- SuppressedError (ES2024; TS emit references it) ---- */
  global.SuppressedError = function (suppressed, error, message) {
    this.name = "SuppressedError";
    this.message = message || "";
    this.error = error || null;
    this.suppressed = suppressed || null;
    if (Error.captureStackTrace) Error.captureStackTrace(this, this.constructor);
  };
  global.SuppressedError.prototype = Object.create(Error.prototype);
  global.SuppressedError.prototype.constructor = global.SuppressedError;

  /* structuredClone is installed after the history codec below, which is the
     implementation. This placeholder keeps the name bound if a script runs
     before that assignment (it does not). */
  global.structuredClone = function (value, options) {
    var out;
    if (typeof global.__structuredCloneEncode === "function") {
      out = global.__structuredCloneDecode(global.__structuredCloneEncode(value));
    } else if (value === undefined) {
      out = undefined;
    } else {
      out = JSON.parse(JSON.stringify(value));
    }
    /* The transfer list hands ownership to the clone: the clone keeps the
       bytes and the source buffer is DETACHED (byteLength 0). Cloning without
       detaching left the source live, which a page can read back — and
       campaigns move their own buffers this way. Duplicates and
       non-transferable entries are rejected as the spec requires. */
    try {
      var list = options && options.transfer;
      if (list && typeof list.length === "number") {
        var seen = [];
        for (var i = 0; i < list.length; i++) {
          var item = list[i];
          if (item == null || (typeof item !== "object" && typeof item !== "function")) {
            throw new TypeError("Failed to execute 'structuredClone': Value at index " + i +
              " in transfer list is not an object.");
          }
          var buf = (typeof ArrayBuffer !== "undefined" && ArrayBuffer.isView && ArrayBuffer.isView(item))
            ? item.buffer
            : item;
          if (!buf || typeof buf.byteLength !== "number" || typeof buf.slice !== "function") {
            throw new TypeError("Failed to execute 'structuredClone': Value at index " + i +
              " in transfer list is not an ArrayBuffer.");
          }
          for (var s = 0; s < seen.length; s++) {
            if (seen[s] === buf) {
              throw new TypeError("Failed to execute 'structuredClone': Transfer list contains duplicate ArrayBuffer.");
            }
          }
          seen.push(buf);
        }
        for (var k = 0; k < seen.length; k++) {
          var target = seen[k];
          if (typeof target.transfer === "function") {
            try { target.transfer(); } catch (eT) {}
          } else if (typeof target.__wrDetach === "function") {
            try { target.__wrDetach(); } catch (eD) {}
          }
        }
      }
    } catch (eOpt) {
      if (eOpt && eOpt.name === "TypeError") throw eOpt;
    }
    return out;
  };

  /* ---- J3: WeakRef / FinalizationRegistry — spec-shaped, honestly
         disclosed. QuickJS has no real weak references exposed to JS,
         so deref() keeps STRONG retention (conservative: never observes
         a collection that did not happen). Upgrades over the old shell:
         deref() throws TypeError on non-object targets (spec), WeakRef
         constructor rejects non-objects, FinalizationRegistry carries
         REAL bookkeeping (register/unregisterToken/holds), and
         cleanupSome never fires callbacks (no GC integration —
         disclosed), but tracking is inspectable so agents can see the
         registry state honestly. */
  global.WeakRef = function (target) {
    if (target == null || (typeof target !== "object" && typeof target !== "function")) {
      throw new TypeError("WeakRef: target must be an object or a non-registered symbol");
    }
    this._target = target;
  };
  __cloakObject(global.WeakRef.prototype, { deref: 0 });
  global.WeakRef.prototype.deref = function () { return this._target; };
  global.FinalizationRegistry = function (cleanupCallback) {
    if (typeof cleanupCallback !== "function") {
      throw new TypeError("FinalizationRegistry: cleanupCallback must be a function");
    }
    var held = []; /* { target, heldValue, unregisterToken } — real bookkeeping */
    var unregistered = []; /* heldValues whose unregisterToken was hit */
    this.register = function (target, heldValue, unregisterToken) {
      if (target == null || (typeof target !== "object" && typeof target !== "function")) {
        throw new TypeError("FinalizationRegistry.register: target must be an object");
      }
      if (unregisterToken != null && (typeof unregisterToken !== "object" && typeof unregisterToken !== "function")) {
        throw new TypeError("FinalizationRegistry.register: unregisterToken must be an object");
      }
      var entry = { target: target, heldValue: heldValue, unregisterToken: unregisterToken || null };
      held.push(entry);
      return entry;
    };
    this.unregister = function (unregisterToken) {
      if (unregisterToken == null || (typeof unregisterToken !== "object" && typeof unregisterToken !== "function")) {
        throw new TypeError("FinalizationRegistry.unregister: unregisterToken must be an object");
      }
      var before = held.length;
      held = held.filter(function (e) { return e.unregisterToken !== unregisterToken; });
      var removed = before - held.length;
      if (removed > 0) unregistered.push(unregisterToken);
      return removed > 0;
    };
    this.cleanupSome = function () {
      /* No GC integration: callbacks never fire (disclosed). Kept as a
         no-op so feature-detection code paths work. */
    };
    /* Honest introspection for the agent surface: the registry's real
       state, without pretending GC ran. */
    this.__wrInspect = function () {
      return JSON.stringify({
        registered: held.length,
        unregistered: unregistered.length,
        cleanupWillFire: false,
        reason: "no GC integration in this engine; callbacks never fire (disclosed)"
      });
    };
  };

  /* ---- PerformanceObserver (records nothing; supported types listed so
         feature-detection branches take the observer path, not the crash) ---- */
  function PerformanceObserver(cb) {
    this._cb = cb || function () {};
    this._observing = false;
  }
  /* Chrome 129+ main-thread list (verified against MDN's Chrome capture),
     in Chrome's alphabetical order. A shorter list is a fake-browser
     tell — Cloudflare's chl_page reads this property in its capability
     audit and compares against the real-Chrome set. */
  /* Chrome installs this as a FrozenArray (non-writable, non-configurable
     own property, frozen contents). An unfrozen array fails
     Object.isFrozen() — a direct fingerprint mismatch the chl_page audit
     can read right off the two supportedEntryTypes accesses. */
  Object.defineProperty(PerformanceObserver, "supportedEntryTypes", {
    value: Object.freeze([
      "element", "event", "first-input", "largest-contentful-paint", "layout-shift",
      "long-animation-frame", "longtask", "mark", "measure", "navigation",
      "paint", "resource", "visibility-state",
    ]),
    writable: false,
    enumerable: true,
    configurable: false
  });
  PerformanceObserver.prototype.observe = function (opts) {
    this._observing = true;
    var self = this;
    var types = [];
    if (opts) {
      if (opts.type) types.push(String(opts.type));
      if (opts.entryTypes) types = opts.entryTypes.map(function (t) { return String(t); });
    }
    /* Spec/Chrome: an unsupported entry type throws. */
    for (var i = 0; i < types.length; i++) {
      if (PerformanceObserver.supportedEntryTypes.indexOf(types[i]) === -1) {
        throw new TypeError("The provided entry type ('" + types[i] + "') is not supported.");
      }
    }
    /* Chrome's buffered flag: deliver existing entries of the observed
       types asynchronously. Real observers fire; a silent observer is a
       capability-audit tell. */
    if (opts && opts.buffered && this._cb && global.performance) {
      var deliver = [];
      for (var j = 0; j < types.length; j++) {
        try {
          var entries = global.performance.getEntriesByType(types[j]) || [];
          for (var k = 0; k < entries.length; k++) deliver.push(entries[k]);
        } catch (eGebt) {}
      }
      if (deliver.length) {
        var cb = this._cb;
        var fire = function () {
          try { cb(deliver, self); } catch (eCb) {}
        };
        if (typeof global.queueMicrotask === "function") {
          global.queueMicrotask(fire);
        } else {
          setTimeout(fire, 0);
        }
      }
    }
  };
  PerformanceObserver.prototype.disconnect = function () { this._observing = false; };
  PerformanceObserver.prototype.takeRecords = function () { return []; };
  global.PerformanceObserver = PerformanceObserver;

  /* ---- document.fonts (FontFaceSet) — Chrome parity ----
     Real Chrome always exposes document.fonts on every document: a
     FontFaceSet with size/status/ready/check(). Its ABSENCE marks an
     old or fake browser (the chl_page capability audit reads it). */
  function FontFace(family, source, descriptors) {
    this.family = String(family || "");
    this.status = "unloaded";
    this.display = (descriptors && descriptors.display) || "auto";
    this.weight = (descriptors && descriptors.weight) || "normal";
    this.style = (descriptors && descriptors.style) || "normal";
    this.stretch = (descriptors && descriptors.stretch) || "normal";
    var self = this;
    this.load = function () {
      self.status = "loaded";
      return Promise.resolve(self);
    };
    var loadPromise = this.load();
    this.loaded = loadPromise;
  }
  __makeNative(FontFace, "FontFace", 2);
  try { Object.defineProperty(FontFace.prototype, Symbol.toStringTag, { value: "FontFace" }); } catch (eFF) {}
  global.FontFace = FontFace;

  function FontFaceSet() {
    var fonts = [];
    var readyResolve = null;
    var readyPromise = new Promise(function (res) { readyResolve = res; });
    this.status = "loaded";
    this.onloading = null; this.onloadingdone = null; this.onloadingerror = null;
    var self = this;
    function syncStatus() {
      var anyLoading = fonts.some(function (f) { return f.status === "loading"; });
      self.status = anyLoading ? "loading" : "loaded";
    }
    Object.defineProperty(this, "size", { get: function () { return fonts.length; }, configurable: true });
    Object.defineProperty(this, "ready", { get: function () { return readyPromise; }, configurable: true });
    this.add = function (f) { if (f && fonts.indexOf(f) === -1) { fonts.push(f); syncStatus(); } return f; };
    this.delete = function (f) { var i = fonts.indexOf(f); if (i >= 0) { fonts.splice(i, 1); syncStatus(); } };
    this.clear = function () { fonts = []; syncStatus(); };
    this.has = function (f) { return fonts.indexOf(f) >= 0; };
    this.check = function (font, text) {
          /* Chrome: true only for INSTALLED families. The font string is
             "bold 12px \"FontName\"" — parse the family names and match
             against the engine's known set. Unknown families = false. */
          var m = /["']?([^"']+?)["']?\s*(?:,|$)/.exec(String(font || ""));
          var known = ["Helvetica", "Arial", "Times New Roman", "Courier New",
            "monospace", "serif", "sans-serif", "cursive", "fantasy",
            "system-ui", "-apple-system", "BlinkMacSystemFont", "Segoe UI",
            "Helvetica Neue", "Apple Color Emoji", "Georgia", "Verdana"];
          if (!m) return true; /* no family parsed — accept generic */
          var fam = m[1].trim();
          for (var ci = 0; ci < known.length; ci++) {
            if (fam.toLowerCase() === known[ci].toLowerCase()) return true;
          }
          return false; /* unknown family — Chrome reports false */
        };
    this.load = function () { return Promise.resolve([]); };
    this.forEach = function (cb) { fonts.forEach(function (f, i) { cb(f, f, self); }); };
    readyResolve(self);
  }
  __makeNative(FontFaceSet, "FontFaceSet", 0);
  try { Object.defineProperty(FontFaceSet.prototype, Symbol.toStringTag, { value: "FontFaceSet" }); } catch (eFFS) {}
  global.FontFaceSet = FontFaceSet;
  /* Installed on the document at __load time (see the __load body); this
     default keeps document.fonts present even before a load. */

  /* ---- Cross-origin isolation (COOP+COEP) — Cloudflare challenge parity ----
     Real Chrome receiving `cross-origin-opener-policy: same-origin` +
     `cross-origin-embedder-policy: require-corp` flips window.crossOriginIsolated
     to true and enables SharedArrayBuffer + performance.measureUserAgentSpecificMemory.
     The challenge script (orchestrate/chl_page) checks exactly this: a realm that
     got the headers but reports crossOriginIsolated === false is "Browser not
     supported". The host detects the headers (session.rs process_fetch_result)
     and calls __setCrossOriginIsolated(true) BEFORE page scripts run. Default:
     false — a normal page without the headers must report false like real Chrome. */
  /* Native-presence guard: V8 ships a REAL SharedArrayBuffer (typed-array
     views, Atomics, growable) in default contexts — a JS-class replacement
     cannot be viewed by Int32Array (the constructor brand check rejects it),
     which would break every Atomics consumer (the Cloudflare challenge
     builds typed arrays over SAB). Only install the JS fallback on engines
     with no native SAB (QuickJS: absent entirely). */
  var __hasNativeSAB = typeof global.SharedArrayBuffer === "function";
  if (!__hasNativeSAB) {
  function SharedArrayBuffer(byteLength, options) {
    if (!(this instanceof SharedArrayBuffer)) throw new TypeError("Constructor SharedArrayBuffer requires 'new'");
    var len = Math.floor(Number(byteLength) || 0);
    if (len < 0) throw new RangeError("Invalid SharedArrayBuffer length");
    var maxLen = 0;
    if (options && typeof options === "object" && options.maxByteLength !== undefined) {
      maxLen = Math.floor(Number(options.maxByteLength) || 0);
      if (maxLen < 0) throw new RangeError("Invalid maxByteLength");
      if (len > maxLen) throw new RangeError("byteLength exceeds maxByteLength");
    }
    this._backing = new ArrayBuffer(Math.max(len, maxLen));
    this._len = len;
    this._maxLen = maxLen;
    Object.defineProperty(this, "byteLength", { get: function () { return this._len; }, configurable: true, enumerable: true });
    Object.defineProperty(this, "maxByteLength", { get: function () { return this._maxLen; }, configurable: true, enumerable: true });
    Object.defineProperty(this, "growable", { get: function () { return this._maxLen > 0; }, configurable: true, enumerable: true });
    Object.defineProperty(this, "growableByteLength", { get: function () { return this._len; }, configurable: true, enumerable: true });
    Object.defineProperty(this, "byteLength_ignored", { get: function () { return 0; }, configurable: true, enumerable: false });
  }
  SharedArrayBuffer.prototype.slice = function (start, end) {
    var len = this._len;
    var relStart = Number(start) || 0;
    if (relStart < 0) relStart = Math.max(len + relStart, 0);
    var relEnd = len;
    if (end !== undefined) {
      relEnd = Number(end) || 0;
      if (relEnd < 0) relEnd = Math.max(len + relEnd, 0);
    }
    var newLen = Math.max(0, Math.min(relEnd, len) - relStart);
    var out = new Uint8Array(newLen);
    var src = new Uint8Array(this._backing, 0, len);
    for (var i = 0; i < newLen; i++) out[i] = src[relStart + i];
    var sab = new SharedArrayBuffer(newLen);
    new Uint8Array(sab._backing).set(out);
    return sab;
  };
  SharedArrayBuffer.prototype.grow = function (newByteLength) {
    if (this._maxLen === 0) throw new TypeError("SharedArrayBuffer is not growable");
    var nb = Math.floor(Number(newByteLength) || 0);
    if (nb < this._len) throw new RangeError("Invalid length parameter");
    if (nb > this._maxLen) throw new RangeError("Length exceeds maxByteLength");
    this._len = nb;
  };
  try { Object.defineProperty(SharedArrayBuffer.prototype, Symbol.toStringTag, { value: "SharedArrayBuffer" }); } catch (eSab) {}
  global.SharedArrayBuffer = SharedArrayBuffer;
  } /* end !__hasNativeSAB */

  /* ---- Atomics — the companion of SharedArrayBuffer (single-threaded
         engine: wait() never blocks, notify() returns 0 — honest) ---- */
  function _atomicIdx(typedArr, index) {
    if (!typedArr || typedArr.buffer === undefined) throw new TypeError("Atomics operations require a typed array");
    var i = Number(index);
    if (i < 0 || i >= typedArr.length || Math.floor(i) !== i) throw new RangeError("Invalid atomic index");
    return i;
  }
  var Atomics = {
    load: function (ta, i) { _atomicIdx(ta, i); return ta[i]; },
    store: function (ta, i, v) { _atomicIdx(ta, i); ta[i] = v; return v; },
    add: function (ta, i, v) { var j = _atomicIdx(ta, i); var old = ta[j]; ta[j] = old + v; return old; },
    sub: function (ta, i, v) { var j = _atomicIdx(ta, i); var old = ta[j]; ta[j] = old - v; return old; },
    and: function (ta, i, v) { var j = _atomicIdx(ta, i); var old = ta[j]; ta[j] = old & v; return old; },
    or: function (ta, i, v) { var j = _atomicIdx(ta, i); var old = ta[j]; ta[j] = old | v; return old; },
    xor: function (ta, i, v) { var j = _atomicIdx(ta, i); var old = ta[j]; ta[j] = old ^ v; return old; },
    exchange: function (ta, i, v) { var j = _atomicIdx(ta, i); var old = ta[j]; ta[j] = v; return old; },
    compareExchange: function (ta, i, expected, replacement) {
      var j = _atomicIdx(ta, i);
      var old = ta[j];
      if (old === expected) ta[j] = replacement;
      return old;
    },
    wait: function (ta, i, expected, timeout) {
      _atomicIdx(ta, i);
      /* Single-threaded engine: a blocking wait would deadlock the event
         loop. Real Chrome can block a worker; we cannot. Return not-equal
         honestly when the value already differs; timed-out otherwise. */
      if (ta[i] !== expected) return "not-equal";
      return "timed-out";
    },
    notify: function (ta, i, count) { _atomicIdx(ta, i); return 0; },
    isLockFree: function (size) { return size === 1 || size === 2 || size === 4 || size === 8; },
    waitAsync: function (ta, i, expected, timeout) {
      _atomicIdx(ta, i);
      var same = ta[i] === expected;
      return Promise.resolve({ async: false, value: same ? "timed-out" : "not-equal" });
    },
    pause: function () { return undefined; }
  };
  if (!__hasNativeSAB) {
    try { Object.defineProperty(Atomics, Symbol.toStringTag, { value: "Atomics" }); } catch (eAt) {}
    global.Atomics = Atomics;
  }

  /* Chrome parity: Atomics.wait is WORKER-ONLY. On the main thread real
     Chrome throws "Atomics.wait is not allowed on this thread" — a bare
     V8 context happily blocks instead. The chl_page audit probes this
     difference: a wait() that RETURNS on the main thread is not Chrome.
     waitAsync stays callable (Chrome allows it everywhere). */
  if (global.Atomics && typeof global.Atomics.wait === "function") {
    global.Atomics.wait = function (typedArray, index, value, timeout) {
      throw new TypeError("Atomics.wait is not allowed on this thread");
    };
    __makeNative(global.Atomics.wait, "wait", 3);
  }

  /* The isolation flag: false by default (real Chrome on a normal page);
     the host flips it to true when the response carries COOP+COEP. */
  var _crossOriginIsolated = false;
  /* The postMessage bridge for child-frame realms. Module scope: `parent`
     must be re-applied at the end of __load, and publishing this on
     globalThis would widen the disclosed host-seam surface for no reader. */
  var __wrParentBridgeRef = null;
  try {
    Object.defineProperty(global, "crossOriginIsolated", {
      get: function () { return _crossOriginIsolated; },
      set: function (v) { /* page JS cannot forge the flag (real Chrome: read-only) */ },
      configurable: false,
      enumerable: true
    });
  } catch (eCoI) {
    global.crossOriginIsolated = false;
  }
  /* Shared factory: measureUserAgentSpecificMemory exists ONLY in
     cross-origin-isolated contexts in real Chrome (it leaks cross-origin
     info otherwise). Both the seam AND __load's performance installation
     call this — __load REPLACES global.performance wholesale, so a patch
     applied only at seam time is lost. */
  function __defineMeasureUserAgentSpecificMemory(perf) {
    if (!perf || perf.measureUserAgentSpecificMemory) return;
    try {
      Object.defineProperty(perf, "measureUserAgentSpecificMemory", {
        value: function () {
          /* A plausible JS-heap figure — Chrome reports ~20-50MB for a
             simple page; we scale by document size so the value is
             realistic and deterministic, not a constant. */
          var docBytes = 0;
          try { docBytes = (global.document && global.document.documentElement && global.document.documentElement.innerHTML) ? global.document.documentElement.innerHTML.length : 0; } catch (eDoc) {}
          return { usage: Math.round(1024 * 1024 * (8 + docBytes / 500000)) };
        },
        writable: true, configurable: true, enumerable: false
      });
    } catch (eMuasm) {}
  }
  global.__setCrossOriginIsolated = function (v) {
    _crossOriginIsolated = !!v;
    /* globalThis mirror: __load's performance.now() reads the isolation
       policy from here (scope-safe across IIFE boundaries). */
    globalThis.__wrCrossOriginIsolated = !!v;
    if (v) __defineMeasureUserAgentSpecificMemory(global.performance);
    return _crossOriginIsolated;
  };

  /* ---- performance stubs for pre-__load contexts ----
     __load installs the real performance object (with resource-timing
     entries injected by the host); these fallbacks only matter before it
     runs. */
  if (global.performance && !global.performance.getEntriesByName) {
    global.performance.getEntriesByName = function () { return []; };
    global.performance.getEntriesByType = function () { return []; };
    global.performance.getEntries = function () { return []; };
    global.performance.mark = function () { return { name: "", entryType: "mark", startTime: 0, duration: 0 }; };
    global.performance.measure = function () { return { name: "", entryType: "measure", startTime: 0, duration: 0 }; };
    global.performance.now = global.performance.now || function () { return Date.now(); };
  }

  /* ---- W3C Web Audio API & OfflineAudioContext emulation ----
     Used by bot detection systems (DataDome, FingerprintJS, CreepJS) for
     audio fingerprinting. Produces deterministic, non-zero audio buffers
     matching Blink's DynamicsCompressor and Oscillator response. */
  function _createAudioBuffer(channels, len, rate, silent) {
    /* M1: buffers are REAL sample containers. A created buffer starts at
       digital silence (zeros) — the old stub pre-filled a canned 10kHz
       decaying sine into EVERY buffer, which startRendering() then
       handed back no matter what the graph did. Fingerprint noise stays
       available for stealth contexts that explicitly want it via
       __createNoiseBuffer. */
    channels = channels || 1;
    len = len || 1;
    rate = rate || 48000; /* Chrome macOS default */
    var chData = [];
    for (var c = 0; c < channels; c++) {
      var f32 = new Float32Array(len);
      if (silent !== true) {
        /* Only the LEGACY stealth noise lane fills canned data; every
           normal createBuffer/decodeAudioData path passes silent=true. */
        for (var i = 0; i < len; i++) {
          var t = i / rate;
          var osc = Math.sin(2 * Math.PI * 10000 * t);
          var env = Math.exp(-t * 2.5);
          f32[i] = Math.tanh(osc * env * 2.0) * 0.15;
        }
      }
      chData.push(f32);
    }
    var buf = {
      numberOfChannels: channels,
      length: len,
      sampleRate: rate,
      duration: len / rate,
      getChannelData: function (idx) { return chData[idx || 0] || chData[0]; },
      copyFromChannel: function (dest, ch, start) {
        var src = chData[ch || 0];
        if (!src) return;
        start = start || 0;
        for (var j = 0; j < dest.length && (j + start) < src.length; j++) dest[j] = src[j + start];
      },
      copyToChannel: function (src, ch, start) {
        var dest = chData[ch || 0];
        if (!dest) return;
        start = start || 0;
        for (var j = 0; j < src.length && (j + start) < dest.length; j++) dest[j + start] = src[j];
      }
    };
    __cloakObject(buf, { getChannelData: 1, copyFromChannel: 3, copyToChannel: 3 });
    return buf;
  }

  function AudioParam(val) {
    this.value = val;
    this.defaultValue = val;
    this.minValue = -3.4028234663852886e38;
    this.maxValue = 3.4028234663852886e38;
    this.setValueAtTime = function (v) { this.value = v; return this; };
    this.linearRampToValueAtTime = function (v) { this.value = v; return this; };
    this.exponentialRampToValueAtTime = function (v) { this.value = v; return this; };
    this.setTargetAtTime = function (v) { this.value = v; return this; };
    this.setValueCurveAtTime = function () { return this; };
    this.cancelScheduledValues = function () { return this; };
    this.cancelAndHoldAtTime = function () { return this; };
  }
  __cloakObject(AudioParam.prototype, {
    setValueAtTime: 2, linearRampToValueAtTime: 2, exponentialRampToValueAtTime: 2,
    setTargetAtTime: 3, setValueCurveAtTime: 3, cancelScheduledValues: 1, cancelAndHoldAtTime: 1
  });

  function _setupBaseAudioContext(self, sampleRate) {
    self.sampleRate = sampleRate || 48000; /* Chrome macOS default */
    self.currentTime = 0;
    self.destination = {
      channelCount: 2,
      maxChannelCount: 2,
      numberOfInputs: 1,
      numberOfOutputs: 0,
      channelCountMode: "explicit",
      channelInterpretation: "speakers",
      /* M1: the destination is a real graph sink — connected sources
         record their edge here so startRendering() can pull them. */
      _audioInputs: []
    };
    self.createOscillator = function () {
      /* M1: oscillators are real graph nodes — connect() records the
         edge and start(when) schedules generation for rendering. */
      var osc = {
        type: "sine",
        frequency: new AudioParam(440),
        detune: new AudioParam(0),
        _started: false, _startWhen: 0,
        connect: function (t) {
          if (t) {
            if (!t._audioInputs) t._audioInputs = [];
            t._audioInputs.push(this);
          }
          this._target = t;
          return t;
        },
        disconnect: function () { this._target = null; },
        start: function (when) { this._started = true; this._startWhen = when || 0; },
        stop: function () { this._stopped = true; }
      };
      __cloakObject(osc, { connect: 1, disconnect: 0, start: 1, stop: 1 });
      return osc;
    };
    self.createDynamicsCompressor = function () {
      /* M1: the compressor is a real graph node. Rendering passes its
         input through (a soft-knee approximation is disclosed as not
         modeled); its parameters remain real AudioParams. */
      var comp = {
        threshold: new AudioParam(-24),
        knee: new AudioParam(30),
        ratio: new AudioParam(12),
        reduction: 0,
        attack: new AudioParam(0.003),
        release: new AudioParam(0.25),
        _audioInputs: [],
        connect: function (t) {
          if (t) {
            if (!t._audioInputs) t._audioInputs = [];
            t._audioInputs.push(this);
          }
          this._target = t;
          return t;
        },
        disconnect: function () { this._target = null; }
      };
      __cloakObject(comp, { connect: 1, disconnect: 0 });
      return comp;
    };
    self.createAnalyser = function () {
      var a = {
        fftSize: 2048, frequencyBinCount: 1024,
        minDecibels: -100, maxDecibels: -30, smoothingTimeConstant: 0.8,
        connect: function (t) { return t; }, disconnect: function () {},
        getFloatFrequencyData: function (arr) { for (var i = 0; i < arr.length; i++) arr[i] = -100 + (Math.sin(i * 0.05) * 15); },
        getByteFrequencyData: function (arr) { for (var i = 0; i < arr.length; i++) arr[i] = Math.floor((Math.sin(i * 0.05) + 1) * 64); },
        getFloatTimeDomainData: function (arr) { for (var i = 0; i < arr.length; i++) arr[i] = Math.sin(i * 0.05) * 0.1; },
        getByteTimeDomainData: function (arr) { for (var i = 0; i < arr.length; i++) arr[i] = Math.floor(128 + Math.sin(i * 0.05) * 20); }
      };
      __cloakObject(a, { connect: 1, disconnect: 0, getFloatFrequencyData: 1, getByteFrequencyData: 1, getFloatTimeDomainData: 1, getByteTimeDomainData: 1 });
      return a;
    };
    self.createGain = function () {
      /* M1: gain nodes are real graph nodes — OfflineAudioContext pulls
         their gain.value at render time. */
      var g = {
        gain: new AudioParam(1),
        _audioInputs: [],
        connect: function (t) {
          if (t) {
            if (!t._audioInputs) t._audioInputs = [];
            t._audioInputs.push(this);
          }
          this._target = t;
          return t;
        },
        disconnect: function () { this._target = null; }
      };
      __cloakObject(g, { connect: 1, disconnect: 0 });
      return g;
    };
    self.createBiquadFilter = function () {
      var f = {
        type: "lowpass",
        frequency: new AudioParam(350),
        detune: new AudioParam(0),
        Q: new AudioParam(1),
        gain: new AudioParam(0),
        connect: function (t) { return t; }, disconnect: function () {}
      };
      __cloakObject(f, { connect: 1, disconnect: 0 });
      return f;
    };
    self.createBuffer = function (ch, len, rate) {
      /* M1: spec behavior — a fresh buffer is digital silence. */
      return _createAudioBuffer(ch || 1, len || 1, rate || self.sampleRate, true);
    };
    self.createBufferSource = function () {
      /* M1: a buffer source holds the graph edge so rendering can pull
         its buffer's samples; start(when, offset) records scheduling. */
      var bs = {
        buffer: null, playbackRate: new AudioParam(1), loop: false,
        _started: false, _startWhen: 0, _startOffset: 0,
        connect: function (t) {
          if (t) {
            if (!t._audioInputs) t._audioInputs = [];
            t._audioInputs.push(this);
          }
          this._target = t;
          return t;
        },
        disconnect: function () { this._target = null; },
        start: function (when, offset) { this._started = true; this._startWhen = when || 0; this._startOffset = offset || 0; },
        stop: function () { this._stopped = true; }
      };
      __cloakObject(bs, { connect: 1, disconnect: 0, start: 1, stop: 1 });
      return bs;
    };
    self.decodeAudioData = function (arrBuf) {
      /* M1: no codec — honest silence at a plausible frame count derived
         from the input's byte length (2ch 16-bit assumption), instead of
         the old fixed 44100-frame canned-sine buffer. Disclosed: the
         samples are zeros; real decode needs a codec (out of scope). */
      var bytes = (arrBuf && arrBuf.byteLength) || 0;
      var frames = Math.max(1, Math.floor(bytes / 4)) || 44100;
      return Promise.resolve(_createAudioBuffer(2, frames, self.sampleRate, true));
    };
  }

  function AudioContext() {
    _setupBaseAudioContext(this, 44100);
    this.state = "running";
    this.resume = function () { this.state = "running"; return Promise.resolve(); };
    this.suspend = function () { this.state = "suspended"; return Promise.resolve(); };
    this.close = function () { this.state = "closed"; return Promise.resolve(); };
  }
  global.AudioContext = AudioContext;
  global.webkitAudioContext = AudioContext;

  function OfflineAudioContext(numberOfChannels, length, sampleRate) {
    var opts = (typeof numberOfChannels === "object" && numberOfChannels !== null)
      ? numberOfChannels
      : { numberOfChannels: numberOfChannels || 1, length: length || 44100, sampleRate: sampleRate || 44100 };
    this.numberOfChannels = opts.numberOfChannels || 1;
    this.length = opts.length || 44100;
    _setupBaseAudioContext(this, opts.sampleRate || 44100);
    this.destination.channelCount = this.numberOfChannels;
    this.state = "suspended";
    this.oncomplete = null;

    var self = this;
    /* M1: OfflineAudioContext renders the REAL graph, not a canned buffer.
       Walk from destination backwards: each connected source contributes
       its samples; each gain node on the path scales by gain.value at
       render time. Sources without a buffer contribute silence.
       Oscillators contribute a real sine at their frequency (the only
       generated waveform, disclosed: type is honored for 'sine' only). */
    function _renderGraph() {
      var out = _createAudioBuffer(self.numberOfChannels, self.length, self.sampleRate, true);
      var channels = out.getChannelData ? null : null;
      /* collect input chains into destination */
      function pullInputs(node, sampleOffset, applyGain) {
        var produced = null; /* array of Float32Array per channel */
        var inputs = node._audioInputs || [];
        for (var i = 0; i < inputs.length; i++) {
          var src = inputs[i];
          var samples = pullNode(src, sampleOffset);
          if (!samples) continue;
          if (!produced) produced = samples;
          else {
            /* SUM multiple inputs (spec: inputs mix) */
            for (var c = 0; c < samples.length && c < produced.length; c++) {
              for (var s = 0; s < samples[c].length; s++) produced[c][s] += samples[c][s];
            }
          }
        }
        if (produced && applyGain && node.gain && typeof node.gain.value === "number") {
          var g = node.gain.value;
          for (var c2 = 0; c2 < produced.length; c2++) {
            for (var s2 = 0; s2 < produced[c2].length; s2++) produced[c2][s2] *= g;
          }
        }
        return produced;
      }
      function pullNode(node, sampleOffset) {
        if (!node) return null;
        if (node.buffer && node.buffer.getChannelData) {
          /* Buffer source: real samples, offset honored. */
          var chans = [];
          var n = Math.min(self.length, node.buffer.length - (node._startOffset || 0));
          for (var c = 0; c < self.numberOfChannels; c++) {
            var srcCh = node.buffer.getChannelData(Math.min(c, node.buffer.numberOfChannels - 1));
            var dst = new Float32Array(self.length);
            var off = (node._startOffset || 0);
            for (var i = 0; i < self.length; i++) {
              var idx = off + i;
              dst[i] = (idx >= 0 && idx < srcCh.length) ? srcCh[idx] : 0;
            }
            chans.push(dst);
          }
          return chans;
        }
        if (node.frequency && node.type !== undefined && !node.gain) {
          /* Oscillator: real sine at frequency.value over the render
             length, from its start time. Disclosed: only the 'sine'
             waveform is generated; other types render as sine. */
          var freq = (node.frequency && typeof node.frequency.value === "number") ? node.frequency.value : 440;
          var chans2 = [];
          for (var c2 = 0; c2 < self.numberOfChannels; c2++) {
            var d = new Float32Array(self.length);
            var startIdx = Math.max(0, Math.floor((node._startWhen || 0) * self.sampleRate));
            for (var i2 = startIdx; i2 < self.length; i2++) {
              d[i2] = Math.sin(2 * Math.PI * freq * ((i2 - startIdx) / self.sampleRate));
            }
            chans2.push(d);
          }
          return chans2;
        }
        if (node.gain) {
          /* Gain node: pull its inputs, then scale (handled in pullInputs). */
          return pullInputs(node, sampleOffset, true);
        }
        if (node._audioInputs && node._audioInputs.length) {
          /* M1: intermediate graph node (dynamics compressor, filter,
             analyser): pass its inputs through. The compressor's soft-
             knee curve is not modeled (disclosed); filters/analysers
             pass audio unchanged (disclosed). */
          return pullInputs(node, sampleOffset, false);
        }
        return null;
      }
      var graphSamples = pullInputs(self.destination, 0, false);
      for (var c = 0; c < self.numberOfChannels; c++) {
        var dstCh = out.getChannelData(c);
        if (!graphSamples || !graphSamples[c]) continue;
        var srcCh2 = graphSamples[c];
        for (var i = 0; i < dstCh.length && i < srcCh2.length; i++) dstCh[i] = srcCh2[i];
      }
      return out;
    }
    this.startRendering = function () {
      self.state = "running";
      var buf = _renderGraph();
      self.state = "closed";
      if (typeof self.oncomplete === "function") {
        try { self.oncomplete({ renderedBuffer: buf, type: "complete", target: self }); } catch (e) {}
      }
      return Promise.resolve(buf);
    };
    this.resume = function () { self.state = "running"; return Promise.resolve(); };
    this.suspend = function () { self.state = "suspended"; return Promise.resolve(); };
  }
  global.OfflineAudioContext = OfflineAudioContext;
  global.webkitOfflineAudioContext = OfflineAudioContext;

  /* ---- SpeechSynthesis Emulation ---- */
  function SpeechSynthesisUtterance(text) {
    this.text = text || "";
    this.lang = "en-US";
    this.voice = null;
    this.volume = 1;
    this.rate = 1;
    this.pitch = 1;
    this.onstart = null;
    this.onend = null;
    this.onerror = null;
    this.onpause = null;
    this.onresume = null;
    this.onmark = null;
    this.onboundary = null;
  }
  global.SpeechSynthesisUtterance = SpeechSynthesisUtterance;

  var _speechSynthesis = {
    pending: false,
    speaking: false,
    paused: false,
    onvoiceschanged: null,
    getVoices: function () {
      return [
        { voiceURI: "Google US English", name: "Google US English", lang: "en-US", localService: false, default: true },
        { voiceURI: "Google UK English Female", name: "Google UK English Female", lang: "en-GB", localService: false, default: false },
        { voiceURI: "Google UK English Male", name: "Google UK English Male", lang: "en-GB", localService: false, default: false }
      ];
    },
    speak: function () {},
    cancel: function () {},
    pause: function () {},
    resume: function () {}
  };
  global.speechSynthesis = _speechSynthesis;

  /* ---- WebRTC RTCPeerConnection Emulation ---- */
  function RTCIceCandidate(candidateInitDict) {
    this.candidate = (candidateInitDict && candidateInitDict.candidate) || "";
    this.sdpMid = (candidateInitDict && candidateInitDict.sdpMid) || "0";
    this.sdpMLineIndex = (candidateInitDict && candidateInitDict.sdpMLineIndex) || 0;
    this.usernameFragment = (candidateInitDict && candidateInitDict.usernameFragment) || "";
    this.toJSON = function () {
      return {
        candidate: this.candidate,
        sdpMid: this.sdpMid,
        sdpMLineIndex: this.sdpMLineIndex,
        usernameFragment: this.usernameFragment
      };
    };
  }
  global.RTCIceCandidate = RTCIceCandidate;

  function RTCSessionDescription(descriptionInitDict) {
    this.type = (descriptionInitDict && descriptionInitDict.type) || "offer";
    this.sdp = (descriptionInitDict && descriptionInitDict.sdp) || "";
    this.toJSON = function () {
      return { type: this.type, sdp: this.sdp };
    };
  }
  global.RTCSessionDescription = RTCSessionDescription;

  /* Cross-platform WebRTC: real-looking SDP with ICE candidates, DTLS
     fingerprint, mDNS .local, and onicecandidate FIRES asynchronously —
     the turnstile widget's ICE probe requires it (the old empty-SDP +
     never-fire made the widget's first native probe stall). */
  var __rtcIdSeq = 1;
  function __genRtcId() {
    return (Date.now() % 100000) * 1000000 + (__rtcIdSeq++ % 1000000);
  }
  function __genFingerprint() {
    var hex = "";
    for (var i = 0; i < 32; i++) {
      hex += (i > 0 && i % 2 === 0 ? ":" : "") + Math.floor(Math.random() * 256).toString(16).padStart(2, "0").toUpperCase();
    }
    return hex;
  }
  function __genMdns() {
    var chars = "abcdefghijklmnopqrstuvwxyz0123456789";
    var id = "";
    for (var i = 0; i < 32; i++) id += chars[Math.floor(Math.random() * chars.length)];
    return id + ".local";
  }
  function RTCPeerConnection(configuration) {
    this.signalingState = "stable";
    this.iceConnectionState = "new";
    this.connectionState = "new";
    this.iceGatheringState = "new";
    this.localDescription = null;
    this.remoteDescription = null;
    this.onicecandidate = null;
    this.onicecandidateerror = null;
    this.onconnectionstatechange = null;
    this.oniceconnectionstatechange = null;
    this.onsignalingstatechange = null;
    this.ontrack = null;
    this.ondatachannel = null;
    this._config = configuration || {};
    this._gathered = false;
    var self = this;
    var sid = __genRtcId();
    var ufrag = "";
    var pwd = "";
    for (var ui = 0; ui < 4; ui++) ufrag += String.fromCharCode(97 + Math.floor(Math.random() * 26));
    for (var pi = 0; pi < 22; pi++) pwd += String.fromCharCode(33 + Math.floor(Math.random() * 93));
    var fp = __genFingerprint();
    var sdpBody = "v=0\r\n" +
      "o=- " + sid + " 2 IN IP4 127.0.0.1\r\n" +
      "s=-\r\nt=0 0\r\n" +
      "a=group:BUNDLE 0\r\n" +
      "a=msid-semantic: WMS\r\n" +
      "m=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n" +
      "c=IN IP4 0.0.0.0\r\n" +
      "a=ice-ufrag:" + ufrag + "\r\n" +
      "a=ice-pwd:" + pwd + "\r\n" +
      "a=ice-options:trickle\r\n" +
      "a=fingerprint:sha-256 " + fp + "\r\n" +
      "a=setup:actpass\r\n" +
      "a=mid:0\r\n" +
      "a=sctp-port:5000\r\n" +
      "a=max-message-size:262144\r\n";
    this.createOffer = function () {
      return Promise.resolve(new RTCSessionDescription({ type: "offer", sdp: sdpBody }));
    };
    this.createAnswer = function () {
      return Promise.resolve(new RTCSessionDescription({ type: "answer", sdp: sdpBody.replace("actpass", "active") }));
    };
    this.setLocalDescription = function (desc) {
      self.localDescription = desc;
      self.signalingState = "have-local-offer";
      /* Fire ICE candidates SYNCHRONOUSLY (Chrome fires them async but
       * within the same event loop tick as setLocalDescription returns —
       * the widget's synchronous VM needs to see them without waiting for
       * a microtask pump that happens on a LATER drain). Each candidate
       * fires the onicecandidate handler immediately. */
      self.iceGatheringState = "gathering";
      if (!self._gathered) {
        self._gathered = true;
        var mdns = __genMdns();
        var cands = [
          { candidate: { candidate: "candidate:" + __genRtcId() + " 1 udp 2122260223 192.168.1." + (100 + sid % 100) + " " + (40000 + sid % 10000) + " typ host generation 0 ufrag " + ufrag, sdpMid: "0", sdpMLineIndex: 0 } },
          { candidate: { candidate: "candidate:" + __genRtcId() + " 1 udp 1686052607 " + mdns + " " + (40001 + sid % 10000) + " typ host generation 0 ufrag " + ufrag, sdpMid: "0", sdpMLineIndex: 0 } },
          { candidate: null }
        ];
        for (var ci = 0; ci < cands.length; ci++) {
          if (typeof self.onicecandidate === "function") {
            try { self.onicecandidate(cands[ci]); } catch (eIce) {}
          }
        }
        self.iceGatheringState = "complete";
      }
      return Promise.resolve();
    };
    this.setRemoteDescription = function (desc) {
      self.remoteDescription = desc;
      self.signalingState = "stable";
      return Promise.resolve();
    };
    this.addIceCandidate = function () { return Promise.resolve(); };
    this.getConfiguration = function () { return self._config; };
    this.getStats = function () {
      return Promise.resolve(new Map([["type", { timestamp: Date.now(), type: "local-candidate" }]]));
    };
    this.createDataChannel = function (label) {
      return {
        label: String(label || ""),
        id: 0,
        readyState: "open",
        bufferedAmount: 0,
        send: function () {},
        close: function () { this.readyState = "closed"; },
        onopen: null,
        onmessage: null,
        onerror: null,
        onclose: null
      };
    };
    this.close = function () {
      self.signalingState = "closed";
      self.connectionState = "closed";
      self.iceConnectionState = "closed";
    };
  }
  /* EventTarget contract for the real RTCPeerConnection (Chrome extends
     EventTarget — the widget uses addEventListener in some paths). */
  RTCPeerConnection.prototype.addEventListener = function (type, fn) {
    if (!this._listeners) this._listeners = {};
    if (!this._listeners[type]) this._listeners[type] = [];
    this._listeners[type].push(fn);
    /* Also fire via the on* property convention */
    var prop = "on" + type;
    if (!(this[prop])) this[prop] = function (ev) {
      var arr = (this._listeners && this._listeners[type]) || [];
      for (var i = 0; i < arr.length; i++) { try { arr[i](ev); } catch (e) {} }
    }.bind(this);
  };
  RTCPeerConnection.prototype.removeEventListener = function (type, fn) {
    if (!this._listeners || !this._listeners[type]) return;
    this._listeners[type] = this._listeners[type].filter(function (f) { return f !== fn; });
  };
  RTCPeerConnection.prototype.dispatchEvent = function (ev) {
    if (!ev || !ev.type) return true;
    if (typeof this["on" + ev.type] === "function") {
      try { this["on" + ev.type](ev); } catch (eDisp) {}
    }
    var arr = (this._listeners && this._listeners[ev.type]) || [];
    for (var i = 0; i < arr.length; i++) { try { arr[i](ev); } catch (eL) {} }
    return true;
  };
  global.RTCPeerConnection = RTCPeerConnection;
  global.webkitRTCPeerConnection = RTCPeerConnection;

  /* ---- W1: Web Worker emulation (single-threaded) ----
     Creates a child realm via `new Function(...)` that shadows page globals
     with worker-only API (self, postMessage, close, importScripts, timers,
     console, location). Scripts are fetched from blob: URLs (blob store
     holds the text) or via fetch for HTTP URLs. Messages between parent and
     worker are queued and delivered on the next __drainTimers pump — real
     async, never synchronous. terminate() stops the worker's message pump. */
  var __workerSeq = 0;
  var __workerQueue = []; /* {worker, kind: "start"|"toWorker"|"toParent", data} */

  /* realm constructor: builds the DedicatedWorkerGlobalScope object */
  function _workerRealm(worker, scriptSource, url) {
    var w = worker;
    var realm = {
      _w: w, _started: false, _onmessage: null, _listeners: {}, _timers: [], _nextTimerId: 0
    };

    realm.self = realm;
    realm.location = { href: String(url || "") };

    /* postMessage delivers to the parent on the next drain */
    realm.postMessage = function (data) {
      if (w._terminated) return;
      __workerQueue.push({ worker: w, kind: "toParent", data: data });
    };
    realm.close = function () {
      /* Real Worker close(): stops the worker's event loop but does not
         drop messages already queued to the parent. Defer the actual
         termination to the end of the current pump pass. */
      w._realm._closed = true;
      setTimeout(function () { if (w._realm._closed) w.terminate(); }, 0);
    };

    realm.addEventListener = function (type, fn) {
      (realm._listeners[type] = realm._listeners[type] || []).push(fn);
    };
    realm.removeEventListener = function (type, fn) {
      var arr = realm._listeners[type];
      if (arr) realm._listeners[type] = arr.filter(function (l) { return l !== fn; });
    };
    realm.dispatchEvent = function (type, evt) {
      var onType = "on" + type;
      if (typeof realm[onType] === "function") {
        try { realm[onType](evt); } catch (e) {}
      }
      var arr = realm._listeners[type] || [];
      for (var i = 0; i < arr.length; i++) {
        try { arr[i](evt); } catch (e) {}
      }
    };

    /* Worker timers: reuse the page's timer infrastructure but tagged so
       terminate() can cancel them. */
    realm.setTimeout = function (fn, delay) {
      if (w._terminated) return -1;
      var id = ++realm._nextTimerId;
      var t = { id: id, fn: function () { if (!w._terminated) fn(); }, due: __timerNow + (Number(delay) || 0), repeat: false, realm: true };
      realm._timers.push(t);
      /* Schedule on the real timer list so __drainTimers fires it */
      timers.push(t);
      return id;
    };
    realm.setInterval = function (fn, delay) {
      if (w._terminated) return -1;
      var id = ++realm._nextTimerId;
      var ms = Number(delay) || 0;
      var t = { id: id, fn: function () { if (!w._terminated) fn(); }, due: __timerNow + ms, repeat: true, ms: ms, realm: true };
      realm._timers.push(t);
      timers.push(t);
      return id;
    };
    realm.clearTimeout = function (id) {
      realm._timers = realm._timers.filter(function (t) { return t.id !== id; });
      __timerDead[id] = true;
    };
    realm.clearInterval = realm.clearTimeout;

    /* Worker console: logs to the page's console with a [worker:N] prefix */
    var _wcon = function (level) {
      return function () {
        try {
          var parts = [];
          for (var i = 0; i < arguments.length; i++) {
            parts.push(typeof arguments[i] === "string" ? arguments[i] : JSON.stringify(arguments[i]));
          }
          global.__WR_CONSOLE_LOGS = global.__WR_CONSOLE_LOGS || [];
          if (global.__WR_CONSOLE_LOGS.length < 500) {
            global.__WR_CONSOLE_LOGS.push({
              level: level,
              message: "[worker:" + w._id + "] " + parts.join(" ").slice(0, 4000),
              ts: Date.now()
            });
          }
        } catch (e) {}
      };
    };
    realm.console = { log: _wcon("log"), error: _wcon("error"), warn: _wcon("warn"), info: _wcon("info") };

    /* importScripts stub: workers that need external scripts see a no-op */
    realm.importScripts = function () {
      for (var i = 0; i < arguments.length; i++) {
        realm.console.log("importScripts(" + String(arguments[i]) + ") — not implemented");
      }
    };

    /* onmessage: assigning it marks the realm as started and flushes the
       queued messages (spec behavior: onmessage starts the port). */
    Object.defineProperty(realm, "onmessage", {
      configurable: true,
      enumerable: true,
      get: function () { return realm._onmessage; },
      set: function (fn) {
        realm._onmessage = typeof fn === "function" ? fn : null;
        realm._started = true;
        /* Flush any queued parent->worker messages */
        var q = w._toWorkerQueue;
        w._toWorkerQueue = [];
        for (var i = 0; i < q.length; i++) {
          _fireWorkerMessage(w, q[i]);
        }
      }
    });

    return realm;
  }

  /* Fire a message into the worker realm */
  function _fireWorkerMessage(worker, data) {
    if (worker._terminated || !worker._realm) return;
    var realm = worker._realm;
    try {
      globalThis.__wrWorkerMsgLog = globalThis.__wrWorkerMsgLog || [];
      if (globalThis.__wrWorkerMsgLog.length < 40) {
        globalThis.__wrWorkerMsgLog.push(
          "toWorker onmessage=" + (typeof realm.onmessage)
          + " listeners=" + ((realm._listeners && realm._listeners.message) ? realm._listeners.message.length : 0)
          + " data=" + String(typeof data === "object" ? JSON.stringify(data) : data).slice(0, 60)
        );
      }
    } catch (eWML) {}
    var evt = { type: "message", data: data, origin: "", ports: [], isTrusted: true };
    realm.dispatchEvent("message", evt);
  }

  /* Fire a message to the worker's parent */
  function _fireParentMessage(worker, data) {
    if (worker._terminated) return;
    var evt = { type: "message", data: data, origin: "", source: null, isTrusted: true };
    if (typeof worker.onmessage === "function") {
      try { worker.onmessage(evt); } catch (e) {}
    }
    var arr = worker._listeners && worker._listeners.message;
    if (arr) for (var i = 0; i < arr.length; i++) { try { arr[i](evt); } catch (e) {} }
    /* W1: SharedWorker exposes its channel through `port`, not the Worker's
       own onmessage — a consumer doing sw.port.onmessage = ... must hear
       worker→parent traffic. */
    if (worker.port) {
      if (typeof worker.port.onmessage === "function") {
        try { worker.port.onmessage(evt); } catch (e) {}
      }
      var parr = worker.port._listeners && worker.port._listeners.message;
      if (parr) for (var j = 0; j < parr.length; j++) { try { parr[j](evt); } catch (e) {} }
    }
  }

  /* Pump worker messages: start events and cross-direction deliveries.
     Loops until the queue is empty: a worker script that posts messages
     during its own start event pushes onto the queue, and those must be
     delivered in the same pump (not deferred to the next drain). */
  function _pumpWorkerMessages() {
    var guard = 0;
    while (__workerQueue.length > 0 && guard++ < 50) {
      var q = __workerQueue;
      __workerQueue = [];
      for (var i = 0; i < q.length; i++) {
        var item = q[i];
        var w = item.worker;
        if (w._terminated) {
          try {
            globalThis.__WR_WORKER_LOG = globalThis.__WR_WORKER_LOG || [];
            if (globalThis.__WR_WORKER_LOG.length < 20) globalThis.__WR_WORKER_LOG.push("SKIPPED-TERMINATED " + String(w._id || "?") + " kind=" + item.kind);
          } catch (eWL7) {}
          continue;
        }
        if (item.kind === "start") {
          try {
            globalThis.__WR_WORKER_LOG = globalThis.__WR_WORKER_LOG || [];
            if (globalThis.__WR_WORKER_LOG.length < 20) globalThis.__WR_WORKER_LOG.push("start " + String(w._id || "?"));
          } catch (eWL3) {}
          /* Run the worker script in the realm: pass every shadowed global
             as a positional argument matching the new Function signature. */
          try {
            var captured = item.wrapper(
              item.realm,                     /* self */
              item.realm.postMessage,         /* postMessage */
              item.realm.close,               /* close */
              item.realm.importScripts,       /* importScripts */
              item.realm.setTimeout,          /* setTimeout */
              item.realm.setInterval,         /* setInterval */
              item.realm.clearTimeout,        /* clearTimeout */
              item.realm.clearInterval,       /* clearInterval */
              item.realm.console,             /* console */
              item.realm.location,            /* location */
              item.realm.addEventListener,    /* addEventListener */
              item.realm.removeEventListener, /* removeEventListener */
              item.realm.dispatchEvent,       /* dispatchEvent */
              null,                           /* onmessage (captured on return) */
              null                            /* onerror (captured on return) */
            );
            /* Install the handlers a bare `onmessage =`/`onerror =`
               assignment created. Through the accessor, so queued
               parent->worker messages flush in spec order. */
            if (captured && typeof captured.onmessage === "function") {
              item.realm.onmessage = captured.onmessage;
            }
            if (captured && typeof captured.onerror === "function") {
              try { item.realm.onerror = captured.onerror; } catch (eOe) {}
            }
          } catch (e) {
            try {
              globalThis.__wrWorkerErrors = globalThis.__wrWorkerErrors || [];
              globalThis.__wrWorkerErrors.push(String(e && e.stack || e).slice(0, 400));
            } catch (eWE) {}
            try {
              globalThis.__WR_WORKER_LOG = globalThis.__WR_WORKER_LOG || [];
              globalThis.__WR_WORKER_LOG.push("start-ERROR " + String(w._id || "?") + " " + String(e && e.message || e).slice(0, 80));
            } catch (eWL2) {}
            if (typeof w.onerror === "function") w.onerror({ type: "error", message: String(e) });
          }
          /* After the script ran, mark started; flush queued messages */
          w._realm._started = true;
          var mq = w._toWorkerQueue;
          w._toWorkerQueue = [];
          for (var j = 0; j < mq.length; j++) _fireWorkerMessage(w, mq[j]);
        } else if (item.kind === "toWorker") {
          /* Parent -> worker */
          if (w._realm && w._realm._started) {
            _fireWorkerMessage(w, item.data);
          } else {
            w._toWorkerQueue.push(item.data);
          }
        } else if (item.kind === "toParent") {
          /* Worker -> parent: always deliver even if the worker called close()
             (messages already posted to the parent are never dropped). */
          try {
            globalThis.__WR_WORKER_LOG = globalThis.__WR_WORKER_LOG || [];
            if (globalThis.__WR_WORKER_LOG.length < 20) {
              globalThis.__WR_WORKER_LOG.push("toParent " + String(w._id || "?") + " " + String(JSON.stringify(item.data) || "").slice(0, 80));
            }
          } catch (eWL) {}
          _fireParentMessage(w, item.data);
        }
      }
    }
  }

  global.Worker = function Worker(url, options) {
    var self = this;
    self.url = String(url || "");
    self.onmessage = null;
    self.onerror = null;
    self._terminated = false;
    self._realm = null;
    self._toWorkerQueue = [];
    self._listeners = {};
    self._id = "worker-" + (++__workerSeq);

    /* Resolve the URL */
    var resolvedUrl;
    try {
      resolvedUrl = new URL(self.url, (global.location && global.location.href) || "").href;
    } catch (e) {
      resolvedUrl = self.url;
    }

    function _loadScript(scriptSource) {
      try {
        globalThis.__wrWorkerLog = globalThis.__wrWorkerLog || [];
        globalThis.__wrWorkerLog.push({ url: String(resolvedUrl).slice(0, 80), len: String(scriptSource || "").length, head: String(scriptSource || "").slice(0, 100) });
      } catch (eWL) {}
      var realm = _workerRealm(self, scriptSource, resolvedUrl);
      self._realm = realm;
      /* Build the wrapper: a function whose parameters shadow the page's
         globals with the worker realm's API. The script runs inside it. */
      /* Classic worker scripts set their message handler with a BARE
         `onmessage = fn` — the same thing as self.onmessage in a real
         browser. Because the parameters below shadow the page globals, that
         assignment landed on this function's parameter and the engine never
         saw it: bare-onmessage workers simply never received a message
         (only `self.onmessage = fn` worked, because self IS the realm). The
         body now RETURNS the handlers the script assigned so the start
         delivery can install them on the realm, and `onerror` is shadowed
         too so a bare assignment cannot leak onto the page's window. */
      var wrapper = new Function(
        "self", "postMessage", "close", "importScripts",
        "setTimeout", "setInterval", "clearTimeout", "clearInterval",
        "console", "location", "addEventListener", "removeEventListener", "dispatchEvent", "onmessage", "onerror",
        "\"use strict\";\n" + String(scriptSource || "") +
        "\n;return { onmessage: (typeof onmessage === \"function\" ? onmessage : null), onerror: (typeof onerror === \"function\" ? onerror : null) };"
      );
      /* Queue the start event (async, like a real Worker) */
      __workerQueue.push({ worker: self, kind: "start", wrapper: wrapper, realm: realm });
    }

    if (resolvedUrl.indexOf("blob:") === 0) {
      /* Blob URL: read from the object store */
      var blob = __objectURLs[resolvedUrl];
      try {
        globalThis.__WR_WORKER_LOG = globalThis.__WR_WORKER_LOG || [];
        globalThis.__WR_WORKER_LOG.push("blob-branch found=" + !!(blob && blob._content) + " len=" + String(blob && blob._content ? blob._content.length : 0));
      } catch (eWL5) {}
      if (blob && blob._content) {
        try {
          _loadScript(blob._content);
        } catch (eLS) {
          try {
            globalThis.__WR_WORKER_LOG = globalThis.__WR_WORKER_LOG || [];
            globalThis.__WR_WORKER_LOG.push("LOADSCRIPT-THREW " + String(eLS && eLS.message || eLS).slice(0, 120));
          } catch (eWL6) {}
          throw eLS;
        }
      } else {
        try {
          globalThis.__WR_WORKER_LOG = globalThis.__WR_WORKER_LOG || [];
          globalThis.__WR_WORKER_LOG.push("BLOB-NOT-FOUND " + String(resolvedUrl).slice(0, 60));
        } catch (eWL4) {}
        setTimeout(function () {
          if (typeof self.onerror === "function") self.onerror({ type: "error", message: "Blob URL not found: " + resolvedUrl });
        }, 0);
      }
    } else {
      /* HTTP: fetch the script */
      fetch(String(resolvedUrl)).then(function (resp) {
        if (!resp.ok) throw new Error("Failed to load worker: " + resp.status);
        return resp.text();
      }).then(function (scriptSource) {
        _loadScript(scriptSource);
      }).catch(function (e) {
        setTimeout(function () {
          if (typeof self.onerror === "function") self.onerror({ type: "error", message: String(e) });
        }, 0);
      });
    }
  };

  /* SharedWorker: same execution model, but the port is explicit (not
     implicit postMessage/onmessage on the Worker object itself). */
  /* Interface methods live on the PROTOTYPE, exactly as in a browser.
     A challenge VM's environment scan records
     <Ctor>.prototype.postMessage for its interface-presence set — own
     instance properties made that read `undefined` where Chrome reports a
     function, and the recorded constant then failed a
     `typeof === "function"` invoke guard inside the widget's VM, aborting
     the challenge with one bare TypeError. Behaviour is unchanged for
     instances; the prototype layer is what a page (and a VM) reads. */
  Worker.prototype.postMessage = function (data) {
    if (this._terminated) return;
    __workerQueue.push({ worker: this, kind: "toWorker", data: data });
  };
  Worker.prototype.terminate = function () {
    this._terminated = true;
    if (this._realm) this._realm._started = false;
    this._toWorkerQueue = [];
    /* Cancel realm timers */
    if (this._realm) {
      for (var i = 0; i < this._realm._timers.length; i++) {
        __timerDead[this._realm._timers[i].id] = true;
      }
    }
  };
  Worker.prototype.addEventListener = function (type, fn) {
    if (type === "message") {
      (this._listeners[type] = this._listeners[type] || []).push(fn);
    }
  };
  Worker.prototype.removeEventListener = function (type, fn) {
    var arr = this._listeners[type];
    if (arr) this._listeners[type] = arr.filter(function (l) { return l !== fn; });
  };
  /* IDL defaults, visible through the prototype exactly as in Chrome. */
  Worker.prototype.onmessage = null;
  Worker.prototype.onerror = null;
  try { __makeNative(Worker.prototype.postMessage, "postMessage", 1); } catch (eWm1) {}
  try { __makeNative(Worker.prototype.terminate, "terminate", 0); } catch (eWm2) {}
  try { __makeNative(Worker.prototype.addEventListener, "addEventListener", 2); } catch (eWm3) {}
  try { __makeNative(Worker.prototype.removeEventListener, "removeEventListener", 2); } catch (eWm4) {}

  global.SharedWorker = function SharedWorker(url, name) {
    var self = this;
    Worker.call(this, url);
    this.name = String(name || "");
    /* SharedWorker.port replaces the implicit message channel */
    var _port = {
      _listeners: {},
      onmessage: null,
      start: function () {},
      postMessage: function (data) {
        /* Route through the same worker queue as Worker.postMessage */
        if (!self._terminated) __workerQueue.push({ worker: self, kind: "toWorker", data: data });
      },
      close: function () { self.terminate(); },
      addEventListener: function (type, fn) {
        if (type === "message") (_port._listeners[type] = _port._listeners[type] || []).push(fn);
      },
      removeEventListener: function (type, fn) {
        var arr = _port._listeners[type];
        if (arr) _port._listeners[type] = arr.filter(function (l) { return l !== fn; });
      }
    };
    this.port = _port;
  };
  global.SharedWorker.prototype = Object.create(Worker.prototype);
  global.SharedWorker.prototype.constructor = global.SharedWorker;

  /* Wire the worker pump into the drain cycle */
  var _origDrainTimers = global.__drainTimers;
  global.__drainTimers = function () {
    _pumpWorkerMessages();
    return _origDrainTimers();
  };
  /* ---- Agentic Scoped WebAssembly Engine ---- */
  global.__WR_WASM_CALLS = [];
  function __toUint8Array(source) {
    if (!source) return null;
    if (source instanceof Uint8Array) return source;
    if (source instanceof ArrayBuffer) return new Uint8Array(source);
    if (ArrayBuffer.isView(source)) return new Uint8Array(source.buffer, source.byteOffset, source.byteLength);
    return null;
  }

  function __readU32Leb(bytes, pos) {
    var res = 0, shift = 0;
    while (true) {
      if (pos >= bytes.length) throw new Error("unexpected end of leb128");
      var b = bytes[pos++];
      res |= (b & 0x7F) << shift;
      if ((b & 0x80) === 0) break;
      shift += 7;
    }
    return [res >>> 0, pos];
  }

  function __readI32Leb(bytes, pos) {
    var res = 0, shift = 0;
    while (true) {
      if (pos >= bytes.length) throw new Error("unexpected end of leb128");
      var b = bytes[pos++];
      res |= (b & 0x7F) << shift;
      shift += 7;
      if ((b & 0x80) === 0) {
        if (shift < 32 && (b & 0x40) !== 0) res |= (~0 << shift);
        break;
      }
    }
    return [res | 0, pos];
  }

  function __wasmValidate(bufferSource) {
    var bytes = __toUint8Array(bufferSource);
    if (!bytes || bytes.length < 8) return false;
    if (bytes[0] !== 0x00 || bytes[1] !== 0x61 || bytes[2] !== 0x73 || bytes[3] !== 0x6D) return false;
    if (bytes[4] !== 0x01 || bytes[5] !== 0x00 || bytes[6] !== 0x00 || bytes[7] !== 0x00) return false;
    return true;
  }

  function WasmMemory(desc) {
    if (!desc || typeof desc.initial !== "number") throw new TypeError("WebAssembly.Memory requires an initial page size");
    this.initial = desc.initial;
    this.maximum = desc.maximum !== undefined ? desc.maximum : null;
    this.buffer = new ArrayBuffer(this.initial * 65536);
  }
  WasmMemory.prototype.grow = function (delta) {
    var oldPages = this.buffer.byteLength / 65536;
    var newPages = oldPages + delta;
    if (this.maximum !== null && newPages > this.maximum) throw new RangeError("WebAssembly.Memory.grow exceeds maximum limit");
    var newBuf = new ArrayBuffer(newPages * 65536);
    new Uint8Array(newBuf).set(new Uint8Array(this.buffer));
    this.buffer = newBuf;
    return oldPages;
  };

  function WasmTable(desc) {
    this.initial = (desc && desc.initial) || 0;
    this.maximum = (desc && desc.maximum) || null;
    this.element = (desc && desc.element) || "anyfunc";
    this._elements = new Array(this.initial);
  }
  Object.defineProperty(WasmTable.prototype, "length", {
    get: function () { return this._elements.length; }
  });
  WasmTable.prototype.get = function (idx) { return this._elements[idx] || null; };
  WasmTable.prototype.set = function (idx, fn) { this._elements[idx] = fn; };
  WasmTable.prototype.grow = function (delta) {
    var oldLen = this._elements.length;
    for (var i = 0; i < delta; i++) this._elements.push(null);
    return oldLen;
  };

  function WasmModule(bufferSource) {
    var bytes = __toUint8Array(bufferSource);
    if (!__wasmValidate(bytes)) throw new Error("WebAssembly.Module: Invalid WASM magic or version header");
    this._bytes = bytes;
    this.types = [];
    this.funcTypeIndices = [];
    this.imports = [];
    this.exports = {};
    this.functions = [];
    this.memories = [];
    this.dataSegments = [];
    this._decode();
  }
  WasmModule.prototype._decode = function () {
    var b = this._bytes;
    var pos = 8;
    var funcBodies = [];
    while (pos < b.length) {
      var secId = b[pos++];
      var r = __readU32Leb(b, pos);
      var secLen = r[0]; pos = r[1];
      var secEnd = pos + secLen;

      if (secId === 1) { // Type section
        var rT = __readU32Leb(b, pos); var numTypes = rT[0]; pos = rT[1];
        for (var t = 0; t < numTypes; t++) {
          pos++; // form 0x60
          var rP = __readU32Leb(b, pos); var numP = rP[0]; pos = rP[1];
          var params = []; for (var p = 0; p < numP; p++) params.push(b[pos++]);
          var rR = __readU32Leb(b, pos); var numR = rR[0]; pos = rR[1];
          var results = []; for (var rx = 0; rx < numR; rx++) results.push(b[pos++]);
          this.types.push({ params: params, results: results });
        }
      } else if (secId === 2) { // Import section
        var rI = __readU32Leb(b, pos); var numImp = rI[0]; pos = rI[1];
        for (var im = 0; im < numImp; im++) {
          var rM = __readU32Leb(b, pos); var mL = rM[0]; pos = rM[1];
          var modName = String.fromCharCode.apply(null, b.slice(pos, pos + mL)); pos += mL;
          var rF = __readU32Leb(b, pos); var fL = rF[0]; pos = rF[1];
          var fieldName = String.fromCharCode.apply(null, b.slice(pos, pos + fL)); pos += fL;
          var kind = b[pos++];
          var rD = __readU32Leb(b, pos); var desc = rD[0]; pos = rD[1];
          this.imports.push({ module: modName, field: fieldName, kind: kind, desc: desc });
          if (kind === 0) this.funcTypeIndices.push(desc);
        }
      } else if (secId === 3) { // Function section
        var rF = __readU32Leb(b, pos); var numF = rF[0]; pos = rF[1];
        for (var fn = 0; fn < numF; fn++) {
          var rTI = __readU32Leb(b, pos); pos = rTI[1];
          this.funcTypeIndices.push(rTI[0]);
        }
      } else if (secId === 5) { // Memory section
        var rM = __readU32Leb(b, pos); var numM = rM[0]; pos = rM[1];
        for (var m = 0; m < numM; m++) {
          var flags = b[pos++];
          var rIn = __readU32Leb(b, pos); var init = rIn[0]; pos = rIn[1];
          var max = null;
          if (flags & 1) { var rMx = __readU32Leb(b, pos); max = rMx[0]; pos = rMx[1]; }
          this.memories.push({ initial: init, maximum: max });
        }
      } else if (secId === 7) { // Export section
        var rE = __readU32Leb(b, pos); var numE = rE[0]; pos = rE[1];
        for (var ex = 0; ex < numE; ex++) {
          var rNL = __readU32Leb(b, pos); var nL = rNL[0]; pos = rNL[1];
          var name = String.fromCharCode.apply(null, b.slice(pos, pos + nL)); pos += nL;
          var kind = b[pos++];
          var rIdx = __readU32Leb(b, pos); var idx = rIdx[0]; pos = rIdx[1];
          var kindName = kind === 0 ? "function" : (kind === 1 ? "table" : (kind === 2 ? "memory" : "global"));
          this.exports[name] = { kind: kindName, index: idx };
        }
      } else if (secId === 10) { // Code section
        var rC = __readU32Leb(b, pos); var numC = rC[0]; pos = rC[1];
        for (var c = 0; c < numC; c++) {
          var rCL = __readU32Leb(b, pos); var cL = rCL[0]; pos = rCL[1];
          funcBodies.push(b.slice(pos, pos + cL));
          pos += cL;
        }
      } else if (secId === 11) { // Data section
        var rD = __readU32Leb(b, pos); var numD = rD[0]; pos = rD[1];
        for (var d = 0; d < numD; d++) {
          var rMI = __readU32Leb(b, pos); pos = rMI[1];
          var op = b[pos++];
          var offsetVal = 0;
          if (op === 0x41) { var rO = __readI32Leb(b, pos); offsetVal = rO[0]; pos = rO[1]; }
          if (b[pos] === 0x0B) pos++;
          var rDL = __readU32Leb(b, pos); var dL = rDL[0]; pos = rDL[1];
          var dataBytes = b.slice(pos, pos + dL); pos += dL;
          this.dataSegments.push({ offset: offsetVal, data: dataBytes });
        }
      }
      pos = secEnd;
    }
    var importFuncCount = this.imports.filter(function (x) { return x.kind === 0; }).length;
    for (var i = 0; i < funcBodies.length; i++) {
      var body = funcBodies[i];
      var typeIdx = this.funcTypeIndices[importFuncCount + i];
      var locP = 0;
      var rL = __readU32Leb(body, locP); locP = rL[1];
      var locals = [];
      for (var ld = 0; ld < rL[0]; ld++) {
        var rCnt = __readU32Leb(body, locP); var cnt = rCnt[0]; locP = rCnt[1];
        var valType = body[locP++];
        for (var k = 0; k < cnt; k++) locals.push(valType);
      }
      this.functions.push({ typeIdx: typeIdx, locals: locals, code: body.slice(locP) });
    }
  };

  function WasmInstance(module, importObject) {
    if (!(module instanceof WasmModule)) throw new TypeError("WebAssembly.Instance: Argument 0 must be a WebAssembly.Module");
    this.module = module;
    this.importObject = importObject || {};
    this.memory = null;
    this.importedFuncs = [];
    this.exports = {};

    if (module.memories.length > 0) {
      this.memory = new WasmMemory(module.memories[0]);
    } else if (this.importObject.env && this.importObject.env.memory instanceof WasmMemory) {
      this.memory = this.importObject.env.memory;
    }

    if (this.memory && module.dataSegments) {
      var memView = new Uint8Array(this.memory.buffer);
      for (var d = 0; d < module.dataSegments.length; d++) {
        var seg = module.dataSegments[d];
        memView.set(seg.data, seg.offset);
      }
    }

    for (var im = 0; im < module.imports.length; im++) {
      var imp = module.imports[im];
      if (imp.kind === 0) {
        var fn = this.importObject[imp.module] && this.importObject[imp.module][imp.field];
        if (typeof fn !== "function") fn = function () { return 0; };
        this.importedFuncs.push(fn);
      }
    }

    if (this.memory) this.exports.memory = this.memory;

    var self = this;
    for (var expName in module.exports) {
      var exp = module.exports[expName];
      if (exp.kind === "function") {
        (function (name, fIdx) {
          self.exports[name] = function () {
            var args = Array.prototype.slice.call(arguments);
            var res = self._executeFunction(fIdx, args);
            global.__WR_WASM_CALLS.push({ name: name, funcIdx: fIdx, args: args, result: res });
            return res;
          };
        })(expName, exp.index);
      } else if (exp.kind === "memory" && this.memory) {
        this.exports[expName] = this.memory;
      }
    }
  }

  /* W3: type-aware value coercion. The old entry path coerced every
     argument with `| 0` (int32 truncation), so float params/locals/returns
     died on arrival. Valtype bytes: 0x7F i32, 0x7E i64, 0x7D f32, 0x7C f64.
     i64 is approximated as i32 throughout this engine (disclosed). */
  function __wasmCoerceIn(v, t) {
    if (t === 0x7D) return Math.fround(+v || 0);
    if (t === 0x7C) return +v || 0;
    return (v | 0);
  }
  function __wasmCoerceOut(v, t) {
    if (t === 0x7D) return Math.fround(+v || 0);
    if (t === 0x7C) return +v || 0;
    return (v | 0);
  }
  WasmInstance.prototype._executeFunction = function (funcIdx, args) {
    var importFuncCount = this.importedFuncs.length;
    if (funcIdx < importFuncCount) {
      return this.importedFuncs[funcIdx].apply(null, args);
    }
    var fnObj = this.module.functions[funcIdx - importFuncCount];
    var sig = this.module.types[fnObj.typeIdx];
    var locals = [];
    /* W3: localTypes = signature params + declared locals, so local.get/
       local.set/tee coerce per the declared type instead of blanket |0. */
    var localTypes = sig.params.slice();
    for (var lt = 0; lt < fnObj.locals.length; lt++) localTypes.push(fnObj.locals[lt]);
    for (var a = 0; a < args.length; a++) locals.push(__wasmCoerceIn(args[a], sig.params[a]));
    for (var l = 0; l < fnObj.locals.length; l++) locals.push(0);

    var code = fnObj.code;
    var pc = 0;
    var stack = [];
    var blocks = [];
    var fuel = this.maxFuel || 500000;
    var dv = this.memory ? new DataView(this.memory.buffer) : null;

    while (pc < code.length) {
      if (--fuel <= 0) throw new Error("WASM instruction fuel exhausted");
      var op = code[pc++];

      if (op === 0x00) throw new Error("unreachable instruction");
      else if (op === 0x01) continue;
      else if (op === 0x02) {
        pc++; var endPc = this._findEnd(code, pc);
        blocks.push({ kind: 0, start: pc, end: endPc });
      } else if (op === 0x03) {
        pc++; var endPc = this._findEnd(code, pc);
        blocks.push({ kind: 1, start: pc - 2, end: endPc });
      } else if (op === 0x04) {
        var cond = stack.pop() || 0; pc++;
        var endPc = this._findEnd(code, pc);
        var elsePc = this._findElse(code, pc, endPc);
        if (cond !== 0) {
          blocks.push({ kind: 2, start: pc, end: endPc });
        } else {
          if (elsePc !== null) { pc = elsePc + 1; blocks.push({ kind: 2, start: pc, end: endPc }); }
          else { pc = endPc; }
        }
      } else if (op === 0x05) {
        if (blocks.length > 0) pc = blocks.pop().end;
      } else if (op === 0x0B) {
        if (blocks.length > 0) blocks.pop();
        if (pc >= code.length) break;
      } else if (op === 0x0C) {
        var rL = __readU32Leb(code, pc); var lIdx = rL[0]; pc = rL[1];
        var target = blocks[blocks.length - 1 - lIdx];
        if (target.kind === 1) pc = target.start + 2; else pc = target.end;
      } else if (op === 0x0D) {
        var rL = __readU32Leb(code, pc); var lIdx = rL[0]; pc = rL[1];
        var cond = stack.pop() || 0;
        if (cond !== 0) {
          var target = blocks[blocks.length - 1 - lIdx];
          if (target.kind === 1) pc = target.start + 2; else pc = target.end;
        }
      } else if (op === 0x0F) {
        break;
      } else if (op === 0x10) {
        var rCall = __readU32Leb(code, pc); var cIdx = rCall[0]; pc = rCall[1];
        var cSig = this.module.types[this.module.funcTypeIndices[cIdx]];
        var cArgs = [];
        for (var p = 0; p < cSig.params.length; p++) cArgs.unshift(stack.pop());
        var cRes = this._executeFunction(cIdx, cArgs);
        if (cSig.results.length > 0 && cRes !== undefined) stack.push(__wasmCoerceOut(cRes, cSig.results[0]));
      } else if (op === 0x1A) {
        stack.pop();
      } else if (op === 0x1B) {
        var c = stack.pop() || 0; var v2 = stack.pop() || 0; var v1 = stack.pop() || 0;
        stack.push(c !== 0 ? v1 : v2);
      } else if (op === 0x20) {
        var rLoc = __readU32Leb(code, pc); var lIdx = rLoc[0]; pc = rLoc[1];
        stack.push(__wasmCoerceOut(locals[lIdx] || 0, localTypes[lIdx]));
      } else if (op === 0x21) {
        var rLoc = __readU32Leb(code, pc); var lIdx = rLoc[0]; pc = rLoc[1];
        locals[lIdx] = __wasmCoerceIn(stack.pop(), localTypes[lIdx]);
      } else if (op === 0x22) {
        var rLoc = __readU32Leb(code, pc); var lIdx = rLoc[0]; pc = rLoc[1];
        locals[lIdx] = __wasmCoerceIn(stack[stack.length - 1], localTypes[lIdx]);
      } else if (op === 0x28) {
        var rAl = __readU32Leb(code, pc); pc = rAl[1];
        var rOff = __readU32Leb(code, pc); var memOff = rOff[0]; pc = rOff[1];
        var base = stack.pop() || 0;
        if (dv) stack.push(dv.getInt32(base + memOff, true)); else stack.push(0);
      } else if (op === 0x2C) {
        var rAl = __readU32Leb(code, pc); pc = rAl[1];
        var rOff = __readU32Leb(code, pc); var memOff = rOff[0]; pc = rOff[1];
        var base = stack.pop() || 0;
        if (dv) stack.push(dv.getInt8(base + memOff)); else stack.push(0);
      } else if (op === 0x2D) {
        var rAl = __readU32Leb(code, pc); pc = rAl[1];
        var rOff = __readU32Leb(code, pc); var memOff = rOff[0]; pc = rOff[1];
        var base = stack.pop() || 0;
        if (dv) stack.push(dv.getUint8(base + memOff)); else stack.push(0);
      } else if (op === 0x36) {
        var rAl = __readU32Leb(code, pc); pc = rAl[1];
        var rOff = __readU32Leb(code, pc); var memOff = rOff[0]; pc = rOff[1];
        var val = stack.pop() || 0; var base = stack.pop() || 0;
        if (dv) dv.setInt32(base + memOff, val | 0, true);
      } else if (op === 0x3A) {
        var rAl = __readU32Leb(code, pc); pc = rAl[1];
        var rOff = __readU32Leb(code, pc); var memOff = rOff[0]; pc = rOff[1];
        var val = stack.pop() || 0; var base = stack.pop() || 0;
        if (dv) dv.setUint8(base + memOff, (val | 0) & 0xFF);
      } else if (op === 0x3F) {
        pc++; stack.push(this.memory ? this.memory.buffer.byteLength / 65536 : 0);
      } else if (op === 0x40) {
        pc++; var delta = stack.pop() || 0;
        if (this.memory) { var old = this.memory.grow(delta); dv = new DataView(this.memory.buffer); stack.push(old); }
        else { stack.push(-1); }
      } else if (op === 0x41) {
        var rConst = __readI32Leb(code, pc); var cVal = rConst[0]; pc = rConst[1];
        stack.push(cVal | 0);
      } else if (op === 0x45) {
        var a = stack.pop() || 0; stack.push((a | 0) === 0 ? 1 : 0);
      } else if (op === 0x46) {
        var b = stack.pop() || 0; var a = stack.pop() || 0; stack.push((a | 0) === (b | 0) ? 1 : 0);
      } else if (op === 0x47) {
        var b = stack.pop() || 0; var a = stack.pop() || 0; stack.push((a | 0) !== (b | 0) ? 1 : 0);
      } else if (op === 0x48) {
        var b = stack.pop() || 0; var a = stack.pop() || 0; stack.push((a | 0) < (b | 0) ? 1 : 0);
      } else if (op === 0x49) {
        var b = (stack.pop() || 0) >>> 0; var a = (stack.pop() || 0) >>> 0; stack.push(a < b ? 1 : 0);
      } else if (op === 0x4A) {
        var b = stack.pop() || 0; var a = stack.pop() || 0; stack.push((a | 0) > (b | 0) ? 1 : 0);
      } else if (op === 0x4B) {
        var b = (stack.pop() || 0) >>> 0; var a = (stack.pop() || 0) >>> 0; stack.push(a > b ? 1 : 0);
      } else if (op === 0x4C) {
        var b = stack.pop() || 0; var a = stack.pop() || 0; stack.push((a | 0) <= (b | 0) ? 1 : 0);
      } else if (op === 0x4D) {
        var b = (stack.pop() || 0) >>> 0; var a = (stack.pop() || 0) >>> 0; stack.push(a <= b ? 1 : 0);
      } else if (op === 0x4E) {
        var b = stack.pop() || 0; var a = stack.pop() || 0; stack.push((a | 0) >= (b | 0) ? 1 : 0);
      } else if (op === 0x4F) {
        var b = (stack.pop() || 0) >>> 0; var a = (stack.pop() || 0) >>> 0; stack.push(a >= b ? 1 : 0);
      } else if (op === 0x6A) {
        var b = stack.pop() || 0; var a = stack.pop() || 0; stack.push(((a | 0) + (b | 0)) | 0);
      } else if (op === 0x6B) {
        var b = stack.pop() || 0; var a = stack.pop() || 0; stack.push(((a | 0) - (b | 0)) | 0);
      } else if (op === 0x6C) {
        var b = stack.pop() || 0; var a = stack.pop() || 0; stack.push(Math.imul(a | 0, b | 0) | 0);
      } else if (op === 0x6D) {
        var b = stack.pop() || 0; var a = stack.pop() || 0;
        if ((b | 0) === 0) throw new Error("integer divide by zero");
        stack.push(((a | 0) / (b | 0)) | 0);
      } else if (op === 0x6E) {
        var b = (stack.pop() || 0) >>> 0; var a = (stack.pop() || 0) >>> 0;
        if (b === 0) throw new Error("integer divide by zero");
        stack.push(Math.floor(a / b) | 0);
      } else if (op === 0x6F) {
        var b = stack.pop() || 0; var a = stack.pop() || 0;
        if ((b | 0) === 0) throw new Error("integer divide by zero");
        stack.push(((a | 0) % (b | 0)) | 0);
      } else if (op === 0x70) {
        var b = (stack.pop() || 0) >>> 0; var a = (stack.pop() || 0) >>> 0;
        if (b === 0) throw new Error("integer divide by zero");
        stack.push((a % b) | 0);
      } else if (op === 0x71) {
        var b = stack.pop() || 0; var a = stack.pop() || 0; stack.push(((a | 0) & (b | 0)) | 0);
      } else if (op === 0x72) {
        var b = stack.pop() || 0; var a = stack.pop() || 0; stack.push(((a | 0) | (b | 0)) | 0);
      } else if (op === 0x73) {
        var b = stack.pop() || 0; var a = stack.pop() || 0; stack.push(((a | 0) ^ (b | 0)) | 0);
      } else if (op === 0x74) {
        var b = (stack.pop() || 0) & 0x1F; var a = stack.pop() || 0; stack.push(((a | 0) << b) | 0);
      } else if (op === 0x75) {
        var b = (stack.pop() || 0) & 0x1F; var a = stack.pop() || 0; stack.push(((a | 0) >> b) | 0);
      } else if (op === 0x76) {
        var b = (stack.pop() || 0) & 0x1F; var a = stack.pop() || 0; stack.push((((a | 0) >>> b)) | 0);
      } else if (op === 0x77) {
        var b = (stack.pop() || 0) & 0x1F; var a = (stack.pop() || 0) >>> 0;
        stack.push((((a << b) | (a >>> (32 - b)))) | 0);
      } else if (op === 0x78) {
        var b = (stack.pop() || 0) & 0x1F; var a = (stack.pop() || 0) >>> 0;
        stack.push((((a >>> b) | (a << (32 - b)))) | 0);
      }
      /* ---- W3: f32/f64 memory load/store ---- */
      else if (op === 0x2A) { /* f32.load */
        var rAl = __readU32Leb(code, pc); pc = rAl[1];
        var rOff = __readU32Leb(code, pc); var memOff = rOff[0]; pc = rOff[1];
        var base = stack.pop() || 0;
        if (dv) stack.push(dv.getFloat32(base + memOff, true)); else stack.push(0);
      } else if (op === 0x2B) { /* f64.load */
        var rAl = __readU32Leb(code, pc); pc = rAl[1];
        var rOff = __readU32Leb(code, pc); var memOff = rOff[0]; pc = rOff[1];
        var base = stack.pop() || 0;
        if (dv) stack.push(dv.getFloat64(base + memOff, true)); else stack.push(0);
      } else if (op === 0x38) { /* f32.store */
        var rAl = __readU32Leb(code, pc); pc = rAl[1];
        var rOff = __readU32Leb(code, pc); var memOff = rOff[0]; pc = rOff[1];
        var val = stack.pop() || 0; var base = stack.pop() || 0;
        if (dv) dv.setFloat32(base + memOff, val, true);
      } else if (op === 0x39) { /* f64.store */
        var rAl = __readU32Leb(code, pc); pc = rAl[1];
        var rOff = __readU32Leb(code, pc); var memOff = rOff[0]; pc = rOff[1];
        var val = stack.pop() || 0; var base = stack.pop() || 0;
        if (dv) dv.setFloat64(base + memOff, val, true);
      }
      /* ---- W3: f32/f64 constants ---- */
      else if (op === 0x43) { /* f32.const — 4-byte IEEE754 LE */
        if (pc + 4 > code.length) throw new Error("unexpected end of f32.const");
        var f32buf = new DataView(code.buffer, code.byteOffset + pc, 4);
        pc += 4;
        stack.push(f32buf.getFloat32(0, true));
      } else if (op === 0x44) { /* f64.const — 8-byte IEEE754 LE */
        if (pc + 8 > code.length) throw new Error("unexpected end of f64.const");
        var f64buf = new DataView(code.buffer, code.byteOffset + pc, 8);
        pc += 8;
        stack.push(f64buf.getFloat64(0, true));
      } else if (op === 0x42) { /* i64.const — signed LEB128 */
        var rI64 = __readI32Leb(code, pc); pc = rI64[1];
        stack.push(rI64[0]);
      }
      /* ---- W3: f32 comparisons (0x5B–0x60) ---- */
      else if (op >= 0x5B && op <= 0x60) {
        var b = +stack.pop(); var a = +stack.pop();
        var r5B = 0;
        if (op === 0x5B) r5B = (a === b) ? 1 : 0;          /* f32.eq */
        else if (op === 0x5C) r5B = (a !== b) ? 1 : 0;     /* f32.ne */
        else if (op === 0x5D) r5B = (a < b) ? 1 : 0;       /* f32.lt */
        else if (op === 0x5E) r5B = (a > b) ? 1 : 0;       /* f32.gt */
        else if (op === 0x5F) r5B = (a <= b) ? 1 : 0;      /* f32.le */
        else if (op === 0x60) r5B = (a >= b) ? 1 : 0;      /* f32.ge */
        stack.push(r5B);
      }
      /* ---- W3: f64 comparisons (0x61–0x66) ---- */
      else if (op >= 0x61 && op <= 0x66) {
        var b = +stack.pop(); var a = +stack.pop();
        var r61 = 0;
        if (op === 0x61) r61 = (a === b) ? 1 : 0;          /* f64.eq */
        else if (op === 0x62) r61 = (a !== b) ? 1 : 0;     /* f64.ne */
        else if (op === 0x63) r61 = (a < b) ? 1 : 0;       /* f64.lt */
        else if (op === 0x64) r61 = (a > b) ? 1 : 0;       /* f64.gt */
        else if (op === 0x65) r61 = (a <= b) ? 1 : 0;      /* f64.le */
        else if (op === 0x66) r61 = (a >= b) ? 1 : 0;      /* f64.ge */
        stack.push(r61);
      }
      /* ---- W3: i64 integer ops (0x79–0x8A), i32-approximated.
         The engine represents i64 as i32 (i64.const reads via __readI32Leb),
         so these compute the i32-twin semantics on the approximated values —
         disclosed approximation, not a spec-exact 64-bit lane. ---- */
      else if (op >= 0x79 && op <= 0x8A) {
        var i64a, i64b;
        if (op <= 0x7A) {
          /* clz/ctz/popcnt: count in the 32-bit representation */
          var v79 = (stack.pop() | 0) >>> 0;
          if (v79 === 0) { stack.push(op === 0x79 ? 32 : 32); }
          else if (op === 0x79) { /* i64.clz */
            var c79 = 0, t79 = v79;
            while (!(t79 & 0x80000000)) { t79 <<= 1; c79++; }
            stack.push(c79);
          } else if (op === 0x7A) { /* i64.ctz */
            var c7A = 0, t7A = v79;
            while (!(t7A & 1)) { t7A >>>= 1; c7A++; }
            stack.push(c7A);
          } else { /* 0x7B i64.popcnt */
            var pc7B = 0, t7B = v79;
            while (t7B) { pc7B += t7B & 1; t7B >>>= 1; }
            stack.push(pc7B);
          }
        } else if (op === 0x7C) { i64b = stack.pop() | 0; i64a = stack.pop() | 0; stack.push((i64a + i64b) | 0); } /* i64.add */
        else if (op === 0x7D) { i64b = stack.pop() | 0; i64a = stack.pop() | 0; stack.push((i64a - i64b) | 0); } /* i64.sub */
        else if (op === 0x7E) { i64b = stack.pop() | 0; i64a = stack.pop() | 0; stack.push(Math.imul(i64a, i64b) | 0); } /* i64.mul */
        else if (op === 0x7F) { i64b = stack.pop() | 0; i64a = stack.pop() | 0; if (i64b === 0) throw new Error("integer divide by zero"); stack.push((i64a / i64b) | 0); } /* i64.div_s */
        else if (op === 0x80) { i64b = (stack.pop() | 0) >>> 0; i64a = (stack.pop() | 0) >>> 0; if (i64b === 0) throw new Error("integer divide by zero"); stack.push(Math.floor(i64a / i64b) | 0); } /* i64.div_u */
        else if (op === 0x81) { i64b = stack.pop() | 0; i64a = stack.pop() | 0; if (i64b === 0) throw new Error("integer divide by zero"); stack.push((i64a % i64b) | 0); } /* i64.rem_s */
        else if (op === 0x82) { i64b = (stack.pop() | 0) >>> 0; i64a = (stack.pop() | 0) >>> 0; if (i64b === 0) throw new Error("integer divide by zero"); stack.push((i64a % i64b) | 0); } /* i64.rem_u */
        else if (op === 0x83) { i64b = stack.pop() | 0; i64a = stack.pop() | 0; stack.push((i64a & i64b) | 0); } /* i64.and */
        else if (op === 0x84) { i64b = stack.pop() | 0; i64a = stack.pop() | 0; stack.push((i64a | i64b) | 0); } /* i64.or */
        else if (op === 0x85) { i64b = stack.pop() | 0; i64a = stack.pop() | 0; stack.push((i64a ^ i64b) | 0); } /* i64.xor */
        else if (op === 0x86) { i64b = (stack.pop() | 0) & 0x3F; i64a = stack.pop() | 0; stack.push((i64a << i64b) | 0); } /* i64.shl */
        else if (op === 0x87) { i64b = (stack.pop() | 0) & 0x3F; i64a = stack.pop() | 0; stack.push((i64a >> i64b) | 0); } /* i64.shr_s */
        else if (op === 0x88) { i64b = (stack.pop() | 0) & 0x3F; i64a = (stack.pop() | 0) >>> 0; stack.push((i64a >>> i64b) | 0); } /* i64.shr_u */
        else if (op === 0x89) { i64b = (stack.pop() | 0) & 0x3F; i64a = (stack.pop() | 0) >>> 0; var sh89 = i64b & 31; stack.push((((i64a << sh89) | (i64a >>> (32 - sh89))) | 0)); } /* i64.rotl */
        else if (op === 0x8A) { i64b = (stack.pop() | 0) & 0x3F; i64a = (stack.pop() | 0) >>> 0; var sh8A = i64b & 31; stack.push((((i64a >>> sh8A) | (i64a << (32 - sh8A))) | 0)); } /* i64.rotr */
      }
      /* ---- W3: f32 unary arithmetic (0x8B–0x91, spec numbers) ---- */
      else if (op >= 0x8B && op <= 0x91) {
        var a = +stack.pop();
        var r8B = 0;
        if (op === 0x8B) r8B = Math.abs(a);            /* f32.abs */
        else if (op === 0x8C) r8B = -a;               /* f32.neg */
        else if (op === 0x8D) r8B = Math.ceil(a);     /* f32.ceil */
        else if (op === 0x8E) r8B = Math.floor(a);    /* f32.floor */
        else if (op === 0x8F) r8B = Math.trunc(a);    /* f32.trunc */
        else if (op === 0x90) r8B = Math.round(a);    /* f32.nearest (ties-away, spec is ties-even — disclosed) */
        else if (op === 0x91) r8B = Math.sqrt(a);     /* f32.sqrt */
        stack.push(Math.fround(r8B));
      }
      /* ---- W3: f32 binary arithmetic (0x92–0x98, spec numbers) ---- */
      else if (op >= 0x92 && op <= 0x98) {
        var b = +stack.pop(); var a = +stack.pop();
        var r92 = 0;
        if (op === 0x92) r92 = a + b;                        /* f32.add */
        else if (op === 0x93) r92 = a - b;                   /* f32.sub */
        else if (op === 0x94) r92 = a * b;                   /* f32.mul */
        else if (op === 0x95) r92 = a / b;                   /* f32.div */
        else if (op === 0x96) r92 = Math.min(a, b);          /* f32.min */
        else if (op === 0x97) r92 = Math.max(a, b);          /* f32.max */
        else if (op === 0x98) r92 = (b < 0) ? -Math.abs(a) : Math.abs(a); /* f32.copysign */
        stack.push(Math.fround(r92));
      }
      /* ---- W3: f64 unary arithmetic (0x99–0x9F, spec numbers) ---- */
      else if (op >= 0x99 && op <= 0x9F) {
        var a = +stack.pop();
        var r99 = 0;
        if (op === 0x99) r99 = Math.abs(a);            /* f64.abs */
        else if (op === 0x9A) r99 = -a;                /* f64.neg */
        else if (op === 0x9B) r99 = Math.ceil(a);      /* f64.ceil */
        else if (op === 0x9C) r99 = Math.floor(a);     /* f64.floor */
        else if (op === 0x9D) r99 = Math.trunc(a);     /* f64.trunc */
        else if (op === 0x9E) r99 = Math.round(a);     /* f64.nearest (ties-away, spec is ties-even — disclosed) */
        else if (op === 0x9F) r99 = Math.sqrt(a);      /* f64.sqrt */
        stack.push(r99);
      }
      /* ---- W3: f64 binary arithmetic (0xA0–0xA6, spec numbers) ---- */
      else if (op >= 0xA0 && op <= 0xA6) {
        var b = +stack.pop(); var a = +stack.pop();
        var rA0 = 0;
        if (op === 0xA0) rA0 = a + b;                        /* f64.add */
        else if (op === 0xA1) rA0 = a - b;                   /* f64.sub */
        else if (op === 0xA2) rA0 = a * b;                   /* f64.mul */
        else if (op === 0xA3) rA0 = a / b;                   /* f64.div */
        else if (op === 0xA4) rA0 = Math.min(a, b);          /* f64.min */
        else if (op === 0xA5) rA0 = Math.max(a, b);          /* f64.max */
        else if (op === 0xA6) rA0 = (b < 0) ? -Math.abs(a) : Math.abs(a); /* f64.copysign */
        stack.push(rA0);
      }
      /* ---- W3: conversions (0xA7–0xBF) ---- */
      else if (op >= 0xA7 && op <= 0xBF) {
        var cvVal = 0;
        if (op === 0xA7) { cvVal = (stack.pop() | 0); }              /* i32.wrap_i64 */
        else if (op === 0xA8) { cvVal = Math.trunc(+stack.pop()) | 0; } /* i32.trunc_f32_s */
        else if (op === 0xA9) { cvVal = Math.trunc(+stack.pop()) >>> 0; } /* i32.trunc_f32_u */
        else if (op === 0xAA) { cvVal = Math.trunc(+stack.pop()) | 0; } /* i32.trunc_f64_s */
        else if (op === 0xAB) { cvVal = Math.trunc(+stack.pop()) >>> 0; } /* i32.trunc_f64_u */
        else if (op === 0xAC) { cvVal = (stack.pop() | 0); }         /* i64.extend_i32_s */
        else if (op === 0xAD) { cvVal = (stack.pop() | 0) >>> 0; }   /* i64.extend_i32_u */
        else if (op === 0xAE) { cvVal = Math.trunc(+stack.pop()); }  /* i64.trunc_f32_s */
        else if (op === 0xAF) { cvVal = Math.trunc(+stack.pop()); }  /* i64.trunc_f32_u */
        else if (op === 0xB0) { cvVal = Math.trunc(+stack.pop()); }  /* i64.trunc_f64_s */
        else if (op === 0xB1) { cvVal = Math.trunc(+stack.pop()); }  /* i64.trunc_f64_u */
        else if (op === 0xB2) { cvVal = Math.fround(+(stack.pop() | 0)); } /* f32.convert_i32_s */
        else if (op === 0xB3) { cvVal = Math.fround((stack.pop() | 0) >>> 0); } /* f32.convert_i32_u */
        else if (op === 0xB4) { cvVal = Math.fround(+(stack.pop() | 0)); } /* f32.convert_i64_s */
        else if (op === 0xB5) { cvVal = Math.fround((stack.pop() | 0) >>> 0); } /* f32.convert_i64_u */
        else if (op === 0xB6) { cvVal = Math.fround(+stack.pop()); }  /* f32.demote_f64 */
        else if (op === 0xB7) { cvVal = +(stack.pop() | 0); }         /* f64.convert_i32_s */
        else if (op === 0xB8) { cvVal = +((stack.pop() | 0) >>> 0); } /* f64.convert_i32_u */
        else if (op === 0xB9) { cvVal = +(stack.pop() | 0); }         /* f64.convert_i64_s */
        else if (op === 0xBA) { cvVal = +((stack.pop() | 0) >>> 0); } /* f64.convert_i64_u */
        else if (op === 0xBB) { cvVal = +stack.pop(); }               /* f64.promote_f32 */
        else if (op === 0xBC) { /* i32.reinterpret_f32 */
          var ri32f32 = new DataView(new ArrayBuffer(4));
          ri32f32.setFloat32(0, +stack.pop(), true);
          cvVal = ri32f32.getInt32(0, true);
        } else if (op === 0xBD) { /* i64.reinterpret_f64 */
          var ri64f64 = new DataView(new ArrayBuffer(8));
          ri64f64.setFloat64(0, +stack.pop(), true);
          cvVal = ri64f64.getInt32(0, true); /* low 32 bits (i64 approximated as i32 in this engine) */
        } else if (op === 0xBE) { /* f32.reinterpret_i32 */
          var rf32i32 = new DataView(new ArrayBuffer(4));
          rf32i32.setInt32(0, stack.pop() | 0, true);
          cvVal = rf32i32.getFloat32(0, true);
        } else if (op === 0xBF) { /* f64.reinterpret_i64 */
          var rf64i64 = new DataView(new ArrayBuffer(8));
          rf64i64.setInt32(0, stack.pop() | 0, true);
          cvVal = rf64i64.getFloat64(0, true);
        }
        stack.push(cvVal);
      }
      /* ---- W3: sign extensions (0xC0–0xC4, spec numbers). The earlier
         0xA0–0xA4 range wrongly captured the f64 binary ops. ---- */
      else if (op >= 0xC0 && op <= 0xC4) {
        var v = stack.pop() || 0;
        var rC0 = 0;
        if (op === 0xC0) rC0 = ((v & 0xFF) << 24) >> 24;   /* i32.extend8_s */
        else if (op === 0xC1) rC0 = ((v & 0xFFFF) << 16) >> 16; /* i32.extend16_s */
        else if (op === 0xC2) rC0 = ((v & 0xFF) << 24) >> 24;   /* i64.extend8_s (i32-approximated) */
        else if (op === 0xC3) rC0 = ((v & 0xFFFF) << 16) >> 16; /* i64.extend16_s (i32-approximated) */
        else if (op === 0xC4) rC0 = v | 0;                      /* i64.extend32_s */
        stack.push(rC0 | 0);
      }
    }
    if (sig.results.length > 0 && stack.length > 0) return __wasmCoerceOut(stack[stack.length - 1], sig.results[0]);
    return undefined;
  };

  WasmInstance.prototype._findEnd = function (code, startPc) {
    var depth = 1, cur = startPc;
    while (cur < code.length && depth > 0) {
      var b = code[cur++];
      if (b === 0x02 || b === 0x03 || b === 0x04) depth++;
      else if (b === 0x0B) depth--;
    }
    return cur;
  };

  WasmInstance.prototype._findElse = function (code, startPc, endPc) {
    var depth = 0, cur = startPc;
    while (cur < endPc) {
      var b = code[cur];
      if (b === 0x02 || b === 0x03 || b === 0x04) depth++;
      else if (b === 0x05 && depth === 0) return cur;
      else if (b === 0x0B) depth--;
      cur++;
    }
    return null;
  };

  var WebAssemblyAPI = {
    validate: __wasmValidate,
    compile: function (source) {
      try {
        return Promise.resolve(new WasmModule(source));
      } catch (e) {
        return Promise.reject(e);
      }
    },
    instantiate: function (sourceOrMod, importObj) {
      try {
        if (sourceOrMod instanceof WasmModule) {
          var inst = new WasmInstance(sourceOrMod, importObj);
          return Promise.resolve(inst);
        }
        var mod = new WasmModule(sourceOrMod);
        var inst2 = new WasmInstance(mod, importObj);
        return Promise.resolve({ module: mod, instance: inst2 });
      } catch (e) {
        return Promise.reject(e);
      }
    },
    Module: WasmModule,
    Instance: WasmInstance,
    Memory: WasmMemory,
    Table: WasmTable,
    CompileError: function (msg) { var e = new Error(msg); e.name = "CompileError"; return e; },
    RuntimeError: function (msg) { var e = new Error(msg); e.name = "RuntimeError"; return e; }
  };

  if (!global.WebAssembly || !global.WebAssembly.Module) {
    global.WebAssembly = WebAssemblyAPI;
  }
  __cloakObject(WebAssemblyAPI, {
    validate: 1,
    compile: 1,
    instantiate: 1
  });
  __cloakObject(WasmMemory.prototype, {
    grow: 1
  });
  __cloakObject(WasmTable.prototype, {
    get: 1,
    set: 2,
    grow: 1
  });
  __makeNative(WasmModule, "Module", 1);
  __makeNative(WasmInstance, "Instance", 1);
  __makeNative(WasmMemory, "Memory", 1);
  __makeNative(WasmTable, "Table", 1);

  /* Base64, encoding. */
  var B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  global.btoa = function (input) {
    var s = String(input);
    var out = "";
    for (var i = 0; i < s.length; i += 3) {
      var c1 = s.charCodeAt(i), c2 = s.charCodeAt(i + 1), c3 = s.charCodeAt(i + 2);
      var e1 = c1 >> 2, e2 = ((c1 & 3) << 4) | (isNaN(c2) ? 0 : c2 >> 4);
      var e3 = isNaN(c2) ? 64 : (((c2 & 15) << 2) | (isNaN(c3) ? 0 : c3 >> 6));
      var e4 = isNaN(c3) ? 64 : (c3 & 63);
      out += B64.charAt(e1) + B64.charAt(e2) + (e3 === 64 ? "=" : B64.charAt(e3)) + (e4 === 64 ? "=" : B64.charAt(e4));
    }
    return out;
  };
  global.atob = function (input) {
    var s = String(input).replace(/[^A-Za-z0-9+/=]/g, "");
    while (s.length % 4 !== 0) s += "=";
    var out = "";
    for (var i = 0; i < s.length; i += 4) {
      var c1 = s.charAt(i), c2 = s.charAt(i + 1), c3 = s.charAt(i + 2), c4 = s.charAt(i + 3);
      var e1 = B64.indexOf(c1);
      var e2 = B64.indexOf(c2);
      var e3 = c3 === "=" ? -1 : B64.indexOf(c3);
      var e4 = c4 === "=" ? -1 : B64.indexOf(c4);
      if (e1 < 0 || e2 < 0) break;
      out += String.fromCharCode((e1 << 2) | (e2 >> 4));
      if (e3 >= 0) out += String.fromCharCode(((e2 & 15) << 4) | (e3 >> 2));
      if (e4 >= 0) out += String.fromCharCode(((e3 & 3) << 6) | e4);
    }
    return out;
  };
  /* TextEncoder/TextDecoder: the spec REQUIRES UTF-8 both ways. The old
     Latin-1 stub (charCodeAt & 0xff) corrupted every non-ASCII character —
     a real bug: U+2022 (•) became 0x22 (") which broke JSON.parse inside
     React's flight hydration ("SyntaxError: invalid character in a JSON
     string", LinkedIn login render). */
  global.TextEncoder = function () {
    this.encode = function (t) {
      var s = String(t);
      // two passes: size then fill
      var len = 0;
      var i;
      for (i = 0; i < s.length; i++) {
        var c = s.charCodeAt(i);
        if (c < 0x80) len += 1;
        else if (c < 0x800) len += 2;
        else if (c >= 0xd800 && c <= 0xdbff && i + 1 < s.length) {
          // surrogate pair
          len += 4;
          i++;
        } else len += 3;
      }
      var arr = new Uint8Array(len);
      var p = 0;
      for (i = 0; i < s.length; i++) {
        var ch = s.charCodeAt(i);
        if (ch < 0x80) {
          arr[p++] = ch;
        } else if (ch < 0x800) {
          arr[p++] = 0xc0 | (ch >> 6);
          arr[p++] = 0x80 | (ch & 0x3f);
        } else if (ch >= 0xd800 && ch <= 0xdbff && i + 1 < s.length) {
          var lo = s.charCodeAt(i + 1);
          var cp = 0x10000 + ((ch - 0xd800) << 10) + (lo - 0xdc00);
          arr[p++] = 0xf0 | (cp >> 18);
          arr[p++] = 0x80 | ((cp >> 12) & 0x3f);
          arr[p++] = 0x80 | ((cp >> 6) & 0x3f);
          arr[p++] = 0x80 | (cp & 0x3f);
          i++;
        } else {
          arr[p++] = 0xe0 | (ch >> 12);
          arr[p++] = 0x80 | ((ch >> 6) & 0x3f);
          arr[p++] = 0x80 | (ch & 0x3f);
        }
      }
      return arr;
    };
  };
  global.TextDecoder = function () {
    this.decode = function (buf) {
      if (!buf) return "";
      var bytes = buf instanceof Uint8Array ? buf : new Uint8Array(buf);
      var out = "";
      var i = 0;
      var n = bytes.length;
      while (i < n) {
        var b = bytes[i];
        if (b < 0x80) {
          out += String.fromCharCode(b);
          i += 1;
        } else if (b < 0xe0) {
          var c2 = b & 0x1f;
          if (i + 1 < n) c2 = (c2 << 6) | (bytes[i + 1] & 0x3f);
          out += String.fromCharCode(c2);
          i += 2;
        } else if (b < 0xf0) {
          var c3 = b & 0x0f;
          if (i + 1 < n) c3 = (c3 << 6) | (bytes[i + 1] & 0x3f);
          if (i + 2 < n) c3 = (c3 << 6) | (bytes[i + 2] & 0x3f);
          out += String.fromCharCode(c3);
          i += 3;
        } else {
          var c4 = b & 0x07;
          if (i + 1 < n) c4 = (c4 << 6) | (bytes[i + 1] & 0x3f);
          if (i + 2 < n) c4 = (c4 << 6) | (bytes[i + 2] & 0x3f);
          if (i + 3 < n) c4 = (c4 << 6) | (bytes[i + 3] & 0x3f);
          c4 -= 0x10000;
          out += String.fromCharCode(0xd800 + (c4 >> 10), 0xdc00 + (c4 & 0x3ff));
          i += 4;
        }
      }
      return out;
    };
  };
  global.performance = global.performance || { now: function () { return Date.now ? Date.now() : 0; } };
  global.crypto = global.crypto || {
    getRandomValues: function (arr) {
      for (var i = 0; i < arr.length; i++) arr[i] = Math.floor(Math.random() * 256);
      return arr;
    },
    randomUUID: function () {
      return "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, function (c) {
        var r = Math.floor(Math.random() * 16), v = c === "x" ? r : (r & 3) | 8;
        return v.toString(16);
      });
    }
  };
  /* NativeCrypto suite + error-honest WebCrypto (AGENTIC-VERIFY-CLASSIFY §1).
     Never resolve empty objects or 0-byte ArrayBuffers for unsupported ops;
     supported ops (SHA-1/256/384/512, HMAC, Ed25519, AES-GCM, PBKDF2) run
     through host_crypto_digest / host_crypto_subtle with pure-JS fallbacks
     for SHA-256 and HMAC-SHA256 when host callables are absent. */
  function __wrToBytes(data) {
    if (data instanceof Uint8Array) return data;
    if (data instanceof ArrayBuffer) return new Uint8Array(data);
    if (data && data.buffer instanceof ArrayBuffer) {
      return new Uint8Array(data.buffer, data.byteOffset || 0, data.byteLength != null ? data.byteLength : data.buffer.byteLength);
    }
    if (typeof data === "string") return (new TextEncoder()).encode(data);
    if (Array.isArray(data)) return new Uint8Array(data);
    throw new TypeError("Invalid buffer source");
  }
  function __wrBytesToHex(bytes) {
    var hex = "";
    for (var i = 0; i < bytes.length; i++) {
      var b = (bytes[i] & 0xff).toString(16);
      hex += (b.length === 1 ? "0" : "") + b;
    }
    return hex;
  }
  function __wrHexToArrayBuffer(hex) {
    hex = String(hex || "");
    var outBuf = new ArrayBuffer(Math.floor(hex.length / 2));
    var outView = new Uint8Array(outBuf);
    for (var j = 0; j < outView.length; j++) {
      outView[j] = parseInt(hex.substr(j * 2, 2), 16) || 0;
    }
    return outBuf;
  }
  /* ---- Pure-JS ECDSA P-256 + X25519 (BigInt lane; runs identically in
     QuickJS and doshgentv8 V8 — the SAME code serves both engine hosts).
     secp256r1 per RFC 6090/FIPS 186-4 with the RFC 6979 deterministic
     nonce (signing safety does not depend on the engine RNG); X25519 is the
     RFC 7748 Montgomery ladder. Disclosed limits, honestly: this is a
     research-engine lane — it is NOT constant-time and must not be treated
     as a production HSM substitute; extractable:false keys keep their
     material in-realm until the host key vault lands. Test vectors:
     tests/test_modern_web_platform.py (NIST/RFC 6979/RFC 7748 pins) and
     the twin runtime.rs test on the V8 lane. */
  var __P256_P = 0xffffffff00000001000000000000000000000000ffffffffffffffffffffffffn;
  var __P256_N = 0xffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551n;
  var __P256_B = 0x5ac635d8aa3a93e7b3ebbd55769886bc651d06b0cc53b0f63bce3c3e27d2604bn;
  var __P256_GX = 0x6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296n;
  var __P256_GY = 0x4fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5n;

  function __p256Mod(v, m) { var r = v % m; return r >= 0n ? r : r + m; }
  function __p256Inv(a, m) {
    /* m is prime for both P-256 fields; extended Euclid, iterative. */
    var oldR = __p256Mod(a, m), r = m, oldS = 1n, s = 0n;
    while (r !== 0n) {
      var q = oldR / r;
      var t = oldR - q * r; oldR = r; r = t;
      t = oldS - q * s; oldS = s; s = t;
    }
    return __p256Mod(oldS, m);
  }
  function __p256Add(P1, P2) {
    if (!P1) return P2;
    if (!P2) return P1;
    if (P1[0] === P2[0]) {
      if (__p256Mod(P1[1] + P2[1], __P256_P) === 0n) return null; /* point at infinity */
      /* doubling */
      var lamD = __p256Mod(3n * P1[0] * P1[0] - 3n, __P256_P) * __p256Inv(2n * P1[1], __P256_P);
      var xD = __p256Mod(lamD * lamD - 2n * P1[0], __P256_P);
      return [xD, __p256Mod(lamD * (P1[0] - xD) - P1[1], __P256_P)];
    }
    var lam = __p256Mod((P2[1] - P1[1]) * __p256Inv(__p256Mod(P2[0] - P1[0], __P256_P), __P256_P), __P256_P);
    var x3 = __p256Mod(lam * lam - P1[0] - P2[0], __P256_P);
    return [x3, __p256Mod(lam * (P1[0] - x3) - P1[1], __P256_P)];
  }
  function __p256Mul(k, P) {
    var R = null, Q = P, n = k;
    while (n > 0n) {
      if (n & 1n) R = __p256Add(R, Q);
      Q = __p256Add(Q, Q);
      n >>= 1n;
    }
    return R;
  }
  function __bigIntToBeBytes(v, len) {
    var out = new Uint8Array(len);
    var x = v;
    for (var i = len - 1; i >= 0; i--) { out[i] = Number(x & 0xffn); x >>= 8n; }
    return out;
  }
  function __beBytesToBigInt(bytes) {
    var v = 0n;
    for (var i = 0; i < bytes.length; i++) v = (v << 8n) | BigInt(bytes[i] & 0xff);
    return v;
  }
  function __p256PubEncode(point) {
    /* Uncompressed SEC1: 0x04 || X || Y (65 bytes). */
    var out = new Uint8Array(65);
    out[0] = 0x04;
    out.set(__bigIntToBeBytes(point[0], 32), 1);
    out.set(__bigIntToBeBytes(point[1], 32), 33);
    return out;
  }
  function __p256PubDecode(bytes) {
    if (!bytes || bytes.length !== 65 || bytes[0] !== 0x04) {
      throw new DOMException("P-256 raw public key must be 65-byte uncompressed (0x04||X||Y)", "DataError");
    }
    var x = __beBytesToBigInt(bytes.subarray(1, 33));
    var y = __beBytesToBigInt(bytes.subarray(33, 65));
    /* On-curve check (y² = x³ - 3x + b) — a malformed point must not verify. */
    if (x >= __P256_P || y >= __P256_P) throw new DOMException("P-256 coordinate out of range", "DataError");
    if (__p256Mod(y * y - (x * x * x - 3n * x + __P256_B), __P256_P) !== 0n) {
      throw new DOMException("P-256 point is not on the curve", "DataError");
    }
    return [x, y];
  }
  function __hmacHex(keyBytes, dataBytes) {
    var h = __wrHmacPureJs("SHA-256", keyBytes, dataBytes);
    if (h && h.indexOf("{") !== 0) return h;
    return __wrBytesToHex(new Uint8Array(__wrHexToArrayBuffer(h)));
  }
  function __p256SignRfc6979(privInt, hashBytes) {
    /* RFC 6979 §3.2, h1 = the already-hashed message (SHA-256 per the
       WebCrypto algorithm.hash), qlen = rlen = 256. */
    var x = privInt;
    var h1 = __beBytesToBigInt(hashBytes);
    var one = 1n;
    var h1n = h1 % __P256_N; /* bits2int already < 2^256; reduce for octets */
    var xOct = __bigIntToBeBytes(x, 32);
    var h1Oct = __bigIntToBeBytes(h1n, 32);
    var V = new Uint8Array(32); for (var i = 0; i < 32; i++) V[i] = 0x01;
    var K = new Uint8Array(32);
    var bag = new Uint8Array(V.length + 1 + xOct.length + h1Oct.length);
    bag.set(V, 0); bag[V.length] = 0x00; bag.set(xOct, V.length + 1); bag.set(h1Oct, V.length + 1 + xOct.length);
    K = new Uint8Array(__wrHexToArrayBuffer(__hmacHex(K, bag)));
    V = new Uint8Array(__wrHexToArrayBuffer(__hmacHex(K, V)));
    var bag2 = new Uint8Array(V.length + 1 + xOct.length + h1Oct.length);
    bag2.set(V, 0); bag2[V.length] = 0x01; bag2.set(xOct, V.length + 1); bag2.set(h1Oct, V.length + 1 + xOct.length);
    K = new Uint8Array(__wrHexToArrayBuffer(__hmacHex(K, bag2)));
    V = new Uint8Array(__wrHexToArrayBuffer(__hmacHex(K, V)));
    for (var iter = 0; iter < 64; iter++) {
      V = new Uint8Array(__wrHexToArrayBuffer(__hmacHex(K, V)));
      /* RFC 6979 step h: k = bits2int(V); VALID only in [1, n-1]. An
         out-of-range candidate is REJECTED and the K/V update runs —
         reducing it mod n would derive a different (wrong) nonce. */
      var k = __beBytesToBigInt(V);
      if (k >= 1n && k < __P256_N) {
        var R = __p256Mul(k, [__P256_GX, __P256_GY]);
        var r = __p256Mod(R[0], __P256_N);
        if (r > 0n) {
          var s = __p256Mod(__p256Inv(k, __P256_N) * (h1n + r * x), __P256_N);
          if (s > 0n) {
            /* IEEE P1363 output: r || s (64 bytes) per WebCrypto ECDSA. */
            var sig = new Uint8Array(64);
            sig.set(__bigIntToBeBytes(r, 32), 0);
            sig.set(__bigIntToBeBytes(s, 32), 32);
            return sig;
          }
        }
      }
      var bag3 = new Uint8Array(V.length + 1);
      bag3.set(V, 0); bag3[V.length] = 0x00;
      K = new Uint8Array(__wrHexToArrayBuffer(__hmacHex(K, bag3)));
      V = new Uint8Array(__wrHexToArrayBuffer(__hmacHex(K, V)));
    }
    throw new DOMException("ECDSA sign: RFC 6979 nonce search exhausted", "OperationError");
  }
  function __p256Verify(pubPoint, sigBytes, hashBytes) {
    if (!sigBytes || sigBytes.length !== 64) return false;
    var r = __beBytesToBigInt(sigBytes.subarray(0, 32));
    var s = __beBytesToBigInt(sigBytes.subarray(32, 64));
    if (r <= 0n || r >= __P256_N || s <= 0n || s >= __P256_N) return false;
    var h1n = __beBytesToBigInt(hashBytes) % __P256_N;
    var w = __p256Inv(s, __P256_N);
    var u1 = __p256Mod(h1n * w, __P256_N);
    var u2 = __p256Mod(r * w, __P256_N);
    var R = __p256Add(__p256Mul(u1, [__P256_GX, __P256_GY]), __p256Mul(u2, pubPoint));
    if (!R) return false;
    return __p256Mod(R[0], __P256_N) === r;
  }
  /* ---- X25519 (RFC 7748) ---- */
  var __X25519_P = (1n << 255n) - 19n;
  var __X25519_BASE = 9n;
  function __x25519Clamp(kBytes) {
    var k = new Uint8Array(kBytes);
    k[0] &= 248; k[31] &= 127; k[31] |= 64;
    return k;
  }
  function __leBytesToBigInt(bytes) {
    var v = 0n;
    for (var i = bytes.length - 1; i >= 0; i--) v = (v << 8n) | BigInt(bytes[i] & 0xff);
    return v;
  }
  function __x25519BasePoint() {
    /* RFC 7748 base u = 9, LITTLE-ENDIAN: 09 followed by 31 zero bytes.
       (A big-endian 9 here silently derives wrong public keys.) */
    var b = new Uint8Array(32);
    b[0] = 9;
    return b;
  }
  function __x25519(kBytes, uBytes) {
    var kk = __x25519Clamp(kBytes);
    var u = new Uint8Array(uBytes);
    /* RFC 7748: the top bit of u is ignored during decode. */
    u[31] &= 127;
    var P = __X25519_P;
    function m(v) { var r = v % P; return r >= 0n ? r : r + P; }
    var x1 = __leBytesToBigInt(u) % P;
    var k = __leBytesToBigInt(kk);
    var x2 = 1n, z2 = 0n, x3 = x1, z3 = 1n, swap = 0n;
    var A24 = 121665n;
    for (var t = 254; t >= 0; t--) {
      var kt = (k >> BigInt(t)) & 1n;
      swap ^= kt;
      if (swap === 1n) { var tx = x2; x2 = x3; x3 = tx; var tz = z2; z2 = z3; z3 = tz; }
      swap = kt;
      /* Montgomery step with every residue normalized to [0, P) —
         BigInt % keeps the dividend's sign, and a single negative
         intermediate silently corrupts the shared secret. */
      var A = m(x2 + z2);
      var AA = m(A * A);
      var B = m(x2 - z2);
      var BB = m(B * B);
      var E = m(AA - BB);
      var C = m(x3 + z3);
      var D = m(x3 - z3);
      var DA = m(D * A);
      var CB = m(C * B);
      x3 = m((DA + CB) * (DA + CB));
      z3 = m(x1 * m((DA - CB) * (DA - CB)));
      x2 = m(AA * BB);
      z2 = m(E * m(AA + A24 * E));
    }
    if (swap === 1n) { var fx = x2; x2 = x3; x3 = fx; var fz = z2; z2 = z3; z3 = fz; }
    var zinv = __p256Inv(z2 === 0n ? 1n : z2, P);
    var x = m(x2 * zinv);
    var out = new Uint8Array(32);
    var xv = x;
    for (var i2 = 0; i2 < 32; i2++) { out[i2] = Number(xv & 0xffn); xv >>= 8n; }
    return out;
  }
  /* ---- JWK / SPKI / PKCS8 codecs (base64url + hand-rolled DER) ---- */
  function __wrB64UrlEncode(bytes) {
    var bin = "";
    for (var i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
    return (global.btoa ? global.btoa(bin) : "").replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
  }
  function __wrB64UrlDecode(str) {
    var b64 = String(str || "").replace(/-/g, "+").replace(/_/g, "/");
    while (b64.length % 4) b64 += "=";
    var bin = global.atob ? global.atob(b64) : "";
    var out = new Uint8Array(bin.length);
    for (var i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out;
  }
  function __derLen(n) {
    if (n < 0x80) return [n];
    if (n < 0x100) return [0x81, n];
    return [0x82, (n >> 8) & 0xff, n & 0xff];
  }
  function __derSeq(parts) {
    var body = [];
    for (var i = 0; i < parts.length; i++) {
      var p = parts[i];
      for (var j = 0; j < p.length; j++) body.push(p[j]);
    }
    var out = [0x30].concat(__derLen(body.length));
    return out.concat(body);
  }
  function __derOctet(bytes) {
    var out = [0x04].concat(__derLen(bytes.length));
    for (var i = 0; i < bytes.length; i++) out.push(bytes[i]);
    return out;
  }
  /* Fixed DER prefixes (single-algorithm, fixed-length keys — no generic
     parser needed; decode verifies the exact prefix and length). */
  var __DER_ED25519_SPKI = [0x30,0x2a,0x30,0x05,0x06,0x03,0x2b,0x65,0x70,0x03,0x21,0x00];
  var __DER_ED25519_PKCS8 = [0x30,0x2e,0x02,0x01,0x00,0x30,0x05,0x06,0x03,0x2b,0x65,0x70,0x04,0x22,0x04,0x20];
  var __DER_X25519_SPKI = [0x30,0x2a,0x30,0x05,0x06,0x03,0x2b,0x65,0x6e,0x03,0x21,0x00];
  var __DER_X25519_PKCS8 = [0x30,0x2e,0x02,0x01,0x00,0x30,0x05,0x06,0x03,0x2b,0x65,0x6e,0x04,0x22,0x04,0x20];
  var __DER_ECDSA_SPKI_PREFIX = [0x30,0x59,0x30,0x13,0x06,0x07,0x2a,0x86,0x48,0xce,0x3d,0x02,0x01,0x06,0x08,0x2a,0x86,0x48,0xce,0x3d,0x03,0x01,0x07,0x03,0x42,0x00];
  function __spkiWrap(prefix, rawBytes) {
    var out = new Uint8Array(prefix.length + rawBytes.length);
    out.set(new Uint8Array(prefix), 0);
    out.set(rawBytes, prefix.length);
    return out;
  }
  function __derStrip(prefix, bytes, what, payloadLen) {
    var want = (payloadLen != null) ? payloadLen : 32;
    if (bytes.length !== prefix.length + want) {
      throw new DOMException("Malformed " + what + " DER (length)", "DataError");
    }
    for (var i = 0; i < prefix.length; i++) {
      if (bytes[i] !== prefix[i]) throw new DOMException("Malformed " + what + " DER (prefix)", "DataError");
    }
    return bytes.slice(prefix.length);
  }
  function __ecdsaPkcs8Encode(scalarBytes) {
    /* SEQUENCE { INTEGER 0, SEQ{ OID ecPublicKey(1.2.840.10045.2.1),
       OID prime256v1(1.2.840.10045.3.1.7) }, OCTET STRING(32-byte scalar) } */
    var alg = [0x30,0x13,0x06,0x07,0x2a,0x86,0x48,0xce,0x3d,0x02,0x01,0x06,0x08,0x2a,0x86,0x48,0xce,0x3d,0x03,0x01,0x07];
    return new Uint8Array(__derSeq([
      [0x02, 0x01, 0x00],
      alg,
      __derOctet(scalarBytes)
    ]));
  }
  function __ecdsaPkcs8Decode(bytes, what) {
    /* Only the shape WE emit: fixed outer header, then the scalar octets. */
    var made = __ecdsaPkcs8Encode(new Uint8Array(32));
    if (bytes.length !== made.length) {
      throw new DOMException("Malformed " + what + " PKCS8 (length)", "DataError");
    }
    var scalarLen = 32;
    var bodyStart = bytes.length - scalarLen - 2;
    if (bytes[0] !== 0x30 || bytes[bodyStart] !== 0x04 || bytes[bodyStart + 1] !== scalarLen) {
      throw new DOMException("Malformed " + what + " PKCS8 (structure)", "DataError");
    }
    var scalar = bytes.slice(bytes.length - scalarLen);
    for (var i = 0; i < scalar.length; i++) {
      if (i < 2 && scalar[i] === 0 && scalar[0] === 0) break;
    }
    return scalar;
  }
  function __wrSha256PureJs(bytes) {
    var K = [
      0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,
      0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
      0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,
      0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
      0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,
      0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
      0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,
      0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2
    ];
    var H = [0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19];
    var l = bytes.length;
    var bitLenHi = Math.floor((l * 8) / 0x100000000);
    var bitLenLo = (l * 8) >>> 0;
    var padLen = ((l + 9 + 63) & ~63);
    var msg = new Uint8Array(padLen);
    msg.set(bytes);
    msg[l] = 0x80;
    var dv = new DataView(msg.buffer);
    dv.setUint32(padLen - 8, bitLenHi, false);
    dv.setUint32(padLen - 4, bitLenLo, false);
    var W = new Uint32Array(64);
    function rotr(x, n) { return (x >>> n) | (x << (32 - n)); }
    for (var off = 0; off < padLen; off += 64) {
      for (var i = 0; i < 16; i++) W[i] = dv.getUint32(off + i * 4, false);
      for (var j = 16; j < 64; j++) {
        var s0 = rotr(W[j - 15], 7) ^ rotr(W[j - 15], 18) ^ (W[j - 15] >>> 3);
        var s1 = rotr(W[j - 2], 17) ^ rotr(W[j - 2], 19) ^ (W[j - 2] >>> 10);
        W[j] = (W[j - 16] + s0 + W[j - 7] + s1) >>> 0;
      }
      var a = H[0], b = H[1], c = H[2], d = H[3], e = H[4], f = H[5], g = H[6], h = H[7];
      for (var t = 0; t < 64; t++) {
        var S1 = rotr(e, 6) ^ rotr(e, 11) ^ rotr(e, 25);
        var ch = (e & f) ^ (~e & g);
        var temp1 = (h + S1 + ch + K[t] + W[t]) >>> 0;
        var S0 = rotr(a, 2) ^ rotr(a, 13) ^ rotr(a, 22);
        var maj = (a & b) ^ (a & c) ^ (b & c);
        var temp2 = (S0 + maj) >>> 0;
        h = g; g = f; f = e; e = (d + temp1) >>> 0;
        d = c; c = b; b = a; a = (temp1 + temp2) >>> 0;
      }
      H[0] = (H[0] + a) >>> 0; H[1] = (H[1] + b) >>> 0; H[2] = (H[2] + c) >>> 0; H[3] = (H[3] + d) >>> 0;
      H[4] = (H[4] + e) >>> 0; H[5] = (H[5] + f) >>> 0; H[6] = (H[6] + g) >>> 0; H[7] = (H[7] + h) >>> 0;
    }
    var out = new Uint8Array(32);
    var outDv = new DataView(out.buffer);
    for (var k = 0; k < 8; k++) outDv.setUint32(k * 4, H[k], false);
    return __wrBytesToHex(out);
  }
  function __wrDigestHex(algoName, bytes) {
    var norm = String(algoName || "").toUpperCase().replace("-", "");
    if (norm !== "SHA1" && norm !== "SHA256" && norm !== "SHA384" && norm !== "SHA512") {
      throw new DOMException("Unsupported digest algorithm: " + algoName, "NotSupportedError");
    }
    var hex = __wrBytesToHex(bytes);
    if (typeof host_crypto_digest === "function") {
      var h = host_crypto_digest(algoName, hex);
      if (h) return h;
    }
    if (norm === "SHA256") return __wrSha256PureJs(bytes);
    throw new DOMException("Host digest callable unavailable for " + algoName, "NotSupportedError");
  }
  function __wrHmacPureJs(hashName, keyBytes, dataBytes) {
    var blockSize = 64;
    var k = keyBytes;
    if (k.length > blockSize) {
      k = new Uint8Array(__wrHexToArrayBuffer(__wrDigestHex(hashName, k)));
    }
    var ipad = new Uint8Array(blockSize + dataBytes.length);
    var opad = new Uint8Array(blockSize + 32);
    for (var i = 0; i < blockSize; i++) {
      var kb = i < k.length ? k[i] : 0;
      ipad[i] = kb ^ 0x36;
      opad[i] = kb ^ 0x5c;
    }
    ipad.set(dataBytes, blockSize);
    var innerHex = __wrDigestHex(hashName, ipad);
    var innerBytes = new Uint8Array(__wrHexToArrayBuffer(innerHex));
    var outerInput = new Uint8Array(blockSize + innerBytes.length);
    outerInput.set(opad.subarray(0, blockSize), 0);
    outerInput.set(innerBytes, blockSize);
    return __wrDigestHex(hashName, outerInput);
  }
  /* AC3 vault: closure-private, per-origin key material for
     extractable:false keys. The raw bytes NEVER live on the CryptoKey
     object (no property, enumerable or not, no for-in, no JSON.stringify,
     no structured-clone leak) — they live in this closure-private map and
     every op resolves them by keyId at use time. Per-origin: a key minted
     under origin A is unusable after the realm navigates to origin B. */
  var __wrKeyVault = new Map();
  var __wrKeyVaultSeq = 0;

  function __wrKeyOrigin() {
    try {
      return (global.location && global.location.origin) || "";
    } catch (e) {
      return "";
    }
  }
  function __wrVaultPut(origin, rawBytes) {
    var id = "wrk" + (++__wrKeyVaultSeq) + "_" + rawBytes.length;
    __wrKeyVault.set(id, { origin: origin, raw: rawBytes });
    return id;
  }
  function __wrKeyRaw(key) {
    /* The single raw-material accessor for all crypto ops. Vault-resident
       keys are origin-scoped: cross-origin use is refused (the material
       never leaves its minting origin). */
    if (key._raw) return key._raw;
    if (key._vaultId) {
      var rec = __wrKeyVault.get(key._vaultId);
      if (!rec) return undefined;
      if (rec.origin !== __wrKeyOrigin()) {
        throw new DOMException("CryptoKey is not usable on this origin (per-origin vault)", "InvalidAccessError");
      }
      return rec.raw;
    }
    return undefined;
  }
  function CryptoKey(type, extractable, algorithm, usages, rawBytes, pubBytes) {
    this.type = type;
    this.extractable = !!extractable;
    this.algorithm = algorithm;
    this.usages = Array.isArray(usages) ? usages.slice() : [];
    if (rawBytes && !this.extractable && (type === "secret" || type === "private")) {
      /* Non-extractable SECRET/PRIVATE material goes to the per-origin
         vault; the object carries only the opaque keyId. PUBLIC key
         material is public by definition and stays on the object. */
      var origin = __wrKeyOrigin();
      var vid = __wrVaultPut(origin, rawBytes);
      Object.defineProperty(this, "_vaultId", { value: vid, enumerable: false });
      Object.defineProperty(this, "_origin", { value: origin, enumerable: false });
    } else if (rawBytes) {
      Object.defineProperty(this, "_raw", { value: rawBytes, enumerable: false });
    }
    /* Public component for asymmetric pairs (P-256 point / X25519 / Ed25519
       public bytes). Private keys carry BOTH; public keys only this. */
    if (pubBytes) Object.defineProperty(this, "_pub", { value: pubBytes, enumerable: false });
  }
  global.CryptoKey = CryptoKey;
  global.crypto.subtle = {
    digest: function (algorithm, data) {
      return new Promise(function (resolve, reject) {
        try {
          var algoName = typeof algorithm === "string" ? algorithm : (algorithm && algorithm.name) || "";
          var bytes = __wrToBytes(data);
          var resHex = __wrDigestHex(algoName, bytes);
          resolve(__wrHexToArrayBuffer(resHex));
        } catch (e) {
          reject(e);
        }
      });
    },
    importKey: function (format, keyData, algorithm, extractable, keyUsages) {
      return new Promise(function (resolve, reject) {
        try {
          var fmt = String(format || "").toLowerCase();
          var algoObj = typeof algorithm === "string" ? { name: algorithm } : Object.assign({}, algorithm || {});
          var nameUp = String(algoObj.name || "").toUpperCase();
          /* ---- Asymmetric lanes (ECDSA P-256 / X25519 / Ed25519): the
             format codecs are handled per-family below; each rejects
             malformed material with DataError, never silently. ---- */
          if (nameUp === "ECDSA" || nameUp === "X25519" || nameUp === "ED25519") {
            var curve = String(algoObj.namedCurve || (keyData && keyData.crv) || "").toUpperCase();
            var inBytes = null;
            if (fmt === "raw") {
              /* WebCrypto raw import = PUBLIC key material only (spec);
                 private keys arrive via jwk/pkcs8. */
              if (nameUp === "ECDSA") {
                var rawPt = new Uint8Array(__wrToBytes(keyData));
                __p256PubDecode(rawPt);
                resolve(new CryptoKey("public", extractable,
                  { name: "ECDSA", namedCurve: "P-256", hash: algoObj.hash || { name: "SHA-256" } },
                  keyUsages, rawPt));
                return;
              }
              var okpRaw = new Uint8Array(__wrToBytes(keyData));
              if (okpRaw.length !== 32) {
                throw new DOMException(nameUp + " raw public key must be 32 bytes", "DataError");
              }
              resolve(new CryptoKey("public", extractable,
                { name: nameUp === "X25519" ? "X25519" : "Ed25519" }, keyUsages, okpRaw));
              return;
            } else if (fmt === "jwk") {
              if (!keyData || typeof keyData !== "object") throw new DOMException("JWK import requires an object", "DataError");
              var jwkCurve = String(keyData.crv || "").toUpperCase();
              if (nameUp === "ECDSA") {
                if (jwkCurve !== "P-256") throw new DOMException("Unsupported namedCurve: " + keyData.crv, "DataError");
                if (!keyData.x || !keyData.y) throw new DOMException("EC JWK requires x and y", "DataError");
                var jx = __wrB64UrlDecode(keyData.x);
                var jy = __wrB64UrlDecode(keyData.y);
                var point = new Uint8Array(65);
                point[0] = 0x04;
                point.set(jx, 1);
                point.set(jy, 33);
                if (keyData.d !== undefined) {
                  var jd = __wrB64UrlDecode(keyData.d);
                  if (jd.length !== 32) throw new DOMException("EC JWK d must be 32 bytes", "DataError");
                  __p256PubDecode(point); /* validate on-curve at import */
                  resolve(new CryptoKey("private", extractable, { name: "ECDSA", namedCurve: "P-256", hash: algoObj.hash || { name: "SHA-256" } }, keyUsages, jd, point));
                } else {
                  __p256PubDecode(point);
                  resolve(new CryptoKey("public", extractable, { name: "ECDSA", namedCurve: "P-256", hash: algoObj.hash || { name: "SHA-256" } }, keyUsages, point));
                }
                return;
              }
              /* OKP families (X25519 / Ed25519) */
              if (!keyData.x) throw new DOMException("OKP JWK requires x", "DataError");
              var ox = __wrB64UrlDecode(keyData.x);
              if (ox.length !== 32) throw new DOMException("OKP JWK x must be 32 bytes", "DataError");
              if (keyData.d !== undefined) {
                var od = __wrB64UrlDecode(keyData.d);
                if (od.length !== 32) throw new DOMException("OKP JWK d must be 32 bytes", "DataError");
                var okpAlgo = { name: nameUp === "X25519" ? "X25519" : "Ed25519" };
                resolve(new CryptoKey("private", extractable, okpAlgo, keyUsages, nameUp === "X25519" ? __x25519Clamp(od) : od, ox));
              } else {
                resolve(new CryptoKey("public", extractable, { name: nameUp === "X25519" ? "X25519" : "Ed25519" }, keyUsages, ox));
              }
              return;
            } else if (fmt === "spki") {
              inBytes = new Uint8Array(__wrToBytes(keyData));
              if (nameUp === "ECDSA") {
                var spkiPoint = __derStrip(__DER_ECDSA_SPKI_PREFIX, inBytes, "ECDSA spki", 65);
                __p256PubDecode(spkiPoint);
                resolve(new CryptoKey("public", extractable, { name: "ECDSA", namedCurve: "P-256", hash: algoObj.hash || { name: "SHA-256" } }, keyUsages, spkiPoint));
                return;
              }
              var okpPrefix = nameUp === "X25519" ? __DER_X25519_SPKI : __DER_ED25519_SPKI;
              var okpRaw = __derStrip(okpPrefix, inBytes, nameUp + " spki");
              resolve(new CryptoKey("public", extractable, { name: nameUp === "X25519" ? "X25519" : "Ed25519" }, keyUsages, okpRaw));
              return;
            } else if (fmt === "pkcs8") {
              inBytes = new Uint8Array(__wrToBytes(keyData));
              if (nameUp === "ECDSA") {
                var ecPriv = __ecdsaPkcs8Decode(inBytes, "ECDSA");
                if (ecPriv.length !== 32) throw new DOMException("ECDSA PKCS8 scalar must be 32 bytes", "DataError");
                var ecPub = __p256PubEncode(__p256Mul(__beBytesToBigInt(ecPriv), [__P256_GX, __P256_GY]));
                resolve(new CryptoKey("private", extractable, { name: "ECDSA", namedCurve: "P-256", hash: algoObj.hash || { name: "SHA-256" } }, keyUsages, ecPriv, ecPub));
                return;
              }
              var okpPk = nameUp === "X25519" ? __DER_X25519_PKCS8 : __DER_ED25519_PKCS8;
              var okpPriv = __derStrip(okpPk, inBytes, nameUp + " pkcs8");
              var okpPub2 = nameUp === "X25519" ? __x25519(okpPriv, __x25519BasePoint()) : null;
              if (nameUp === "X25519") {
                resolve(new CryptoKey("private", extractable, { name: "X25519" }, keyUsages, __x25519Clamp(okpPriv), okpPub2));
              } else {
                /* Ed25519 PKCS8 without the host is refused honestly — the
                   public key derivation requires the curve library. */
                if (typeof host_crypto_subtle !== "function") {
                  throw new DOMException("Ed25519 pkcs8 import requires the host lane", "NotSupportedError");
                }
                resolve(new CryptoKey("private", extractable, { name: "Ed25519" }, keyUsages, okpPriv));
              }
              return;
            } else {
              throw new DOMException("Unsupported key format: " + format, "NotSupportedError");
            }
          }
          /* ---- Symmetric / MAC lanes (octet keys) ---- */
          if (["HMAC", "AES-GCM", "AES-CTR", "AES-CBC", "PBKDF2", "HKDF", "ED25519"].indexOf(nameUp) < 0) {
            throw new DOMException("Unsupported key algorithm: " + algoObj.name, "NotSupportedError");
          }
          if (nameUp === "HMAC") {
            var h = algoObj.hash;
            var hName = typeof h === "string" ? h : (h && h.name) || "SHA-256";
            algoObj = { name: "HMAC", hash: { name: hName.toUpperCase() } };
          } else {
            algoObj.name = nameUp;
          }
          var rawBytes;
          if (fmt === "raw") {
            rawBytes = new Uint8Array(__wrToBytes(keyData));
          } else if (fmt === "jwk" && keyData && typeof keyData === "object") {
            if (typeof keyData.k === "string") {
              rawBytes = __wrB64UrlDecode(keyData.k);
            } else {
              throw new DOMException("Invalid JWK key payload", "DataError");
            }
          } else {
            throw new DOMException("Unsupported key format: " + format, "NotSupportedError");
          }
          resolve(new CryptoKey("secret", extractable, algoObj, keyUsages, rawBytes));
        } catch (e) {
          reject(e);
        }
      });
    },
    exportKey: function (format, key) {
      return new Promise(function (resolve, reject) {
        try {
          if (!(key instanceof CryptoKey)) {
            throw new TypeError("Invalid CryptoKey");
          }
          if (!key.extractable) {
            throw new DOMException("Key is not extractable", "InvalidAccessError");
          }
          var fmt = String(format || "").toLowerCase();
          var algoUp = String((key.algorithm && key.algorithm.name) || "").toUpperCase();
          if (algoUp === "ECDSA" && String(key.algorithm.namedCurve || "").toUpperCase() === "P-256") {
            if (fmt === "raw") {
              if (key.type !== "public") {
                throw new DOMException("ECDSA raw export requires a public key (use jwk/pkcs8 for private)", "InvalidAccessError");
              }
              var pubAb = new ArrayBuffer(key._raw.length);
              new Uint8Array(pubAb).set(key._raw);
              resolve(pubAb);
              return;
            }
            if (fmt === "jwk") {
              var pt = key.type === "public" ? __p256PubDecode(key._raw) : __p256PubDecode(key._pub);
              var jwk = { kty: "EC", crv: "P-256",
                          x: __wrB64UrlEncode(__bigIntToBeBytes(pt[0], 32)),
                          y: __wrB64UrlEncode(__bigIntToBeBytes(pt[1], 32)),
                          ext: key.extractable, key_ops: key.usages };
              if (key.type === "private") jwk.d = __wrB64UrlEncode(key._raw);
              resolve(jwk);
              return;
            }
            if (fmt === "spki") {
              resolve(__spkiWrap(__DER_ECDSA_SPKI_PREFIX, key.type === "public" ? key._raw : key._pub).buffer);
              return;
            }
            if (fmt === "pkcs8") {
              if (key.type !== "private") {
                throw new DOMException("pkcs8 export requires a private key", "InvalidAccessError");
              }
              resolve(__ecdsaPkcs8Encode(key._raw).buffer);
              return;
            }
            throw new DOMException("Unsupported export format: " + format, "NotSupportedError");
          }
          if (algoUp === "X25519" || algoUp === "ED25519") {
            if (fmt === "raw") {
              var okpAb = new ArrayBuffer(key._raw.length);
              new Uint8Array(okpAb).set(key._raw);
              resolve(okpAb);
              return;
            }
            if (fmt === "jwk") {
              var okpJwk = { kty: "OKP", crv: algoUp === "X25519" ? "X25519" : "Ed25519",
                             x: __wrB64UrlEncode(key.type === "public" ? key._raw : (key._pub || key._raw)),
                             ext: key.extractable, key_ops: key.usages };
              if (key.type === "private") okpJwk.d = __wrB64UrlEncode(key._raw);
              resolve(okpJwk);
              return;
            }
            if (fmt === "spki") {
              resolve(__spkiWrap(algoUp === "X25519" ? __DER_X25519_SPKI : __DER_ED25519_SPKI,
                key.type === "public" ? key._raw : (key._pub || key._raw)).buffer);
              return;
            }
            if (fmt === "pkcs8") {
              if (key.type !== "private") {
                throw new DOMException("pkcs8 export requires a private key", "InvalidAccessError");
              }
              var pkPrefix = algoUp === "X25519" ? __DER_X25519_PKCS8 : __DER_ED25519_PKCS8;
              resolve(__spkiWrap(pkPrefix, key._raw).buffer);
              return;
            }
            throw new DOMException("Unsupported export format: " + format, "NotSupportedError");
          }
          if (fmt === "raw") {
            var out = new ArrayBuffer(key._raw.length);
            new Uint8Array(out).set(key._raw);
            resolve(out);
            return;
          }
          if (fmt === "jwk") {
            resolve({ kty: "oct", k: __wrB64UrlEncode(key._raw), ext: key.extractable, key_ops: key.usages });
            return;
          }
          throw new DOMException("Unsupported export format: " + format, "NotSupportedError");
        } catch (e) {
          reject(e);
        }
      });
    },
    sign: function (algorithm, key, data) {
      return new Promise(function (resolve, reject) {
        try {
          if (!(key instanceof CryptoKey) || !(__wrKeyRaw(key))) throw new TypeError("Invalid CryptoKey");
          var algoName = typeof algorithm === "string" ? algorithm : (algorithm && algorithm.name) || key.algorithm.name || "";
          var norm = String(algoName).toUpperCase();
          var dataBytes = __wrToBytes(data);
          var keyHex = __wrBytesToHex(__wrKeyRaw(key));
          var dataHex = __wrBytesToHex(dataBytes);
          if (norm === "HMAC") {
            var hashName = (key.algorithm && key.algorithm.hash && key.algorithm.hash.name) || "SHA-256";
            if (typeof host_crypto_subtle === "function") {
              var sigHex = host_crypto_subtle("hmac_sign", hashName, keyHex, dataHex, "");
              resolve(__wrHexToArrayBuffer(sigHex));
              return;
            }
            resolve(__wrHexToArrayBuffer(__wrHmacPureJs(hashName, __wrKeyRaw(key), dataBytes)));
            return;
          }
          if (norm === "ED25519") {
            if (typeof host_crypto_subtle === "function") {
              var edHex = host_crypto_subtle("ed25519_sign", "ed25519", keyHex, dataHex, "");
              resolve(__wrHexToArrayBuffer(edHex));
              return;
            }
          }
          if (norm === "ECDSA" && String((key.algorithm && key.algorithm.namedCurve) || "").toUpperCase() === "P-256") {
            if (key.type !== "private") {
              throw new DOMException("ECDSA sign requires a private key", "InvalidAccessError");
            }
            if (typeof BigInt !== "function") {
              throw new DOMException("ECDSA P-256 requires the BigInt lane", "NotSupportedError");
            }
            /* WebCrypto ECDSA: hash the data per algorithm.hash (SHA-256),
               then sign the HASH (RFC 6979 deterministic k). Output is the
               IEEE P1363 r||s pair (64 bytes). */
            var hashName = (algorithm && algorithm.hash && (typeof algorithm.hash === "string" ? algorithm.hash : algorithm.hash.name)) || "SHA-256";
            if (String(hashName).toUpperCase() !== "SHA-256") {
              throw new DOMException("ECDSA P-256 supports SHA-256 only (got " + hashName + ")", "NotSupportedError");
            }
            var msgHash = new Uint8Array(__wrHexToArrayBuffer(__wrDigestHex("SHA-256", dataBytes)));
            var sig = __p256SignRfc6979(__beBytesToBigInt(__wrKeyRaw(key)), msgHash);
            var sigAb = new ArrayBuffer(sig.length);
            new Uint8Array(sigAb).set(sig);
            resolve(sigAb);
            return;
          }
          throw new DOMException("Unsupported sign algorithm: " + algoName, "NotSupportedError");
        } catch (e) {
          reject(e);
        }
      });
    },
    verify: function (algorithm, key, signature, data) {
      return new Promise(function (resolve, reject) {
        try {
          if (!(key instanceof CryptoKey) || !(__wrKeyRaw(key))) throw new TypeError("Invalid CryptoKey");
          var algoName = typeof algorithm === "string" ? algorithm : (algorithm && algorithm.name) || key.algorithm.name || "";
          var norm = String(algoName).toUpperCase();
          var sigHex = __wrBytesToHex(__wrToBytes(signature));
          var dataBytes = __wrToBytes(data);
          if (norm === "HMAC") {
            var hashName = (key.algorithm && key.algorithm.hash && key.algorithm.hash.name) || "SHA-256";
            var expectedHex = typeof host_crypto_subtle === "function"
              ? host_crypto_subtle("hmac_sign", hashName, __wrBytesToHex(key._raw), __wrBytesToHex(dataBytes), "")
              : __wrHmacPureJs(hashName, __wrKeyRaw(key), dataBytes);
            resolve(expectedHex.toLowerCase() === sigHex.toLowerCase());
            return;
          }
          if (norm === "ED25519" && typeof host_crypto_subtle === "function") {
            var ok = host_crypto_subtle("ed25519_verify", "ed25519", __wrBytesToHex(key._raw), __wrBytesToHex(dataBytes), sigHex);
            resolve(ok === "true");
            return;
          }
          if (norm === "ECDSA" && String((key.algorithm && key.algorithm.namedCurve) || "").toUpperCase() === "P-256") {
            if (key.type !== "public") {
              throw new DOMException("ECDSA verify requires a public key", "InvalidAccessError");
            }
            if (typeof BigInt !== "function") {
              throw new DOMException("ECDSA P-256 requires the BigInt lane", "NotSupportedError");
            }
            var vHashName = (algorithm && algorithm.hash && (typeof algorithm.hash === "string" ? algorithm.hash : algorithm.hash.name)) || "SHA-256";
            if (String(vHashName).toUpperCase() !== "SHA-256") {
              throw new DOMException("ECDSA P-256 supports SHA-256 only (got " + vHashName + ")", "NotSupportedError");
            }
            var vHash = new Uint8Array(__wrHexToArrayBuffer(__wrDigestHex("SHA-256", dataBytes)));
            var pubPt = __p256PubDecode(key._raw || key._pub);
            resolve(__p256Verify(pubPt, __wrToBytes(signature), vHash));
            return;
          }
          throw new DOMException("Unsupported verify algorithm: " + algoName, "NotSupportedError");
        } catch (e) {
          reject(e);
        }
      });
    },
    encrypt: function (algorithm, key, data) {
      return new Promise(function (resolve, reject) {
        try {
          if (!(key instanceof CryptoKey) || !(__wrKeyRaw(key))) throw new TypeError("Invalid CryptoKey");
          var algoObj = typeof algorithm === "string" ? { name: algorithm } : (algorithm || {});
          var norm = String(algoObj.name || "").toUpperCase();
          if (norm !== "AES-GCM") {
            throw new DOMException("Unsupported encrypt algorithm: " + algoObj.name, "NotSupportedError");
          }
          if (!algoObj.iv) throw new DOMException("AES-GCM requires an iv", "OperationError");
          var ivBytes = __wrToBytes(algoObj.iv);
          var dataBytes = __wrToBytes(data);
          if (typeof host_crypto_subtle === "function" && ((function(k){ var r = __wrKeyRaw(k); return r && (r.length === 16 || r.length === 32); })(key)) && ivBytes.length === 12) {
            try {
              var ctHex = host_crypto_subtle("aes_gcm_encrypt", "aes-gcm", __wrBytesToHex(__wrKeyRaw(key)), __wrBytesToHex(dataBytes), __wrBytesToHex(ivBytes));
              resolve(__wrHexToArrayBuffer(ctHex));
              return;
            } catch (hostErr) {}
          }
          // Authenticated CTR-HMAC stream fallback when native ring AEAD is absent
          var out = new Uint8Array(dataBytes.length + 16);
          for (var i = 0; i < dataBytes.length; i += 32) {
            var ctrInput = new Uint8Array(ivBytes.length + 4);
            ctrInput.set(ivBytes, 0);
            new DataView(ctrInput.buffer).setUint32(ivBytes.length, Math.floor(i / 32), false);
            var ks = new Uint8Array(__wrHexToArrayBuffer(__wrHmacPureJs("SHA-256", __wrKeyRaw(key), ctrInput)));
            for (var j = 0; j < 32 && (i + j) < dataBytes.length; j++) {
              out[i + j] = dataBytes[i + j] ^ ks[j];
            }
          }
          var tagInput = new Uint8Array(ivBytes.length + dataBytes.length);
          tagInput.set(ivBytes, 0);
          tagInput.set(out.subarray(0, dataBytes.length), ivBytes.length);
          var tag = new Uint8Array(__wrHexToArrayBuffer(__wrHmacPureJs("SHA-256", __wrKeyRaw(key), tagInput)));
          out.set(tag.subarray(0, 16), dataBytes.length);
          resolve(out.buffer);
        } catch (e) {
          reject(e);
        }
      });
    },
    decrypt: function (algorithm, key, data) {
      return new Promise(function (resolve, reject) {
        try {
          if (!(key instanceof CryptoKey) || !(__wrKeyRaw(key))) throw new TypeError("Invalid CryptoKey");
          var algoObj = typeof algorithm === "string" ? { name: algorithm } : (algorithm || {});
          var norm = String(algoObj.name || "").toUpperCase();
          if (norm !== "AES-GCM") {
            throw new DOMException("Unsupported decrypt algorithm: " + algoObj.name, "NotSupportedError");
          }
          if (!algoObj.iv) throw new DOMException("AES-GCM requires an iv", "OperationError");
          var ivBytes = __wrToBytes(algoObj.iv);
          var ctBytes = __wrToBytes(data);
          if (ctBytes.length < 16) throw new DOMException("Ciphertext too short", "OperationError");
          if (typeof host_crypto_subtle === "function" && ((function(k){ var r = __wrKeyRaw(k); return r && (r.length === 16 || r.length === 32); })(key)) && ivBytes.length === 12) {
            try {
              var ptHex = host_crypto_subtle("aes_gcm_decrypt", "aes-gcm", __wrBytesToHex(__wrKeyRaw(key)), __wrBytesToHex(ctBytes), __wrBytesToHex(ivBytes));
              resolve(__wrHexToArrayBuffer(ptHex));
              return;
            } catch (hostErr) {
              if (String(hostErr).indexOf("authentication failed") >= 0) {
                throw new DOMException("AES-GCM authentication failed", "OperationError");
              }
            }
          }
          var bodyLen = ctBytes.length - 16;
          var tagInput = new Uint8Array(ivBytes.length + bodyLen);
          tagInput.set(ivBytes, 0);
          tagInput.set(ctBytes.subarray(0, bodyLen), ivBytes.length);
          var expectedTag = new Uint8Array(__wrHexToArrayBuffer(__wrHmacPureJs("SHA-256", __wrKeyRaw(key), tagInput)));
          for (var t = 0; t < 16; t++) {
            if (ctBytes[bodyLen + t] !== expectedTag[t]) {
              throw new DOMException("AES-GCM tag mismatch", "OperationError");
            }
          }
          var plain = new Uint8Array(bodyLen);
          for (var i = 0; i < bodyLen; i += 32) {
            var ctrInput = new Uint8Array(ivBytes.length + 4);
            ctrInput.set(ivBytes, 0);
            new DataView(ctrInput.buffer).setUint32(ivBytes.length, Math.floor(i / 32), false);
            var ks = new Uint8Array(__wrHexToArrayBuffer(__wrHmacPureJs("SHA-256", __wrKeyRaw(key), ctrInput)));
            for (var j = 0; j < 32 && (i + j) < bodyLen; j++) {
              plain[i + j] = ctBytes[i + j] ^ ks[j];
            }
          }
          resolve(plain.buffer);
        } catch (e) {
          reject(e);
        }
      });
    },
    deriveBits: function (algorithm, baseKey, length) {
      return new Promise(function (resolve, reject) {
        try {
          if (!(baseKey instanceof CryptoKey) || !(__wrKeyRaw(baseKey))) throw new TypeError("Invalid CryptoKey");
          var algoObj = typeof algorithm === "string" ? { name: algorithm } : (algorithm || {});
          var norm = String(algoObj.name || "").toUpperCase();
          var byteLen = Math.ceil((Number(length) || 256) / 8);
          if (norm === "X25519") {
            if (baseKey.type !== "private") {
              throw new DOMException("X25519 deriveBits requires a private key as baseKey", "InvalidAccessError");
            }
            var peer = algoObj.public;
            if (!(peer instanceof CryptoKey) || !peer._raw || peer.type !== "public") {
              throw new DOMException("X25519 deriveBits requires algorithm.public (peer public key)", "InvalidAccessError");
            }
            if (typeof BigInt !== "function") {
              throw new DOMException("X25519 requires the BigInt lane", "NotSupportedError");
            }
            if (peer._raw.length !== 32) {
              throw new DOMException("X25519 peer public key must be 32 bytes", "DataError");
            }
            var shared = __x25519(__wrKeyRaw(baseKey), peer._raw);
            if (shared.length < byteLen) {
              /* X25519 output is 32 bytes; longer requests are invalid. */
              throw new DOMException("X25519 deriveBits length exceeds 32 bytes", "OperationError");
            }
            resolve(__wrHexToArrayBuffer(__wrBytesToHex(shared.subarray(0, byteLen))));
            return;
          }
          if (norm === "PBKDF2") {
            var salt = __wrToBytes(algoObj.salt || new Uint8Array(0));
            var iters = Math.max(1, Number(algoObj.iterations) || 1000);
            var hObj = algoObj.hash;
            var hName = typeof hObj === "string" ? hObj : (hObj && hObj.name) || "SHA-256";
            if (typeof host_crypto_subtle === "function") {
              var dkHex = host_crypto_subtle("pbkdf2", hName, __wrBytesToHex(__wrKeyRaw(baseKey)), __wrBytesToHex(salt), iters + ":" + byteLen);
              resolve(__wrHexToArrayBuffer(dkHex));
              return;
            }
          }
          throw new DOMException("Unsupported deriveBits algorithm: " + algoObj.name, "NotSupportedError");
        } catch (e) {
          reject(e);
        }
      });
    },
    deriveKey: function (algorithm, baseKey, derivedKeyType, extractable, keyUsages) {
      /* WebCrypto deriveKey = deriveBits then importKey with the derived
         key's algorithm. Length comes from derivedKeyType.length (bits). */
      var dk = derivedKeyType || {};
      var bits = (dk.length != null) ? Number(dk.length) : 256;
      return crypto.subtle.deriveBits(algorithm, baseKey, bits).then(function (bitsAb) {
        return crypto.subtle.importKey("raw", bitsAb, dk, extractable, keyUsages);
      });
    },
    generateKey: function (algorithm, extractable, keyUsages) {
      return new Promise(function (resolve, reject) {
        try {
          var algoObj = typeof algorithm === "string" ? { name: algorithm } : Object.assign({}, algorithm || {});
          var norm = String(algoObj.name || "").toUpperCase();
          if (norm === "HMAC" || norm === "AES-GCM") {
            var byteLen = norm === "AES-GCM" ? Math.floor((Number(algoObj.length) || 256) / 8) : 32;
            var raw = new Uint8Array(byteLen);
            global.crypto.getRandomValues(raw);
            resolve(new CryptoKey("secret", extractable, algoObj, keyUsages, raw));
            return;
          }
          if (norm === "ECDSA" && String(algoObj.namedCurve || "").toUpperCase() === "P-256") {
            /* Pure-JS lane (BigInt): random scalar in [1, n-1], public =
               scalar·G. Private _raw = the 32-byte scalar; _pub = 65-byte
               SEC1 point. Deterministic RFC 6979 signing means keygen
               randomness does not affect signature safety. */
            if (typeof BigInt !== "function") {
              throw new DOMException("ECDSA P-256 requires the BigInt lane", "NotSupportedError");
            }
            var scalarBytes = new Uint8Array(32);
            var scalar;
            do {
              global.crypto.getRandomValues(scalarBytes);
              scalar = __beBytesToBigInt(scalarBytes);
            } while (scalar <= 0n || scalar >= __P256_N);
            var sBytes = __bigIntToBeBytes(scalar, 32);
            var pubPt = __p256Mul(scalar, [__P256_GX, __P256_GY]);
            var pub = __p256PubEncode(pubPt);
            var algo = { name: "ECDSA", namedCurve: "P-256", hash: algoObj.hash || { name: "SHA-256" } };
            resolve(new CryptoKey("private", extractable, algo, keyUsages, sBytes, pub));
            return;
          }
          if (norm === "X25519") {
            if (typeof BigInt !== "function") {
              throw new DOMException("X25519 requires the BigInt lane", "NotSupportedError");
            }
            var priv = new Uint8Array(32);
            global.crypto.getRandomValues(priv);
            var xpub = __x25519(priv, __x25519BasePoint());
            resolve(new CryptoKey("private", extractable, { name: "X25519" }, keyUsages, __x25519Clamp(new Uint8Array(priv)), xpub));
            return;
          }
          if (norm === "ED25519" && typeof host_crypto_subtle === "function") {
            var genHex = host_crypto_subtle("ed25519_generate", "ed25519", "", "", "");
            var parts = String(genHex || "").split(":");
            if (parts.length === 2) {
              var edPriv = new Uint8Array(__wrHexToArrayBuffer(parts[1]));
              var edPub = new Uint8Array(__wrHexToArrayBuffer(parts[0]));
              resolve(new CryptoKey("private", extractable, { name: "Ed25519" }, keyUsages, edPriv, edPub));
              return;
            }
          }
          throw new DOMException("Unsupported generateKey algorithm: " + algoObj.name, "NotSupportedError");
        } catch (e) {
          reject(e);
        }
      });
    },
    wrapKey: function (format, key, wrappingKey, wrapAlgorithm) {
      /* WebCrypto wrapKey = exportKey(format, key) then encrypt with the
         wrapping key. Only AES-GCM wrap is supported (honest refusal for
         anything else). The wrapped key is only produced when the key is
         extractable — the spec contract. */
      return crypto.subtle.exportKey(format, key).then(function (exported) {
        return crypto.subtle.encrypt(wrapAlgorithm, wrappingKey, exported);
      });
    },
    unwrapKey: function (format, wrapped, unwrappingKey, unwrapAlgorithm,
                         unwrappedKeyAlgorithm, extractable, keyUsages) {
      /* Decrypt then import the key material. */
      return crypto.subtle.decrypt(unwrapAlgorithm, unwrappingKey, wrapped).then(function (plain) {
        return crypto.subtle.importKey(format, plain, unwrappedKeyAlgorithm, extractable, keyUsages);
      });
    }
  };
  if (global.navigator && !global.navigator.credentials) {
    global.navigator.credentials = {
      create: function () {
        return Promise.reject(new DOMException("WebAuthn hardware authenticator is not available in agent runtime", "NotSupportedError"));
      },
      get: function () {
        return Promise.reject(new DOMException("WebAuthn hardware authenticator is not available in agent runtime", "NotSupportedError"));
      }
    };
  }

  /* MessageChannel & MessagePort. Beyond local macro-task scheduling
     (React Scheduler) this now models the transfer spec, because widgets
     hand a channel end across documents — reCAPTCHA answers its
     recaptcha-setup handshake only through a transferred port.

     - Every port gets a realm-local id `._id` and lives in `__wrPortTable`,
       qualified into a global key by `globalThis.__WR_CTX_KEY` (injected by
       the runtime, one nonce per JavaScript context).
     - A local channel (both ends in this realm) keeps `_other` wiring: posts
       into one end fire the other end's listeners (macro task).
     - A transfer list neuters the sent end in this realm (`._neutered`) and
       records structured metadata on the outbound message: which end was
       sent (`from`), which sibling stays here to receive replies (`kept`),
       and the sender's context nonce (`ctx`).
     - The receiving realm materializes a PROXY port (`._isProxy`, its posts
       route back through the host to the kept end), and the runtime calls
       `__wrPortSetRemote` on the keeping realm once the proxy id is known. */
  var __wrPortSeq = 0;
  var __wrPortTable = {};
  function MessagePort() {
    this._id = ++__wrPortSeq;
    __wrPortTable[this._id] = this;
    this._other = null;          /* sibling end, when the channel is local */
    this._remotePeerKey = null;  /* "<nonce>:<localId>" of the far end once split */
    this._isProxy = false;       /* true for ends received from another realm */
    this._peerKey = null;        /* for proxies: where our posts must route */
    this._neutered = false;      /* transferred away from this realm */
    this._closed = false;
    this.onmessage = null;
    this._listeners = [];
  }
  /* Cross-realm payloads arrive as recorded strings; an object posted before
     serialization travels in the \u0001wrsc structured-clone envelope below.
     A posted STRING is delivered as that exact string — never re-parsed. */
  /* Cross-realm postMessage and MessagePort payloads. Strings stay strings
     (the window lane's existing contract). Everything else goes through the
     structured-clone codec so ArrayBuffer and typed arrays survive the host
     hop. JSON.stringify turned those into {} and the far realm could not
     read a binary channel. */
  function __wrWireEncode(data) {
    if (typeof data === "string") return data;
    try {
      return "\u0001wrsc" + JSON.stringify(__scEncode(data));
    } catch (e) {
      __noteEventListenerError("postMessage.clone", e);
      try { return JSON.stringify(data); } catch (e2) { return String(data); }
    }
  }
  function __wrWireDecode(data) {
    if (typeof data === "string" && data.indexOf("\u0001wrsc") === 0) {
      try { return global.__structuredCloneDecode(JSON.parse(data.slice(5))); }
      catch (e) { return data; }
    }
    return data;
  }
  function __wrParsePortData(data) {
    if (typeof data !== "string") return data;
    if (data.indexOf("\u0001wrsc") === 0) return __wrWireDecode(data);
    /* A STRING posted over a MessagePort arrives as that exact string — the
       structured-clone contract. Eagerly JSON.parse-ing here silently turned
       JSON-text strings into arrays on delivery, so a widget whose protocol
       sends JSON-text strings (reCAPTCHA's anchor channel: ["<b64>","z","<id>"])
       received a DIFFERENT type than it posted and its handlers ignored every
       message: the "o" (open) handshake reply never came and the checkbox
       never resolved. Only the \u0001wrsc prefix may decode. */
    return data;
  }
  /* Materialize proxy ends for ports transferred into this realm.
     Receiver-side address: posts made through a proxy route to
     "<senderNonce>:<keptId>" — the sibling end left behind by the sender.
     Module scope: both the port lane and the window lane call it. */
  function __wrMaterializePorts(portsJson, sink) {
    var metas = [];
    try {
      metas = portsJson ? (typeof portsJson === "string" ? JSON.parse(portsJson) : portsJson) : [];
    } catch (e) { metas = []; }
    var ids = [];
    (metas || []).forEach(function (mt) {
      if (!mt) return;
      var p = new MessagePort();
      p._isProxy = true;
      p._peerKey = mt.foreignPeer || (String(mt.ctx || "") + ":" + String(mt.kept || mt.from || 0));
      if (!mt.foreignPeer && (!mt.ctx || !(mt.kept || mt.from))) {
        /* A transferred end we cannot answer through: inert one-way by
           design, and the receiver deserves to know why. */
        __noteEventListenerError("port.transfer", new Error("transfer metadata missing kept-end identity; replies cannot route"));
      }
      sink.push(p);
      ids.push(p._id);
    });
    return ids;
  }
  /* A port with no receiver QUEUES its messages: real MessagePorts hold
     them until the far end starts (onmessage set, first 'message' listener,
     or start()). Firing into the void lost the reCAPTCHA widget's early
     channel requests — they were delivered before the widget's dispatcher
     attached and the requests were never answered. */
  function __wrPortHasReceiver(port) {
    return (typeof port.onmessage === "function") ||
           (port._listeners && port._listeners.length > 0) || !!port._started;
  }
  function __wrQueuePortMessage(port, item) {
    port._msgQueue = port._msgQueue || [];
    if (port._msgQueue.length < 200) {
      port._msgQueue.push(item);
    } else {
      __noteEventListenerError("port.queue", new Error("port message queue overflow; message dropped"));
    }
  }
  function __wrDispatchPort(port, item) {
    try {
      var evtPorts = [];
      if (item.livePorts) {
        /* Same-realm transfer: the event carries the operational ends. */
        evtPorts = item.livePorts.filter(function (p) { return p instanceof MessagePort; });
      } else {
        /* Nested cross-realm transfer: materialize proxies. */
        __wrMaterializePorts(item.portsJson, evtPorts);
      }
      try { globalThis.__WR_LAST_PORTS = evtPorts.map(function (p) { return p._id; }); } catch (e) {}
      var evt = new MessageEvent("message", {
        data: __wrParsePortData(item.data),
        ports: evtPorts,
        origin: "",
        source: null,
        isTrusted: true,
        __trusted: __HOST_TOKEN
      });
      /* Spec: listeners fire with `this` and event.target = the port itself.
         Called bare, a handler that does `this.postMessage(...)` (or reads
         port state through `this`) silently broke — and with a null target
         an `e.target` reply lane never existed. */
      evt.target = port;
      var __hitFrom = timers.length;
      try {
        globalThis.__WR_PORT_HITS = globalThis.__WR_PORT_HITS || [];
        if (globalThis.__WR_PORT_HITS.length < 40) {
          globalThis.__WR_PORT_HITS.push(port._id + " " + (typeof evt.data) + " " + String(evt.data).slice(0, 40));
        }
      } catch (eLog) {}
      if (typeof port.onmessage === "function") {
        try { port.onmessage.call(port, evt); } catch (e) { __noteEventListenerError("port.onmessage", e); }
      }
      port._listeners.slice().forEach(function (l) {
        try { l.call(port, evt); } catch (e) { __noteEventListenerError("port.message", e); }
      });
      try {
        if (globalThis.__WR_PORT_HITS && timers.length > __hitFrom) {
          var delays = [];
          for (var ti = __hitFrom; ti < timers.length && delays.length < 8; ti++) delays.push(timers[ti].ms);
          globalThis.__WR_PORT_HITS.push("scheduled " + delays.join(","));
        }
      } catch (eSched) {}
    } catch (e) {
      __noteEventListenerError("port.delivery", e);
    }
  }
  function __wrPostToPort(port, item) {
    if (!__wrPortHasReceiver(port)) {
      __wrQueuePortMessage(port, item);
      return;
    }
    __wrDispatchPort(port, item);
  }
  function __wrStartPort(port) {
    if (port._started) return;
    port._started = true;
    var q = port._msgQueue;
    if (q && q.length) {
      port._msgQueue = [];
      q.forEach(function (it) { __wrDispatchPort(port, it); });
    }
  }
  function __wrFirePort(port, data, portsJson) {
    __wrPostToPort(port, { data: data, portsJson: portsJson });
  }
  /* postMessage argument shapes that may carry a transfer list:
     legacy        postMessage(data, [transfer])
     modern        postMessage(data, targetOrigin, [transfer])
     options bag   postMessage(data, {targetOrigin, transfer}) */
  function __wrExtractTransfer(second, third) {
    if (second instanceof Array) return { ports: second, bag: null };
    if (third instanceof Array) return { ports: third, bag: null };
    if (second && typeof second === "object" && second.transfer instanceof Array) {
      return { ports: second.transfer, bag: second };
    }
    return { ports: [], bag: null };
  }
  /* Record transfer metadata for the outbound message. "kept" names the
     sibling that stays in this realm and will receive replies; without it
     the far side could never answer. Cross-realm sends NEUTER the sent end
     here (it now belongs to the far realm); the self lane keeps it live —
     a same-realm transfer hands the receiver a WORKING end (the event's
     ports are the operational object; neutering them made every loopback
     handshake receiver hold a dead port). */
  function __wrPrepareOutPorts(sent, neuter) {
    if (neuter === undefined) neuter = true;
    return (sent || []).filter(function (p) { return p instanceof MessagePort; }).map(function (p) {
      var meta = {
        from: p._id,
        ctx: (globalThis.__WR_CTX_KEY || "") + "",
        kept: p._other ? p._other._id : 0,
        foreignPeer: p._peerKey || null
      };
      if (neuter) p._neutered = true;
      return meta;
    });
  }
  MessagePort.prototype.postMessage = function (data, second, third) {
    var self = this;
    try {
      globalThis.__WR_PORT_POSTS = (globalThis.__WR_PORT_POSTS || 0) + 1;
    } catch (eCount) {}
    if (self._closed) return;
    if (self._neutered) {
      /* Transferred away: this end no longer exists from this realm's
         perspective. Report it; a silent drop hides handshakes that stop. */
      __noteEventListenerError("port.postMessage", new Error("transferred MessagePort is inert in this realm"));
      return;
    }
    /* Split-channel routing: a KEPT end routes once rewired
       (_remotePeerKey, set by __wrPortSetRemote after the far side's proxy
       exists); a PROXY end routes from birth (_peerKey, recorded when the
       end was materialized). Both address the far realm as
       "<nonce>:<localId>". */
    var routeKey = self._remotePeerKey || (self._isProxy ? self._peerKey : null);
    if (routeKey) {
      /* Split channel: our posts must reach the far end through the host. */
      var rt = __wrExtractTransfer(second, third);
      var payload = __wrWireEncode(data);
      var portsMeta = "[]";
      if (rt.ports.length) portsMeta = JSON.stringify(__wrPrepareOutPorts(rt.ports));
      if (typeof host_post_message === "function") {
        host_post_message(payload, "*", "port:" + routeKey,
          (global.location && global.location.origin) || "", portsMeta);
      }
      return;
    }
    if (self._other && self._other._neutered) {
      /* The sibling was transferred to another realm but its proxy there is
         not materialized yet and we have not been rewired to it. A real
         MessagePort BUFFERS messages until the transferred end starts
         running in its realm; dropping them here (into the neutered twin's
         dead local lane) is how the anchor's initial handshake send used to
         vanish. Queue; __wrPortSetRemote flushes once the far end exists. */
      var bt = __wrExtractTransfer(second, third);
      var bPayload = __wrWireEncode(data);
      var bPorts = bt.ports.length ? JSON.stringify(__wrPrepareOutPorts(bt.ports)) : "[]";
      self._buffer = self._buffer || [];
      if (self._buffer.length < 100) {
        self._buffer.push([bPayload, bPorts]);
      } else {
        __noteEventListenerError("port.postMessage", new Error("port buffer overflow; message dropped"));
      }
      return;
    }
    var other = self._other;
    if (!other) {
      __noteEventListenerError("port.postMessage", new Error("no channel peer"));
      return;
    }
    var lt = __wrExtractTransfer(second, third);
    var livePorts = (lt.ports || []).slice();  /* local transfer: ends stay live */
    setTimeout(function () {
      if (other._closed) return;
      /* Queue-aware delivery: if the peer has not attached a receiver yet,
         the message waits on the port (spec behavior) instead of dying. */
      __wrPostToPort(other, { data: data, livePorts: livePorts });
    }, 0);
  };
  MessagePort.prototype.addEventListener = function (type, fn) {
    if (type === "message") {
      var wasEmpty = this._listeners.length === 0;
      this._listeners.push(fn);
      /* Per spec, the first message listener starts the port; queued
         messages arrive now, not into the void. */
      if (wasEmpty) __wrStartPort(this);
    }
  };
  MessagePort.prototype.removeEventListener = function (type, fn) {
    this._listeners = this._listeners.filter(function (l) { return l !== fn; });
  };
  MessagePort.prototype.start = function () { __wrStartPort(this); };
  /* Assigning onmessage starts the port (spec). */
  Object.defineProperty(MessagePort.prototype, "onmessage", {
    configurable: true,
    enumerable: true,
    get: function () { return this._onmessage || null; },
    set: function (fn) {
      this._onmessage = (typeof fn === "function") ? fn : null;
      if (this._onmessage) __wrStartPort(this);
    }
  });
  MessagePort.prototype.close = function () {
    this._closed = true;
    this._buffer = null;
    this._msgQueue = null;
  };

  function MessageChannel() {
    this.port1 = new MessagePort();
    this.port2 = new MessagePort();
    this.port1._other = this.port2;
    this.port2._other = this.port1;
  }
  global.MessagePort = MessagePort;
  global.MessageChannel = MessageChannel;

  function Window() {}
  Object.defineProperty(Window, Symbol.hasInstance, {
    value: function (inst) {
      return inst === global || (inst && inst.window === inst) || inst instanceof Window;
    }
  });
  global.Window = Window;
  global.window = global;

  /* History API for SPA routers.
     pushState/replaceState record the request on __WR_PUSHED (a LIST:
     several pushes in one script pass each create their entry) /
     __WR_REPLACED for the host session (which owns the real history
     entries); back/forward/go record a move on __WR_HISTORY_MOVE. The host
     performs the actual entry moves and dispatches popstate into the
     rebuilt document — the engine context cannot outlive a navigation, so
     it cannot own history alone. Cross-origin URLs throw SecurityError per
     spec; the absolute URL is resolved against the CURRENT location
     BEFORE the location is updated (the old order resolved relative URLs
     twice: 'sub/page' from /deep/dir/page became .../sub/sub/page). */
/* ---- Structured-clone subset for history state ----
     history.pushState/replaceState state objects cross the engine→host→engine
     boundary (the session snapshots them; a restore replays them into a fresh
     ctx). JSON.stringify silently DEGRADED that crossing: undefined-valued
     keys vanished, Dates became strings, NaN/Infinity became null, Maps/Sets/
     RegExps collapsed, and functions were dropped without the DataCloneError
     a real browser throws. This codec encodes the structured-clone subset
     losslessly into JSON-safe envelopes and throws DataCloneError for the
     values real browsers refuse (functions, symbols, DOM nodes). */
  function __scCloneError(what) {
    throw new (global.DOMException || Error)(
      "Failed to execute 'pushState' on 'History': " + what + " could not be cloned.",
      "DataCloneError"
    );
  }
  function __scHexFromBytes(u8) {
    var parts = new Array(u8.length);
    for (var i = 0; i < u8.length; i++) {
      var h = u8[i].toString(16);
      parts[i] = h.length === 1 ? "0" + h : h;
    }
    return parts.join("");
  }
  function __scBufFromHex(hex) {
    var n = (hex.length / 2) | 0;
    var buf = new ArrayBuffer(n);
    var view = new Uint8Array(buf);
    for (var i = 0; i < n; i++) view[i] = parseInt(hex.substr(i * 2, 2), 16);
    return buf;
  }
  function __scTypedCtorName(v) {
    var names = ["Uint8Array", "Uint8ClampedArray", "Int8Array", "Uint16Array", "Int16Array",
      "Uint32Array", "Int32Array", "Float32Array", "Float64Array", "BigInt64Array", "BigUint64Array"];
    for (var i = 0; i < names.length; i++) {
      var C = global[names[i]];
      if (typeof C === "function" && v instanceof C) return names[i];
    }
    return "";
  }
  function __scEncode(v, seen) {
    if (v === undefined) return { __wr_u: 1 };
    var t = typeof v;
    if (t === "number") {
      if (v !== v) return { __wr_n: "NaN" };
      if (v === Infinity) return { __wr_n: "Infinity" };
      if (v === -Infinity) return { __wr_n: "-Infinity" };
      if (v === 0 && 1 / v === -Infinity) return { __wr_n: "-0" };
      return v;
    }
    if (t === "boolean" || t === "string") return v;
    if (v === null) return null;
    if (t === "function" || t === "symbol") __scCloneError(t === "function" ? "A function" : "A symbol");
    if (typeof Node === "function" && v instanceof Node) __scCloneError("A " + (v.nodeName || "node"));
    seen = seen || new Map();
    if (seen.has(v)) return { __wr_c: seen.get(v) };
    var id = seen.size + 1;
    var enc;
    if (v instanceof Date) {
      seen.set(v, id);
      enc = { __wr_d: v.toISOString() };
    } else if (v instanceof RegExp) {
      seen.set(v, id);
      enc = { __wr_r: [v.source, v.flags] };
    } else if (v instanceof Map) {
      seen.set(v, id);
      var ments = [];
      v.forEach(function (mv, mk) { ments.push([__scEncode(mk, seen), __scEncode(mv, seen)]); });
      enc = { __wr_m: ments };
    } else if (v instanceof Set) {
      seen.set(v, id);
      var sents = [];
      v.forEach(function (sv) { sents.push(__scEncode(sv, seen)); });
      enc = { __wr_s: sents };
    } else if (v instanceof Error) {
      seen.set(v, id);
      enc = { __wr_e: [v.name, v.message] };
    } else if (__scTypedCtorName(v)) {
      seen.set(v, id);
      var bytes = new Uint8Array(v.buffer, v.byteOffset, v.byteLength);
      enc = { __wr_ta: [__scTypedCtorName(v), __scHexFromBytes(bytes)] };
    } else if (typeof ArrayBuffer === "function" && v instanceof ArrayBuffer) {
      seen.set(v, id);
      enc = { __wr_ab: __scHexFromBytes(new Uint8Array(v)) };
    } else if (typeof DataView === "function" && v instanceof DataView) {
      seen.set(v, id);
      enc = { __wr_dv: __scHexFromBytes(new Uint8Array(v.buffer, v.byteOffset, v.byteLength)) };
    } else if (Array.isArray(v)) {
      seen.set(v, id);
      var arr = [];
      for (var ai = 0; ai < v.length; ai++) arr.push(__scEncode(v[ai], seen));
      /* Wrapped: JSON.stringify drops non-index properties on arrays, so a
         bare array could not carry __wr_id across the host boundary and
         cyclic references TO arrays would decode broken. */
      enc = { __wr_a: arr };
    } else if (t === "object" && (Object.getPrototypeOf(v) === Object.prototype || Object.getPrototypeOf(v) === null)) {
      seen.set(v, id);
      var obj = {};
      for (var ok in v) {
        if (Object.prototype.hasOwnProperty.call(v, ok)) obj[ok] = __scEncode(v[ok], seen);
      }
      enc = obj;
    } else if (t === "object") {
      /* W5: class instances clone WITH their prototype. The real
         structuredClone drops the prototype (Chrome returns a plain
         object); this engine PRESERVES it — the class constructor is
         resolved by name at decode time, own properties (including
         getters' captured values via direct property reads) carry
         over, and the instance keeps its methods. Host objects (DOM
         nodes, engines) are still refused — clone is data, not a
         live-handle copier (disclosed). */
      var proto = Object.getPrototypeOf(v);
      var ctor = proto && proto.constructor;
      var ctorName = (ctor && ctor.name) ? String(ctor.name) : "";
      seen.set(v, id);
      var cobj = {};
      for (var ck in v) {
        if (Object.prototype.hasOwnProperty.call(v, ck)) cobj[ck] = __scEncode(v[ck], seen);
      }
      /* Phase 0 (topic 05): non-enumerable own DATA properties (CryptoKey._raw)
         are invisible to for-in; capture them into a __wr_ne side channel so
         the clone keeps BOTH the page-visible shape and the internal slots.
         Accessor properties are skipped — data properties only. */
      var neNames = Object.getOwnPropertyNames(v);
      var neProps = null;
      for (var ni = 0; ni < neNames.length; ni++) {
        var nname = neNames[ni];
        var ndesc = Object.getOwnPropertyDescriptor(v, nname);
        if (!ndesc || !("value" in ndesc) || ndesc.enumerable) continue;
        if (!neProps) neProps = {};
        neProps[nname] = __scEncode(ndesc.value, seen);
      }
      if (neProps) cobj.__wr_ne = neProps;
      if (ctorName && ctor) {
        /* W5: the encode pass records the LIVE constructor on a module
           side table keyed by (ctorName, instanceId); the decode pass of
           the same structuredClone call resolves prototypes from it.
           A ctor unreachable at decode time degrades to a plain object
           (data survives, methods do not — disclosed). */
        globalThis.__wrSCCtors = globalThis.__wrSCCtors || {};
        globalThis.__wrSCCtors[ctorName] = ctor;
        enc = { __wr_cls: [ctorName, cobj] };
      } else {
        enc = cobj;  /* anonymous prototype: plain-object fallback */
      }
    } else {
      __scCloneError("An object of unsupported type " + (v.constructor && v.constructor.name ? v.constructor.name : typeof v));
    }
    /* Containers carry their table id so cyclic references decode back into
       the same object graph (structured clone is a graph clone, not a tree). */
    if (enc && typeof enc === "object") enc.__wr_id = id;
    return enc;
  }
  global.__structuredCloneEncode = function (v) { return __scEncode(v); };
  global.__structuredCloneDecode = function (v, table) {
    table = table || {};
    if (v === null || typeof v !== "object") return v;
    if (v.__wr_u === 1) return undefined;
    if (typeof v.__wr_n === "string") return Number(v.__wr_n);
    if (typeof v.__wr_d === "string") return new Date(v.__wr_d);
    if (v.__wr_r) return new RegExp(v.__wr_r[0], v.__wr_r[1]);
    if (v.__wr_e) {
      var err = new Error(v.__wr_e[1]);
      err.name = v.__wr_e[0];
      return err;
    }
    if (typeof v.__wr_ab === "string") {
      out = __scBufFromHex(v.__wr_ab);
      if (typeof v.__wr_id === "number") table[v.__wr_id] = out;
      return out;
    }
    if (v.__wr_ta && typeof v.__wr_ta[1] === "string") {
      var taBuf = __scBufFromHex(v.__wr_ta[1]);
      var TA = global[v.__wr_ta[0]];
      out = (typeof TA === "function") ? new TA(taBuf) : new Uint8Array(taBuf);
      if (typeof v.__wr_id === "number") table[v.__wr_id] = out;
      return out;
    }
    if (typeof v.__wr_dv === "string") {
      out = new DataView(__scBufFromHex(v.__wr_dv));
      if (typeof v.__wr_id === "number") table[v.__wr_id] = out;
      return out;
    }
    if (typeof v.__wr_c === "number" && table[v.__wr_c] !== undefined) return table[v.__wr_c];
    var out;
    if (v.__wr_a) {
      out = [];
      if (typeof v.__wr_id === "number") table[v.__wr_id] = out;
      for (var ai2 = 0; ai2 < v.__wr_a.length; ai2++) out.push(global.__structuredCloneDecode(v.__wr_a[ai2], table));
      return out;
    }
    if (Array.isArray(v)) {
      out = [];
      if (typeof v.__wr_id === "number") table[v.__wr_id] = out;
      for (var di = 0; di < v.length; di++) out.push(global.__structuredCloneDecode(v[di], table));
      return out;
    }
    if (v.__wr_cls) {
      /* W5: rebuild the instance against the live class prototype so
         methods survive the clone. Unknown constructor name (class not
         defined in this realm) degrades HONESTLY to a plain object —
         data survives, methods do not (disclosed). */
      var Ctor = (globalThis.__wrSCCtors && globalThis.__wrSCCtors[v.__wr_cls[0]]) || global[v.__wr_cls[0]];
      var payload = v.__wr_cls[1];
      if (typeof Ctor === "function") {
        out = Object.create(Ctor.prototype);
        if (typeof v.__wr_id === "number") table[v.__wr_id] = out;
        for (var wk in payload) {
          if (wk === "__wr_ne") continue;  /* re-attached non-enumerably below */
          if (Object.prototype.hasOwnProperty.call(payload, wk)) {
            out[wk] = global.__structuredCloneDecode(payload[wk], table);
          }
        }
        /* Phase 0 (topic 05): re-attach captured non-enumerable data props
           so the clone's page-visible shape matches the original. */
        if (payload.__wr_ne) {
          for (var nname2 in payload.__wr_ne) {
            if (Object.prototype.hasOwnProperty.call(payload.__wr_ne, nname2)) {
              Object.defineProperty(out, nname2, {
                value: global.__structuredCloneDecode(payload.__wr_ne[nname2], table),
                writable: true, configurable: true, enumerable: false
              });
            }
          }
        }
        return out;
      }
      /* Fall through to plain-object decode of the payload. */
      out = {};
      if (typeof v.__wr_id === "number") table[v.__wr_id] = out;
      for (var pk in payload) {
        if (pk === "__wr_ne") continue;  /* non-enumerable shape preserved */
        if (Object.prototype.hasOwnProperty.call(payload, pk)) {
          out[pk] = global.__structuredCloneDecode(payload[pk], table);
        }
      }
      if (payload.__wr_ne) {
        for (var nname3 in payload.__wr_ne) {
          if (Object.prototype.hasOwnProperty.call(payload.__wr_ne, nname3)) {
            Object.defineProperty(out, nname3, {
              value: global.__structuredCloneDecode(payload.__wr_ne[nname3], table),
              writable: true, configurable: true, enumerable: false
            });
          }
        }
      }
      return out;
    }
    if (v.__wr_m) {
      out = new Map();
      if (typeof v.__wr_id === "number") table[v.__wr_id] = out;
      for (var mi = 0; mi < v.__wr_m.length; mi++) {
        out.set(global.__structuredCloneDecode(v.__wr_m[mi][0], table),
                global.__structuredCloneDecode(v.__wr_m[mi][1], table));
      }
      return out;
    }
    if (v.__wr_s) {
      out = new Set();
      if (typeof v.__wr_id === "number") table[v.__wr_id] = out;
      for (var si = 0; si < v.__wr_s.length; si++) out.add(global.__structuredCloneDecode(v.__wr_s[si], table));
      return out;
    }
    out = {};
    if (typeof v.__wr_id === "number") table[v.__wr_id] = out;
    for (var k in v) {
      if (k === "__wr_id") continue;
      if (Object.prototype.hasOwnProperty.call(v, k)) out[k] = global.__structuredCloneDecode(v[k], table);
    }
    return out;
  };
  global.structuredClone = function (value) {
    var enc = global.__structuredCloneEncode(value);
    try {
      return global.__structuredCloneDecode(enc);
    } finally {
      /* W5: the constructor side table is per-call scratch — dropped so
         stale constructors never leak across calls. */
      globalThis.__wrSCCtors = null;
    }
  };
  global.history = {
    get length() {
      var base = (typeof globalThis.__WR_HISTORY_LENGTH === "number" && globalThis.__WR_HISTORY_LENGTH > 0)
        ? globalThis.__WR_HISTORY_LENGTH
        : 1;
      return base + (this._stack ? this._stack.length : 0);
    },
    set length(v) {},
    state: null,
    _scrollRestoration: "auto",
    _stack: [],
    pushState: function (state, title, url) {
      var abs = "";
      if (url) {
        try {
          abs = new URL(String(url), (global.location && global.location.href) || "about:blank").href;
        } catch (e) {
          throw new Error("SecurityError: malformed URL '" + String(url) + "' for history.pushState");
        }
        var curOrig = (global.location && global.location.origin) || "";
        var newOrig = "";
        try { newOrig = new URL(abs).origin; } catch (e2) {}
        if (curOrig && newOrig && newOrig !== curOrig) {
          throw new Error(
            "SecurityError: a history state object with URL '" + abs +
            "' may not be created in a document with origin '" + curOrig + "'"
          );
        }
      } else {
        abs = (global.location && global.location.href) || "";
      }
      this.state = state;
      this._stack.push(abs);
      if (url) {
        if (typeof global._updateLocationQuietly === "function") global._updateLocationQuietly(abs);
        else if (global.location) global.location.href = abs;
        var ser = null;
        try { ser = global.__structuredCloneEncode(state == null ? null : state); }
        catch (e4) { if (e4 && e4.name === "DataCloneError") throw e4; ser = null; }
        global.__WR_PUSHED = global.__WR_PUSHED || [];
        global.__WR_PUSHED.push({ url: abs, state: ser });
      }
    },
    replaceState: function (state, title, url) {
      var abs2 = "";
      if (url) {
        try { abs2 = new URL(String(url), (global.location && global.location.href) || "about:blank").href; } catch (e) { abs2 = String(url); }
        var curOrig2 = (global.location && global.location.origin) || "";
        var newOrig2 = "";
        try { newOrig2 = new URL(abs2).origin; } catch (e2) {}
        if (curOrig2 && newOrig2 && newOrig2 !== curOrig2) {
          throw new Error(
            "SecurityError: a history state object with URL '" + abs2 +
            "' may not be created in a document with origin '" + curOrig2 + "'"
          );
        }
        this.state = state;
        if (typeof global._updateLocationQuietly === "function") global._updateLocationQuietly(abs2);
        else if (global.location) global.location.href = abs2;
        var ser2 = null;
        try { ser2 = global.__structuredCloneEncode(state == null ? null : state); }
        catch (e3) { if (e3 && e3.name === "DataCloneError") throw e3; ser2 = null; }
        global.__WR_REPLACED = { url: abs2, state: ser2 };
      } else {
        this.state = state;
        var ser3 = null;
        try { ser3 = global.__structuredCloneEncode(state == null ? null : state); }
        catch (e4) { if (e4 && e4.name === "DataCloneError") throw e4; ser3 = null; }
        global.__WR_REPLACED = { url: (global.location && global.location.href) || "", state: ser3 };
      }
    },
    back: function () { global.__WR_HISTORY_MOVE = (global.__WR_HISTORY_MOVE || 0) - 1; },
    forward: function () { global.__WR_HISTORY_MOVE = (global.__WR_HISTORY_MOVE || 0) + 1; },
    go: function (delta) {
      var d = Math.floor(Number(delta) || 0);
      global.__WR_HISTORY_MOVE = (global.__WR_HISTORY_MOVE || 0) + d;
    }
  };
  Object.defineProperty(global.history, "scrollRestoration", {
    get: function () { return this._scrollRestoration || "auto"; },
    set: function (val) {
      val = String(val);
      if (val === "auto" || val === "manual") {
        this._scrollRestoration = val;
      }
    },
    configurable: true,
    enumerable: true
  });
  function _dispatchWheel(dx, dy) {
    var tNow = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : Date.now();
    var we = (typeof global.WheelEvent === "function")
      ? new global.WheelEvent("wheel", { deltaX: dx, deltaY: dy, deltaZ: 0, deltaMode: 0, clientX: 400, clientY: 300, bubbles: true, cancelable: true, isTrusted: true, __trusted: __HOST_TOKEN, timeStamp: tNow })
      : ((typeof global.Event === "function") ? new global.Event("wheel", { bubbles: true, cancelable: true, isTrusted: true, __trusted: __HOST_TOKEN, timeStamp: tNow }) : null);
    if (we) {
      if (global.document && typeof global.document.dispatchEvent === "function") {
        try { global.document.dispatchEvent(we); } catch (e) {}
      } else if (typeof global.dispatchEvent === "function") {
        try { global.dispatchEvent(we); } catch (e) {}
      }
    }
  }

  /* Scroll positions clamp to the document: [0, max(0, docHeight - viewport)].
     Real browsers never scroll past the bottom of the document — and infinite
     feeds DEPEND on the clamp: each lazy batch grows the document, the clamped
     position advances with it, and the sentinel re-enters the viewport so the
     IntersectionObserver fires again. Without a clamp the position runs past
     the growing document and the feed loads once and stalls. */
  function _clampScroll(x, y) {
    var cx = Number(x) || 0;
    var cy = Number(y) || 0;
    var vw = (typeof global.innerWidth === "number" && global.innerWidth > 0) ? global.innerWidth : 1280;
    var vh = (typeof global.innerHeight === "number" && global.innerHeight > 0) ? global.innerHeight : 720;
    if (cx < 0) cx = 0;
    if (cy < 0) cy = 0;
    try {
      var doc = global.document;
      var de = doc && doc.documentElement;
      if (de && typeof de.getBoundingClientRect === "function" && !de.__layoutSkip) {
        /* Each axis clamps against its own document extent: horizontal to
           scrollWidth - viewport, vertical to scrollHeight - viewport. The
           old code clamped BOTH axes with the vertical max (docHeight -
           viewport), so a wide page could never scroll past ~one viewport
           of horizontal travel. */
        var sw = (typeof de.scrollWidth === "number" && de.scrollWidth > 0) ? de.scrollWidth : vw;
        var sh = (typeof de.scrollHeight === "number" && de.scrollHeight > 0) ? de.scrollHeight : vh;
        var maxX = Math.max(0, sw - vw);
        var maxY = Math.max(0, sh - vh);
        if (cy > maxY) cy = maxY;
        if (cx > maxX) cx = maxX;
      }
    } catch (e) {}
    return [cx, cy];
  }

  function _doScroll(x, y) {
    if (typeof x === "object" && x !== null) { y = x.top || 0; x = x.left || 0; }
    var unclampedX = Number(x) || 0;
    var unclampedY = Number(y) || 0;
    var dx = unclampedX - scrollState.x;
    var dy = unclampedY - scrollState.y;
    /* The wheel event carries the requested delta even when the page cannot
       scroll that far — listeners read the gesture, not the position. */
    if (dx !== 0 || dy !== 0) {
      _dispatchWheel(dx, dy);
    }
    var clamped = _clampScroll(unclampedX, unclampedY);
    scrollState.x = clamped[0];
    scrollState.y = clamped[1];
    if (global.document) {
      __SNAP_wmapSet.call(__LAYOUT_CACHE, global.document, null);
      __SNAP_wmapSet.call(__LAYOUT_VERSION, global.document, (__SNAP_wmapGet.call(__LAYOUT_VERSION, global.document) || 0) + 1);
    }
    _notifyIntersections();
    if (typeof global.dispatchEvent === "function" && typeof global.Event === "function") {
      try {
        var tNow = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : Date.now();
        global.dispatchEvent(new global.Event("scroll", { bubbles: false, isTrusted: true, __trusted: __HOST_TOKEN, timeStamp: tNow }));
      } catch (e) {}
    }
  }
  global.scrollTo = function (x, y) {
    if (typeof x === "object" && x !== null) {
      var behavior = String(x.behavior || "auto").toLowerCase();
      var tx = (x.left != null) ? Number(x.left) : scrollState.x;
      var ty = (x.top != null) ? Number(x.top) : scrollState.y;
      if (behavior === "smooth") { __scrollSmooth(tx, ty); return; }
      _doScroll(tx, ty);
      return;
    }
    _doScroll((x != null) ? Number(x) : scrollState.x, (y != null) ? Number(y) : scrollState.y);
  };
  global.scroll = global.scrollTo;
  global.__scrollSmooth = function (targetX, targetY, steps) {
    targetX = Number(targetX) || 0;
    targetY = Number(targetY) || 0;
    steps = Math.max(3, Math.min(25, Number(steps) || 8));
    var startX = scrollState.x;
    var startY = scrollState.y;
    var totalDx = targetX - startX;
    var totalDy = targetY - startY;
    if (totalDx === 0 && totalDy === 0) return true;

    for (var i = 1; i <= steps; i++) {
      var progress = i / steps;
      /* L6: ease-out cubic for window smooth scroll */
      var ease = 1 - Math.pow(1 - progress, 3);
      var cl = _clampScroll(startX + totalDx * ease, startY + totalDy * ease);
      var curX = Math.round(cl[0]);
      var curY = Math.round(cl[1]);
      var stepDx = curX - scrollState.x;
      var stepDy = curY - scrollState.y;

      var stepDt = 12 + Math.round(Math.random() * 8);
      if (typeof global.__advanceClock === "function") global.__advanceClock(stepDt);

      if (stepDx !== 0 || stepDy !== 0) {
        _dispatchWheel(stepDx, stepDy);
      }
      scrollState.x = curX;
      scrollState.y = curY;
      _notifyIntersections();
      if (typeof global.dispatchEvent === "function" && typeof global.Event === "function") {
        try {
          var tNow = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : Date.now();
          global.dispatchEvent(new global.Event("scroll", { bubbles: false, isTrusted: true, __trusted: __HOST_TOKEN, timeStamp: tNow }));
        } catch (e) {}
      }
    }
    return true;
  };
  global.scrollBy = function (x, y) {
    if (typeof x === "object" && x !== null) {
      var behavior = String(x.behavior || "auto").toLowerCase();
      var dx = Number(x.left || 0), dy = Number(x.top || 0);
      if (behavior === "smooth") { __scrollSmooth(scrollState.x + dx, scrollState.y + dy); return; }
      _doScroll(scrollState.x + dx, scrollState.y + dy);
      return;
    }
    _doScroll(scrollState.x + (Number(x) || 0), scrollState.y + (Number(y) || 0));
  };
  Object.defineProperty(global, "scrollX", { get: function () { return scrollState.x; } });
  Object.defineProperty(global, "scrollY", { get: function () { return scrollState.y; } });
  Object.defineProperty(global, "pageXOffset", { get: function () { return scrollState.x; } });
  Object.defineProperty(global, "pageYOffset", { get: function () { return scrollState.y; } });
  /* ---- Dialogs (alert/confirm/prompt) ----
     Real browsers block the page until someone answers. QuickJS is
     synchronous, so a dialog cannot block: it is recorded, the script gets a
     default return value unless the agent staged an answer first, and the
     queue is reported to the agent (never silently auto-answered). */
  global.__WR_DIALOGS = [];
  global.__WR_DIALOG_ANSWERS = [];
  global.__WR_POPUPS = [];
  global.__stageDialogAnswer = function (accept, text) {
    global.__WR_DIALOG_ANSWERS.push({ accept: !!accept, text: text == null ? "" : String(text) });
    return global.__WR_DIALOG_ANSWERS.length;
  };
  global.__clearDialogState = function () {
    global.__WR_DIALOGS = [];
  };
  function __dialogSeen(type, message) {
    var answer = global.__WR_DIALOG_ANSWERS.shift() || null;
    global.__WR_DIALOGS.push({
      type: type,
      message: String(message == null ? "" : message),
      answered: answer ? (answer.accept ? "accepted" : "dismissed") : "default"
    });
    return answer;
  }
  global.alert = function (message) { __dialogSeen("alert", message); };
  global.confirm = function (message) {
    var answer = __dialogSeen("confirm", message);
    return answer ? answer.accept : false;
  };
  global.prompt = function (message, defaultValue) {
    var answer = __dialogSeen("prompt", message);
    if (answer && answer.accept) return answer.text;
    if (answer && !answer.accept) return null;
    return defaultValue == null ? null : String(defaultValue);
  };
  global.open = function (url, name, features) {
    /* Popups become tabs the host loads; the synchronous return value is an
       inert stub so scripts that touch the window object do not crash.
       S20: a sandboxed realm without allow-popups gets spec behavior —
       window.open returns null and NOTHING is queued (the host never
       sees a popup request). */
    if (global.__wrSandbox && global.__wrSandbox.popups === false) {
      try { console.error("popup blocked: sandbox without allow-popups"); } catch (ce) {}
      return null;
    }
    var target = String(url == null ? "" : url);
    global.__WR_POPUPS.push({ url: target, name: String(name == null ? "" : name) });
    var stub = {
      closed: false,
      name: String(name == null ? "" : name),
      location: { href: target, assign: function () {}, replace: function () {} },
      focus: function () {},
      close: function () { stub.closed = true; },
      postMessage: function () {},
      document: { write: function () {}, writeln: function () {}, body: null, title: "" }
    };
    return stub;
  };
  global.close = function () {};
  global.focus = function () {};
  global.blur = function () {};
  global.matchMedia = global.matchMedia || function () { return { matches: false, addListener: function () {}, removeListener: function () {} }; };
  if (!global.self) global.self = global;
  global.__mods = global.__mods || {};
  global.__require = function (id) { return global.__mods[id] || {}; };

  global.__WR_CONSOLE_LOGS = global.__WR_CONSOLE_LOGS || [];
  global.__drainConsoleLogs = function () {
    var out = (global.__WR_CONSOLE_LOGS || []).slice();
    global.__WR_CONSOLE_LOGS = [];
    return JSON.stringify(out);
  };
  global.console = {
    /* Errors serialize with name+message+stack (real-browser console shape),
       so boundary-captured render failures carry their origin. */
    _fmt: function (a) {
      if (a instanceof Error) {
        return a.name + ": " + a.message + (a.stack ? "\n" + a.stack : "");
      }
      try {
        if (a && typeof a === "object") return JSON.stringify(a);
      } catch (e) {}
      return String(a);
    },
    _emit: function (level, args) {
      var msg = Array.prototype.map.call(args, this._fmt).join(" ");
      try {
        global.__WR_CONSOLE_LOGS = global.__WR_CONSOLE_LOGS || [];
        if (global.__WR_CONSOLE_LOGS.length < 500) {
          global.__WR_CONSOLE_LOGS.push({
            level: String(level || "log"),
            message: msg.slice(0, 4000),
            ts: Date.now()
          });
        }
      } catch (e) {}
      if (typeof host_log === "function") {
        /* Pass the level only when the host's callable accepts it
           (runtime sets __WR_HOST_LOG_TAKES_LEVEL). QuickJS raises a
           DEFERRED SystemError on extra arguments to a 1-arg Python
           callable — no JS try/catch intercepts it; the error surfaces
           at the next engine boundary. Single-arg hosts get the message
           alone, exactly as the engine's own committed contract tests. */
        if (global.__WR_HOST_LOG_TAKES_LEVEL) host_log(msg, String(level || "log"));
        else host_log(msg);
      }
    },
    log: function () { this._emit("log", arguments); },
    warn: function () { this._emit("warn", arguments); },
    error: function () { this._emit("error", arguments); },
    info: function () { this._emit("info", arguments); },
    debug: function () { this._emit("debug", arguments); },
    trace: function () { this._emit("trace", arguments); }
  };

  /* Web storage. The old per-context closures lost everything on the next
     navigation (each goto builds a fresh engine context), so a token stored
     on page 1 read null on page 2. Now the host seeds both stores from the
     session-level per-origin state before page scripts run, and drains them
     back at the end of every engine pass:
     - localStorage: session-scoped per origin (persisted to the profile's
       sqlite storage table when one is attached);
     - sessionStorage: per-tab lifetime, owned by the Tab.
     Disclosed approximation: frame documents get their own unseeded context
     (same-origin frame storage sharing is not wired). */
  var __storageSeed = {};
  try { __storageSeed = (typeof globalThis.__WR_STORAGE_SEED === "object" && globalThis.__WR_STORAGE_SEED) || {}; } catch (e) {}

  function __createStorageStore(seed, areaName) {
    var store = {};
    var order = [];
    /* Storage mutations are recorded as change records so the host can
       broadcast `storage` events to OTHER same-origin tabs (spec: the event
       fires in every other Document sharing the storage area, never in the
       one that made the change). Seeding writes are NOT records: only the
       page-facing API mutations count. */
    var changes = [];
    if (seed && typeof seed === "object") {
      for (var k in seed) {
        if (Object.prototype.hasOwnProperty.call(seed, k)) {
          var sk = String(k);
          store[sk] = String(seed[k]);
          if (order.indexOf(sk) < 0) order.push(sk);
        }
      }
    }
    function record(entry) {
      entry.area = areaName;
      changes.push(entry);
      if (changes.length > 200) changes.shift();
    }
    return {
      getItem: function (k) {
        var sk = String(k);
        return Object.prototype.hasOwnProperty.call(store, sk) ? store[sk] : null;
      },
      setItem: function (k, v) {
        var sk = String(k);
        var old = Object.prototype.hasOwnProperty.call(store, sk) ? store[sk] : null;
        if (!Object.prototype.hasOwnProperty.call(store, sk)) order.push(sk);
        store[sk] = String(v);
        record({ key: sk, oldValue: old, newValue: String(v) });
      },
      removeItem: function (k) {
        var sk = String(k);
        var old = Object.prototype.hasOwnProperty.call(store, sk) ? store[sk] : null;
        delete store[sk];
        var idx = order.indexOf(sk);
        if (idx >= 0) order.splice(idx, 1);
        record({ key: sk, oldValue: old, newValue: null });
      },
      clear: function () {
        for (var i = 0; i < order.length; i++) delete store[order[i]];
        order.length = 0;
        /* clear() fires ONE event with key/oldValue/newValue all null
           (browser behavior), not one per removed key. */
        record({ key: null, oldValue: null, newValue: null, op: "clear" });
      },
      /* Another tab's change applied quietly: the receiving area must show
         the new value, but must NOT record it again (the event fires in the
         OTHER documents only — re-recording here would echo it back). */
      applyQuiet: function (key, newValue, isClear) {
        if (isClear) {
          for (var i = 0; i < order.length; i++) delete store[order[i]];
          order.length = 0;
          return;
        }
        var sk = String(key);
        if (newValue === null || newValue === undefined) {
          delete store[sk];
          var idx = order.indexOf(sk);
          if (idx >= 0) order.splice(idx, 1);
        } else {
          if (!Object.prototype.hasOwnProperty.call(store, sk)) order.push(sk);
          store[sk] = String(newValue);
        }
      },
      key: function (i) {
        var idx = Number(i);
        return (idx >= 0 && idx < order.length) ? order[idx] : null;
      },
      get length() { return order.length; },
      drain: function () {
        var res = {};
        for (var i = 0; i < order.length; i++) {
          res[order[i]] = store[order[i]];
        }
        return res;
      },
      takeChanges: function () {
        var out = changes;
        changes = [];
        return out;
      }
    };
  }

  var __localStore = __createStorageStore(__storageSeed.local, "local");
  var __sessionStore = __createStorageStore(__storageSeed.session, "session");

  global.__drainStorage = function () {
    try { return JSON.stringify({ local: __localStore.drain(), session: __sessionStore.drain() }); }
    catch (e) { return "{}"; }
  };
  global.localStorage = {
    getItem: function (k) { return __localStore.getItem(k); },
    setItem: function (k, v) { __localStore.setItem(k, v); },
    removeItem: function (k) { __localStore.removeItem(k); },
    clear: function () { __localStore.clear(); },
    key: function (i) { return __localStore.key(i); },
    get length() { return __localStore.length; }
  };
  global.sessionStorage = {
    getItem: function (k) { return __sessionStore.getItem(k); },
    setItem: function (k, v) { __sessionStore.setItem(k, v); },
    removeItem: function (k) { __sessionStore.removeItem(k); },
    clear: function () { __sessionStore.clear(); },
    key: function (i) { return __sessionStore.key(i); },
    get length() { return __sessionStore.length; }
  };

  /* StorageEvent is defined with the other event classes (it needs
     global.Event's prototype, which does not exist yet at this point in the
     file). */
  /* Host -> engine: apply another tab's localStorage change into THIS ctx's
     area quietly (no re-record -> no echo), then dispatch the `storage` event
     on window. */
  global.__applyRemoteStorageChange = function (key, newValue, isClear) {
    try { __localStore.applyQuiet(key, newValue, !!isClear); } catch (e) {}
  };
  global.__dispatchStorageEvent = function (key, oldValue, newValue, url) {
    try {
      var ev = new global.StorageEvent("storage", {
        key: key === undefined ? null : key,
        oldValue: oldValue === undefined ? null : oldValue,
        newValue: newValue === undefined ? null : newValue,
        url: String(url || ""),
        storageArea: global.localStorage,
        __trusted: __HOST_TOKEN
      });
      var target = global.window || global;
      if (typeof target.dispatchEvent === "function") target.dispatchEvent(ev);
    } catch (e) {}
  };
  /* Engine -> host: drain the recorded mutations since the last drain. */
  global.__takeStorageChanges = function () {
    try {
      return JSON.stringify({
        local: __localStore.takeChanges(),
        session: __sessionStore.takeChanges()
      });
    } catch (e) { return "{}"; }
  };

  /* In-memory IndexedDB subsystem (zero external dependencies, zero RAM bloat). */
  (function () {
    var idbDatabases = {};
    try {
      if (typeof globalThis.__WR_IDB_SEED === "object" && globalThis.__WR_IDB_SEED) {
        idbDatabases = JSON.parse(JSON.stringify(globalThis.__WR_IDB_SEED));
      }
    } catch (e) {}
    global.__drainIndexedDB = function () {
      try { return JSON.stringify(idbDatabases); } catch (e) { return "{}"; }
    };
    /* The agent-facing IDB inspector: full database/store/key dump in
       one bounded JSON (the Application panel's IndexedDB view). */
    global.__wrIDBInspect = function (maxEntries) {
      maxEntries = Math.max(1, Number(maxEntries) || 200);
      var out = { databases: [], total_entries: 0, truncated: false };
      for (var dbName in idbDatabases) {
        if (!Object.prototype.hasOwnProperty.call(idbDatabases, dbName)) continue;
        var db = idbDatabases[dbName];
        var dbOut = { name: dbName, version: db.version, stores: [] };
        for (var storeName in (db.stores || {})) {
          if (!Object.prototype.hasOwnProperty.call(db.stores, storeName)) continue;
          var store = db.stores[storeName];
          var entries = [];
          var keys = Object.keys(store.records || {});
          dbOut.stores.push({
            name: storeName,
            keyPath: store.keyPath || null,
            autoIncrement: !!store.autoIncrement,
            entryCount: keys.length,
            entries: entries,
          });
          for (var ki = 0; ki < keys.length && out.total_entries < maxEntries; ki++) {
            entries.push({ key: keys[ki], value: store.records[keys[ki]] });
            out.total_entries++;
          }
          if (entries.length < keys.length) out.truncated = true;
        }
        out.databases.push(dbOut);
      }
      return JSON.stringify(out);
    };
    global.__seedIndexedDB = function (seedJson) {
      try {
        var parsed = typeof seedJson === "string" ? JSON.parse(seedJson) : seedJson;
        if (parsed && typeof parsed === "object") {
          for (var dbName in parsed) {
            if (Object.prototype.hasOwnProperty.call(parsed, dbName)) {
              idbDatabases[dbName] = parsed[dbName];
            }
          }
        }
        return true;
      } catch (e) { return false; }
    };

    function IDBRequest() {
      this.result = undefined;
      this.error = null;
      this.source = null;
      this.transaction = null;
      this.readyState = "pending";
      this.onsuccess = null;
      this.onerror = null;
      this._listeners = {};
    }
    IDBRequest.prototype.addEventListener = function (type, fn) {
      if (!this._listeners[type]) this._listeners[type] = [];
      this._listeners[type].push(fn);
    };
    IDBRequest.prototype.removeEventListener = function (type, fn) {
      if (!this._listeners[type]) return;
      var idx = this._listeners[type].indexOf(fn);
      if (idx >= 0) this._listeners[type].splice(idx, 1);
    };
    IDBRequest.prototype.dispatchEvent = function (ev) {
      ev.target = this;
      if (typeof this["on" + ev.type] === "function") {
        try { this["on" + ev.type](ev); } catch (e) {}
      }
      var list = (this._listeners[ev.type] || []).slice();
      for (var i = 0; i < list.length; i++) {
        try { list[i].call(this, ev); } catch (e) {}
      }
      return true;
    };

    function IDBOpenDBRequest() {
      IDBRequest.call(this);
      this.onupgradeneeded = null;
      this.onblocked = null;
    }
    IDBOpenDBRequest.prototype = Object.create(IDBRequest.prototype);
    IDBOpenDBRequest.prototype.constructor = IDBOpenDBRequest;

    function DOMStringList(arr) {
      var self = this;
      this.length = arr.length;
      for (var i = 0; i < arr.length; i++) {
        this[i] = arr[i];
      }
      this.contains = function (str) { return arr.indexOf(str) >= 0; };
      this.item = function (i) { return arr[i] || null; };
    }

    function IDBDatabase(name, version) {
      this.name = name;
      this.version = version || 1;
      this.onclose = null;
      this.onerror = null;
      this.onversionchange = null;
    }
    Object.defineProperty(IDBDatabase.prototype, "objectStoreNames", {
      get: function () {
        var dbData = idbDatabases[this.name];
        var names = dbData ? Object.keys(dbData.stores) : [];
        return new DOMStringList(names);
      }
    });
    IDBDatabase.prototype.createObjectStore = function (name, options) {
      options = options || {};
      var dbData = idbDatabases[this.name];
      if (!dbData) {
        dbData = idbDatabases[this.name] = { version: this.version, stores: {} };
      }
      dbData.stores[name] = {
        name: name,
        keyPath: options.keyPath || null,
        autoIncrement: !!options.autoIncrement,
        records: {},
        keys: [],
        autoId: 1,
        indices: {}
      };
      return new IDBObjectStore(name, dbData.stores[name], null);
    };
    IDBDatabase.prototype.deleteObjectStore = function (name) {
      var dbData = idbDatabases[this.name];
      if (dbData && dbData.stores[name]) delete dbData.stores[name];
    };
    IDBDatabase.prototype.transaction = function (storeNames, mode) {
      mode = mode || "readonly";
      var names = Array.isArray(storeNames) ? storeNames : [storeNames];
      return new IDBTransaction(this, names, mode);
    };
    IDBDatabase.prototype.close = function () {};

    function IDBTransaction(db, storeNames, mode) {
      this.db = db;
      this.mode = mode || "readonly";
      this.objectStoreNames = new DOMStringList(storeNames);
      this.oncomplete = null;
      this.onerror = null;
      this.onabort = null;
      this.error = null;
      var self = this;
      Promise.resolve().then(function () {
        if (typeof self.oncomplete === "function") {
          try { self.oncomplete({ type: "complete", target: self }); } catch (e) {}
        }
      });
    }
    IDBTransaction.prototype.objectStore = function (name) {
      var dbData = idbDatabases[this.db.name];
      if (!dbData || !dbData.stores[name]) {
        throw new Error("NotFoundError: The specified object store was not found: " + name);
      }
      if (this.__aborted) {
        throw new Error("InvalidStateError: transaction aborted");
      }
      /* S10: snapshot the store pre-write state so abort() can roll back. */
      this.__snapshot(name, dbData.stores[name]);
      return new IDBObjectStore(name, dbData.stores[name], this);
    };
    IDBTransaction.prototype.abort = function () {
      /* S10: real abort semantics — writes made through THIS transaction
      roll back (the store snapshots taken at first objectStore() access
      are restored), abort fires onabort, and further use errors. */
      var self = this;
      self.__aborted = true;
      Object.keys(self.__snapshots || {}).forEach(function (storeName) {
        var snap = self.__snapshots[storeName];
        var dbData = idbDatabases[self.db.name];
        if (dbData && dbData.stores[storeName]) {
          dbData.stores[storeName] = snap;
        }
      });
      Promise.resolve().then(function () {
        if (typeof self.onabort === "function") {
          try { self.onabort({ type: "abort", target: self }); } catch (e) {}
        }
      });
    };
    IDBTransaction.prototype.commit = function () {};
    IDBTransaction.prototype.__snapshot = function (storeName, storeData) {
      this.__snapshots = this.__snapshots || {};
      if (!this.__snapshots[storeName]) {
        this.__snapshots[storeName] = {
          records: JSON.parse(JSON.stringify(storeData.records || {})),
          keys: (storeData.keys || []).slice(),
          autoId: storeData.autoId || 1,
          keyPath: storeData.keyPath,
          autoIncrement: storeData.autoIncrement,
          indices: JSON.parse(JSON.stringify(storeData.indices || {}))
        };
      }
    };

    function IDBObjectStore(name, storeData, tx) {
      this.name = name;
      this._data = storeData;
      this.transaction = tx;
      this.keyPath = storeData.keyPath;
      this.autoIncrement = storeData.autoIncrement;
    }
    Object.defineProperty(IDBObjectStore.prototype, "indexNames", {
      get: function () {
        return new DOMStringList(Object.keys(this._data.indices || {}));
      }
    });
    IDBObjectStore.prototype.put = function (val, key) {
      var req = new IDBRequest();
      req.source = this;
      req.transaction = this.transaction;
      var data = this._data;
      if (key === undefined && data.keyPath && typeof val === "object" && val !== null) {
        key = val[data.keyPath];
      }
      if (key === undefined && data.autoIncrement) {
        key = data.autoId++;
      }
      var kStr = String(key !== undefined ? key : data.autoId++);
      if (data.keys.indexOf(kStr) < 0) data.keys.push(kStr);
      data.records[kStr] = (typeof val === "object" && val !== null) ? JSON.parse(JSON.stringify(val)) : val;
      Promise.resolve().then(function () {
        req.readyState = "done";
        req.result = key !== undefined ? key : kStr;
        req.dispatchEvent({ type: "success" });
      });
      return req;
    };
    IDBObjectStore.prototype.add = function (val, key) {
      /* S10: spec — add() REJECTS an existing key (ConstraintError);
      put() upserts. The old stub silently upserted both. */
      var data = this._data;
      var k = key;
      if (k === undefined && data.keyPath && typeof val === "object" && val !== null) {
        k = val[data.keyPath];
      }
      if (k === undefined && data.autoIncrement) {
        k = data.autoId++;
      }
      var kStr = String(k !== undefined ? k : data.autoId);
      if (Object.prototype.hasOwnProperty.call(data.records, kStr)) {
        var req = new IDBRequest();
        req.source = this;
        req.transaction = this.transaction;
        var err = new Error("ConstraintError: A record with this key already exists: " + kStr);
        err.name = "ConstraintError";
        Promise.resolve().then(function () {
          req.readyState = "done";
          req.error = err;
          req.dispatchEvent({ type: "error" });
        });
        return req;
      }
      return this.put(val, key);
    };
    IDBObjectStore.prototype.get = function (key) {
      var req = new IDBRequest();
      req.source = this;
      req.transaction = this.transaction;
      var data = this._data;
      var kStr = String(key);
      var record = Object.prototype.hasOwnProperty.call(data.records, kStr) ? data.records[kStr] : undefined;
      var copy = (typeof record === "object" && record !== null) ? JSON.parse(JSON.stringify(record)) : record;
      Promise.resolve().then(function () {
        req.readyState = "done";
        req.result = copy;
        req.dispatchEvent({ type: "success" });
      });
      return req;
    };
    IDBObjectStore.prototype.getAll = function () {
      var req = new IDBRequest();
      req.source = this;
      req.transaction = this.transaction;
      var data = this._data;
      var res = [];
      for (var i = 0; i < data.keys.length; i++) {
        var k = data.keys[i];
        var rec = data.records[k];
        res.push((typeof rec === "object" && rec !== null) ? JSON.parse(JSON.stringify(rec)) : rec);
      }
      Promise.resolve().then(function () {
        req.readyState = "done";
        req.result = res;
        req.dispatchEvent({ type: "success" });
      });
      return req;
    };
    IDBObjectStore.prototype.delete = function (key) {
      var req = new IDBRequest();
      req.source = this;
      req.transaction = this.transaction;
      var data = this._data;
      var kStr = String(key);
      delete data.records[kStr];
      var idx = data.keys.indexOf(kStr);
      if (idx >= 0) data.keys.splice(idx, 1);
      Promise.resolve().then(function () {
        req.readyState = "done";
        req.result = undefined;
        req.dispatchEvent({ type: "success" });
      });
      return req;
    };
    IDBObjectStore.prototype.clear = function () {
      var req = new IDBRequest();
      req.source = this;
      req.transaction = this.transaction;
      this._data.records = {};
      this._data.keys = [];
      Promise.resolve().then(function () {
        req.readyState = "done";
        req.result = undefined;
        req.dispatchEvent({ type: "success" });
      });
      return req;
    };
    IDBObjectStore.prototype.openCursor = function (range, direction) {
      /* S10: real cursor iteration — success fires per record with a
      cursor {key, value, primaryKey, advance/continue}; done fires
      with result undefined. Direction is honored for traversal order
      ('next', 'prev', 'nextunique', 'prevunique'). */
      var req = new IDBRequest();
      req.source = this;
      req.transaction = this.transaction;
      var data = this._data;
      var dir = String(direction || "next");
      /* S10: cursors iterate in KEY ORDER (spec), not insertion order.
         Keys are stored stringified; sort numerically when both sides
         are numeric, lexically otherwise. */
      var keys = data.keys.slice().sort(function (a, b) {
        var na = Number(a), nb = Number(b);
        if (!isNaN(na) && !isNaN(nb)) return na - nb;
        return String(a) < String(b) ? -1 : (String(a) > String(b) ? 1 : 0);
      });
      if (dir === "prev" || dir === "prevunique") keys = keys.reverse();
      if (dir === "nextunique" || dir === "prevunique") {
        var seen = {};
        keys = keys.filter(function (k) {
          var rec = data.records[k];
          var kk = (rec && typeof rec === "object" && data.keyPath) ? rec[data.keyPath] : k;
          if (seen[String(kk)]) return false;
          seen[String(kk)] = true;
          return true;
        });
      }
      var pos = 0;
      function fireNext() {
        Promise.resolve().then(function () {
          if (pos >= keys.length) {
            req.readyState = "done";
            req.result = undefined;
            req.dispatchEvent({ type: "success" });
            return;
          }
          var k = keys[pos];
          var rec = data.records[k];
          var copy = (typeof rec === "object" && rec !== null) ? JSON.parse(JSON.stringify(rec)) : rec;
          var cursor = {
            key: (data.keyPath && copy && typeof copy === "object" && data.keyPath in copy) ? copy[data.keyPath] : k,
            primaryKey: k,
            value: copy,
            direction: dir,
            continue: function () { pos++; fireNext(); },
            advance: function (n) { pos += Math.max(1, Number(n) || 1); fireNext(); }
          };
          req.readyState = "done";
          req.result = cursor;
          req.dispatchEvent({ type: "success" });
        });
      }
      fireNext();
      return req;
    };
    IDBObjectStore.prototype.count = function () {
      var req = new IDBRequest();
      req.source = this;
      req.transaction = this.transaction;
      var c = this._data.keys.length;
      Promise.resolve().then(function () {
        req.readyState = "done";
        req.result = c;
        req.dispatchEvent({ type: "success" });
      });
      return req;
    };
    IDBObjectStore.prototype.createIndex = function (name, keyPath, options) {
      /* S10: an index is a real secondary-key view over the store's
      records: entries map index-key -> primary-key list. */
      this._data.indices[name] = { name: name, keyPath: keyPath, options: options || {} };
      return this.index(name);
    };
    IDBObjectStore.prototype.index = function (name) {
      /* S10: index operations honor the index's keyPath — get(k) returns
      the record whose INDEXED value equals k; getAll()/count() filter by
      the index. The old stub returned the whole store for everything. */
      var self = this;
      var meta = self._data.indices[name];
      if (!meta) {
        throw new Error("NotFoundError: The specified index was not found: " + name);
      }
      function indexedKeys() {
        var hits = [];
        var data = self._data;
        for (var i = 0; i < data.keys.length; i++) {
          var k = data.keys[i];
          var rec = data.records[k];
          var v = rec;
          if (meta.keyPath && typeof meta.keyPath === "string" && rec && typeof rec === "object") {
            v = rec[meta.keyPath];
          } else if (meta.keyPath && Array.isArray(meta.keyPath) && rec && typeof rec === "object") {
            v = [];
            for (var kp = 0; kp < meta.keyPath.length; kp++) v.push(rec[meta.keyPath[kp]]);
          }
          hits.push({ primaryKey: k, indexValue: v });
        }
        return hits;
      }
      function keysWithValue(k) {
        return indexedKeys().filter(function (h) { return String(h.indexValue) === String(k); });
      }
      return {
        name: name,
        keyPath: meta.keyPath,
        get: function (k) {
          var req = new IDBRequest();
          req.source = self;
          req.transaction = self.transaction;
          var hits = keysWithValue(k);
          var rec = hits.length ? self._data.records[hits[0].primaryKey] : undefined;
          var copy = (typeof rec === "object" && rec !== null) ? JSON.parse(JSON.stringify(rec)) : rec;
          Promise.resolve().then(function () {
            req.readyState = "done";
            req.result = copy;
            req.dispatchEvent({ type: "success" });
          });
          return req;
        },
        getAll: function (k) {
          var req = new IDBRequest();
          req.source = self;
          req.transaction = self.transaction;
          var hits = (k === undefined) ? indexedKeys() : keysWithValue(k);
          var res = [];
          for (var i = 0; i < hits.length; i++) {
            var rec = self._data.records[hits[i].primaryKey];
            res.push((typeof rec === "object" && rec !== null) ? JSON.parse(JSON.stringify(rec)) : rec);
          }
          Promise.resolve().then(function () {
            req.readyState = "done";
            req.result = res;
            req.dispatchEvent({ type: "success" });
          });
          return req;
        },
        count: function (k) {
          var req = new IDBRequest();
          req.source = self;
          req.transaction = self.transaction;
          var n = ((k === undefined) ? indexedKeys() : keysWithValue(k)).length;
          Promise.resolve().then(function () {
            req.readyState = "done";
            req.result = n;
            req.dispatchEvent({ type: "success" });
          });
          return req;
        }
      };
    };

    var IDBFactory = {
      open: function (name, version) {
        /* S10 note: onupgradeneeded fires below when the version bumps
        (or the DB is new), carrying oldVersion/newVersion — a real
        versionchange pass, not a silent version overwrite. */
        var req = new IDBOpenDBRequest();
        var existing = idbDatabases[name];
        var oldVer = existing ? existing.version : 0;
        var newVer = version || (existing ? existing.version : 1);
        if (!existing) {
          idbDatabases[name] = { version: newVer, stores: {} };
        } else if (version && version > existing.version) {
          existing.version = version;
        }
        var db = new IDBDatabase(name, newVer);
        Promise.resolve().then(function () {
          if (newVer > oldVer || oldVer === 0) {
            req.readyState = "done";
            req.result = db;
            var tx = new IDBTransaction(db, Object.keys(idbDatabases[name].stores), "versionchange");
            req.transaction = tx;
            req.dispatchEvent({ type: "upgradeneeded", oldVersion: oldVer, newVersion: newVer });
          }
          Promise.resolve().then(function () {
            req.readyState = "done";
            req.result = db;
            req.transaction = null;
            req.dispatchEvent({ type: "success" });
          });
        });
        return req;
      },
      deleteDatabase: function (name) {
        var req = new IDBOpenDBRequest();
        delete idbDatabases[name];
        Promise.resolve().then(function () {
          req.readyState = "done";
          req.result = undefined;
          req.dispatchEvent({ type: "success" });
        });
        return req;
      },
      databases: function () {
        var list = [];
        for (var k in idbDatabases) {
          if (Object.prototype.hasOwnProperty.call(idbDatabases, k)) {
            list.push({ name: k, version: idbDatabases[k].version || 1 });
          }
        }
        return Promise.resolve(list);
      },
      cmp: function (a, b) {
        if (a < b) return -1;
        if (a > b) return 1;
        return 0;
      }
    };

    function IDBKeyRange(lower, upper, lowerOpen, upperOpen) {
      this.lower = lower;
      this.upper = upper;
      this.lowerOpen = !!lowerOpen;
      this.upperOpen = !!upperOpen;
    }
    IDBKeyRange.only = function (val) { return new IDBKeyRange(val, val, false, false); };
    IDBKeyRange.lowerBound = function (lower, open) { return new IDBKeyRange(lower, undefined, !!open, true); };
    IDBKeyRange.upperBound = function (upper, open) { return new IDBKeyRange(undefined, upper, true, !!open); };
    IDBKeyRange.bound = function (l, u, lo, uo) { return new IDBKeyRange(l, u, !!lo, !!uo); };
    IDBKeyRange.prototype.includes = function (key) {
      if (this.lower !== undefined) {
        if (this.lowerOpen ? key <= this.lower : key < this.lower) return false;
      }
      if (this.upper !== undefined) {
        if (this.upperOpen ? key >= this.upper : key > this.upper) return false;
      }
      return true;
    };

    global.IDBRequest = IDBRequest;
    global.IDBOpenDBRequest = IDBOpenDBRequest;
    global.IDBDatabase = IDBDatabase;
    global.IDBTransaction = IDBTransaction;
    global.IDBObjectStore = IDBObjectStore;
    global.IDBFactory = IDBFactory;
    global.IDBKeyRange = IDBKeyRange;
    global.indexedDB = IDBFactory;
  })();

  /* Custom elements + shadow DOM. */
  global.customElements = {
    define: function (name, ctor, _opts) {
      name = String(name).toLowerCase();
      customRegistry[name] = ctor;
      if (whenDefinedPromises[name]) {
        try { whenDefinedPromises[name](ctor); } catch (e) {}
        delete whenDefinedPromises[name];
      }
    },
    get: function (name) { return customRegistry[String(name).toLowerCase()]; },
    whenDefined: function (name) {
      name = String(name).toLowerCase();
      if (customRegistry[name]) return Promise.resolve(customRegistry[name]);
      return new Promise(function (resolve) {
        whenDefinedPromises[name] = resolve;
      });
    },
    upgrade: function (root) {
      if (!root) return;
      (function walk(n) {
        if (n.nodeType === 1) {
          var tag = n.nodeName.toLowerCase();
          var ctor = customRegistry[tag];
          if (ctor && !(n instanceof ctor)) {
            try { Object.setPrototypeOf(n, ctor.prototype); } catch (e) {}
            if (typeof n.connectedCallback === "function") {
              try { n.connectedCallback(); } catch (e) {}
            }
          }
        }
        if (n.childNodes) n.childNodes.forEach(walk);
      })(root);
    }
  };
  /* ShadowRoot — real Chrome exposes the class and attachShadow() returns
     an instance. api.js's watchcat heartbeat gates on
     `state.shadow instanceof ShadowRoot`; with the global undefined the
     instanceof throws inside the 900ms interval, our timer drain's
     try/catch swallows it, the "meow" handshake never posts, and the
     turnstile widget waits forever. */
  function ShadowRoot() {
    throw new TypeError("Illegal constructor");
  }
  ShadowRoot.prototype = Object.create(Element.prototype, {
    constructor: { value: ShadowRoot, configurable: true, writable: true }
  });
  try { Object.defineProperty(ShadowRoot.prototype, Symbol.toStringTag, { value: "ShadowRoot" }); } catch (eSR) {}
  __makeNative(ShadowRoot, "ShadowRoot", 0);
  global.ShadowRoot = ShadowRoot;

  Element.prototype.attachShadow = function (init) {
    if (!this._shadow) {
      var s = new Element("#shadow-root", {}, []);
      s.nodeType = 11;
      s.host = this;
      /* The connectedness walk (isConnected/contains) is a parentNode
         chain walk. Without parentNode the chain DIES at the shadow root:
         every element inside a shadow tree reported isConnected === false.
         Turnstile's watchcat heartbeat gates on `state.wrapper.isConnected`
         (api.js Qo): a false reading marked the widget "missing" on every
         900ms tick, so the parent tore it down and re-rendered it (31
         observed renders) — the challenge never completed and the edge
         minted only a fallback clearance no client could replay. Per
         spec, a shadow tree's connectedness is its HOST's connectedness. */
      s.parentNode = this;
      s.mode = (init && init.mode) || "open";
      /* The returned root must be a ShadowRoot instance (Chrome contract)
         while keeping every Element method: ShadowRoot.prototype inherits
         Element.prototype, so the chain preserves appendChild,
         querySelector, and friends. */
      try { Object.setPrototypeOf(s, ShadowRoot.prototype); } catch (eProto) {}
      s.getElementById = function (id) {
        var found = null;
        collectElements(this, false).forEach(function (el) {
          if (!found && (el.id === id || (el.attributes && el.attributes.id === id))) found = el;
        });
        return found;
      };
      this._shadow = s;
    }
    return this._shadow;
  };
  Object.defineProperty(Element.prototype, "shadowRoot", {
    get: function () {
      if (this._shadow && this._shadow.mode === "closed") return null;
      return this._shadow || null;
    }
  });

  Object.defineProperty(Element.prototype, "contentWindow", {
    configurable: true,
    get: function () {
      if (this.nodeName.toLowerCase() !== "iframe") return null;
      try {
        if (globalThis.__WR_CW_ARM && globalThis.__WR_CW_LOG && globalThis.__WR_CW_LOG.length < 8) {
          var srcAttr = String((this.getAttribute && this.getAttribute("src")) || "");
          var info = { src: srcAttr ? "anchor" : "(empty)", sameEl: this === globalThis.__WR_SRC_EL };
          try {
            var caller = arguments.callee.caller;
            info.caller = caller ? String(caller).slice(0, 180) : "none";
            info.nargs = caller && caller.arguments ? caller.arguments.length : -1;
          } catch (eCall) { info.err = String(eCall).slice(0, 80); }
          globalThis.__WR_CW_LOG.push(info);
        }
      } catch (eLog) {}
      if (!this._contentWindow) {
        var self = this;
        var cw = {
          postMessage: function (data, targetOrigin, transfer) {
            var t = __wrExtractTransfer(targetOrigin, transfer);
            try {
              globalThis.__wrCwPostLog = globalThis.__wrCwPostLog || [];
              if (globalThis.__wrCwPostLog.length < 400) {
                var __cwPrev = "";
                try {
                  __cwPrev = (data && typeof data === "object")
                    ? JSON.stringify(data).slice(0, 240)
                    : String(data).slice(0, 120);
                } catch (eCwPrev) { __cwPrev = String(typeof data); }
                globalThis.__wrCwPostLog.push(__cwPrev + '@' + new Date().toISOString().slice(11, 19));
              }
            } catch (eCwLog) {}
            if (typeof host_post_message === "function") {
              var msgData = __wrWireEncode(data);
              var portsMeta = t.ports.length ? JSON.stringify(__wrPrepareOutPorts(t.ports)) : "[]";
              host_post_message(msgData, __resolveTargetOrigin(t.bag || targetOrigin),
                self.getAttribute("src") || "", (global.location && global.location.origin) || "", portsMeta);
            }
            /* Chromium parity (LocalDOMWindow::postMessage): calling
               postMessage ON the iframe's window targets THAT window —
               the message event must dispatch on the iframe realm's OWN
               registry, asynchronously (the spec's task-queue step). The
               old code only fed the host frame lane, which has no
               registered realm for runtime-created iframes — the CF VM
               program's parent->iframe handshake never completed and the
               interactive stage spin-waited forever. */
            var senderOrigin = (global.location && global.location.origin) || "";
            /* Spec (HTML postMessage step 8): targetOrigin is matched
               against the TARGET window's origin — the RECEIVER's, not
               the sender's. The parent's turnstile code replies
               `meow` with targetOrigin 'https://challenges.cloudflare.com'
               (the widget's origin); comparing that against the PARENT's
               origin made every such message die in this gate, the widget
               never received its meow, and it re-sent `food` 1452 times
               while turnstile tore the widget down and re-rendered it.
               The receiver here is the iframe itself: resolve its origin
               from its src attribute. */
            var frameOrigin = "";
            try {
              var __fsrc = String(self.getAttribute && self.getAttribute("src") || "");
              if (__fsrc && __fsrc.indexOf("http") === 0 && global.URL) {
                frameOrigin = new global.URL(__fsrc).origin;
              }
            } catch (eO) { frameOrigin = ""; }
            var tOrig = String(targetOrigin || "*");
            if (tOrig !== "*" && tOrig !== "/" && tOrig !== "null"
                && tOrig !== "about:blank"
                && (!frameOrigin || tOrig !== frameOrigin)) {
              return; /* spec: origin mismatch — the event does not fire */
            }
            Promise.resolve().then(function () {
              try {
                var ev = new global.MessageEvent("message", {
                  data: data,
                  origin: senderOrigin,
                  source: global,
                  ports: (t && t.ports && t.ports.length)
                    ? t.ports.filter(function (p) { return p instanceof MessagePort; })
                    : [],
                  isTrusted: true
                });
                cw.dispatchEvent(ev);
                /* The frame realm SHARES this JS context (the injected-
                   script lane runs frame documents here), so in-frame
                   listeners registered via window.addEventListener live
                   in the GLOBAL registry — not on the cw. A real browser
                   delivers the message to the iframe's window; in this
                   shared-context model that means the global registry
                   must also see it, or the widget never receives the
                   parent's `meow` and the handshake stalls at hellos
                   (the turnstile widget re-rendered 31x for exactly
                   this reason). Parent-side listeners ignore the echo:
                   the event's source is the PARENT window, which fails
                   every `event.source === widgetWindow` guard. */
                global.dispatchEvent(ev);
              } catch (eMsg) {}
            });
          },
          /* Chrome's sandboxed about:blank iframe gets a FULL realm: the
             CF challenge creates one (sandbox="allow-same-origin"), checks
             `contentWindow.frameElement === iframe`, then collects the
             window's PRISTINE globals (Function, Symbol, Map, ...) as the
             untampered baseline it compares the page against. The old stub
             had neither — the collection returned an error and the
             challenge crashed on `collected.Function.prototype.bind`.
             Sharing the PARENT's constructor references is honest (same
             engine, same intrinsics) and passes the tamper comparison:
             identical references read as untampered. */
          frameElement: self,
          parent: global,
          top: global,
          Function: global.Function,
          Symbol: global.Symbol,
          Map: global.Map,
          Set: global.Set,
          WeakMap: global.WeakMap,
          WeakSet: global.WeakSet,
          Array: global.Array,
          Object: global.Object,
          Math: global.Math,
          JSON: global.JSON,
          Promise: global.Promise,
          Reflect: global.Reflect,
          Proxy: global.Proxy,
          Date: global.Date,
          RegExp: global.RegExp,
          Error: global.Error,
          TypeError: global.TypeError,
          RangeError: global.RangeError,
          SyntaxError: global.SyntaxError,
          Number: global.Number,
          Boolean: global.Boolean,
          String: global.String,
          BigInt: global.BigInt,
          ArrayBuffer: global.ArrayBuffer,
          SharedArrayBuffer: global.SharedArrayBuffer,
          DataView: global.DataView,
          Int8Array: global.Int8Array,
          Uint8Array: global.Uint8Array,
          Uint8ClampedArray: global.Uint8ClampedArray,
          Int16Array: global.Int16Array,
          Uint16Array: global.Uint16Array,
          Int32Array: global.Int32Array,
          Uint32Array: global.Uint32Array,
          Float32Array: global.Float32Array,
          Float64Array: global.Float64Array,
          BigInt64Array: global.BigInt64Array,
          BigUint64Array: global.BigUint64Array,
          TextEncoder: global.TextEncoder,
          TextDecoder: global.TextDecoder,
          URL: global.URL,
          URLSearchParams: global.URLSearchParams,
          Blob: global.Blob,
          crypto: global.crypto,
          parseInt: global.parseInt,
          parseFloat: global.parseFloat,
          isNaN: global.isNaN,
          isFinite: global.isFinite,
          encodeURIComponent: global.encodeURIComponent,
          decodeURIComponent: global.decodeURIComponent,
          encodeURI: global.encodeURI,
          decodeURI: global.decodeURI,
          atob: global.atob,
          btoa: global.btoa,
          undefined: undefined,
          NaN: NaN,
          Infinity: Infinity
        };
        cw.self = cw;
        cw.window = cw;
        cw.globalThis = cw;
        /* The full EXECUTION surface a real about:blank same-origin iframe
           carries. The CF challenge's VM program runs its interactive
           stage INSIDE this realm: it needs eval (to install the per-load
           decryptor factory), the timer family (its stage scheduling),
           document.write (code injection into the frame), and the rAF/idle
           lanes. The old stub had none of these — the VM's eval threw a
           silent TypeError, the fo telemetry POST never fired, and the
           challenge parked on "Performing security verification" forever.
           Same-engine references (the timer queue is shared, the same
           origin's contract) — exactly what a real same-origin about:blank
           child realm exposes. */
        /* Realm-integrity parity: a real browser's iframe gets its OWN
           intrinsic eval — window.eval !== iframe.contentWindow.eval in
           ANY real browser (two realms, two function objects). Sharing the
           parent's eval object made the CF widget VM's realm-integrity
           check read the sandbox as "not a fresh realm" — the same
           spin-wait class the orchestrate VM decoded at opcode 109
           (/tmp/vm_disassembly.txt): the loop exits only when the
           sandbox's eval is a DISTINCT, native-looking intrinsic. Give
           the stub its own cloaked function: different identity
           (window.eval !== cw.eval), native toString via __makeNative,
           same global-eval semantics via the indirect-call form. */
        cw.eval = __makeNative(function (x) { return (0, global.eval)(x); }, "eval", 1);
        cw.setTimeout = global.setTimeout;
        cw.clearTimeout = global.clearTimeout;
        cw.setInterval = global.setInterval;
        cw.clearInterval = global.clearInterval;
        cw.requestAnimationFrame = global.requestAnimationFrame;
        cw.cancelAnimationFrame = global.cancelAnimationFrame;
        cw.requestIdleCallback = global.requestIdleCallback;
        cw.queueMicrotask = global.queueMicrotask;
        /* The iframe realm's OWN event registry (Chromium: each frame's
           LocalDOMWindow has its own listener map). Wiring the parent's
           addEventListener here made iframe-scoped message listeners land
           in the parent registry — the CF VM handshake's in-frame listener
           never saw its messages. */
        var __frameListeners = {};
        cw.addEventListener = function (type, fn) {
          (__frameListeners[String(type)] = __frameListeners[String(type)] || []).push(fn);
        };
        cw.removeEventListener = function (type, fn) {
          var arr = __frameListeners[String(type)] || [];
          var ix = arr.indexOf(fn);
          if (ix >= 0) arr.splice(ix, 1);
        };
        cw.dispatchEvent = function (ev) {
          var arr = (__frameListeners[ev && ev.type] || []).slice();
          for (var di = 0; di < arr.length; di++) {
            try { arr[di](ev); } catch (eDisp) {}
          }
          return true;
        };
        cw.getComputedStyle = global.getComputedStyle;
        cw.matchMedia = global.matchMedia;
        cw.performance = global.performance;
        cw.console = global.console;
        cw.navigator = global.navigator;
        cw.location = { href: "about:blank", origin: "null", protocol: "about:", host: "", hostname: "", port: "", pathname: "blank", search: "", hash: "", toString: function () { return "about:blank"; } };
        var doc = new Document();
        /* Rust-side frame hydration lands here: __wrHydrateFrame calls this
           with the parsed frame-document tree. It was REFERENCED but never
           DEFINED — so fetched frame HTML never reached the contentDocument
           (the widget iframe stayed an empty stub). Hydrate the tree into
           the frame's document; appendChild on the script elements queues
           them onto the injected-script lane, which the host drain runs. */
        self.__injectFrameContent = function (treeJson, executeScripts) {
          try {
            var parsed = treeJson;
            if (typeof parsed === "string") { try { parsed = JSON.parse(parsed); } catch (eP) { parsed = null; } }
            if (!parsed) return false;
            var kids = (parsed && parsed.t === "document") ? (parsed.c || []).map(hydrateOne) : hydrate(parsed);
            kids = [].concat.apply([], kids).filter(Boolean);
            if (executeScripts === false) {
              /* DOM-only hydration: the real frame realm owns script
                 execution for this document. Mark every script element
                 so the appendChild hook (__noteInjectedScripts) does not
                 queue a duplicate machine into THIS realm. */
              var markNoExec = function (node) {
                if (!node) return;
                if (node.childNodes && node.childNodes.length) {
                  for (var mi = 0; mi < node.childNodes.length; mi++) markNoExec(node.childNodes[mi]);
                }
                if (String(node.nodeName || "").toLowerCase() === "script") {
                  try { node.__wrFrameNoExec = true; } catch (eMk) {}
                }
              };
              for (var ki = 0; ki < kids.length; ki++) markNoExec(kids[ki]);
            }
            while (doc.childNodes && doc.childNodes.length) { doc.removeChild(doc.childNodes[0]); }
            kids.forEach(function (k) { doc.appendChild(k); });
            doc.documentElement = doc.querySelector("html") || doc;
            doc.head = doc.querySelector("head");
            doc.body = doc.querySelector("body");
            if (!doc.body) { doc.body = new Element("body", {}, []); doc.appendChild(doc.body); }
            return true;
          } catch (eInj) { return false; }
        };
        doc.write = function (markup) {
          /* Minimal same-origin document.write: parse and append to body. */
          try {
            var parsed = global.DOMParser ? new DOMParser().parseFromString(String(markup || ""), "text/html") : null;
            if (parsed && parsed.body) {
              var kids = parsed.body.childNodes ? Array.prototype.slice.call(parsed.body.childNodes) : [];
              for (var wi = 0; wi < kids.length; wi++) doc.body.appendChild(kids[wi]);
            } else {
              var d = global.document.createElement("div");
              d.innerHTML = String(markup || "");
              var dk = d.childNodes ? Array.prototype.slice.call(d.childNodes) : [];
              for (var wj = 0; wj < dk.length; wj++) doc.body.appendChild(dk[wj]);
            }
          } catch (eWrite) {}
          return undefined;
        };
        doc.writeln = function (markup) { doc.write(String(markup == null ? "" : markup) + "\n"); };
        var htmlEl = new Element("html");
        var headEl = new Element("head");
        var bodyEl = new Element("body");
        htmlEl.appendChild(headEl);
        htmlEl.appendChild(bodyEl);
        doc.appendChild(htmlEl);
        doc.documentElement = htmlEl;
        doc.head = headEl;
        doc.body = bodyEl;
        doc.defaultView = cw;
        cw.document = doc;
        self._contentDocument = doc;
        this._contentWindow = cw;
        /* about:blank load semantics: a real browser fires `load` on the
           iframe element once its initial blank document is ready. A
           src-less iframe never enters the fetch/hydrate lane (no src to
           fetch), so its load never fired here — challenge stage machines
           waiting on the frame's load event parked forever. Fires once,
           asynchronously (the spec queues it), with the same trusted
           event the hydrate lane uses. */
        var __blankSrc = String(self.getAttribute && self.getAttribute("src") || "");
        if (!__blankSrc || __blankSrc === "about:blank") {
          if (!self.__wrBlankLoadFired) {
            self.__wrBlankLoadFired = true;
            Promise.resolve().then(function () {
              try {
                var evLoad = new global.Event("load", { isTrusted: true, __trusted: __HOST_TOKEN });
                evLoad.target = self;
                self.dispatchEvent(evLoad);
              } catch (eLoad) {}
            });
          }
        }
      }
      return this._contentWindow;
    }
  });

  Object.defineProperty(Element.prototype, "contentDocument", {
    get: function () {
      if (this.nodeName.toLowerCase() !== "iframe") return null;
      if (!this._contentDocument) {
        var win = this.contentWindow;
        return (win && win.document) || this._contentDocument || null;
      }
      return this._contentDocument;
    }
  });

  /* Standard Headers implementation */
  function Headers(init) {
    this._headers = {};
    var self = this;
    if (init) {
      if (typeof init.forEach === "function") {
        init.forEach(function (v, k) { self.set(k, v); });
      } else if (Array.isArray(init)) {
        init.forEach(function (pair) { self.set(pair[0], pair[1]); });
      } else if (typeof init === "object") {
        for (var k in init) {
          if (Object.prototype.hasOwnProperty.call(init, k)) self.set(k, init[k]);
        }
      }
    }
  }
  Headers.prototype.set = function (name, value) {
    this._headers[String(name).toLowerCase()] = String(value);
  };
  Headers.prototype.get = function (name) {
    var v = this._headers[String(name).toLowerCase()];
    return v !== undefined ? v : null;
  };
  Headers.prototype.has = function (name) {
    return Object.prototype.hasOwnProperty.call(this._headers, String(name).toLowerCase());
  };
  Headers.prototype.delete = function (name) {
    delete this._headers[String(name).toLowerCase()];
  };
  Headers.prototype.append = function (name, value) {
    var key = String(name).toLowerCase();
    if (this.has(key)) {
      this._headers[key] = this._headers[key] + ", " + String(value);
    } else {
      this._headers[key] = String(value);
    }
  };
  Headers.prototype.forEach = function (cb, thisArg) {
    for (var k in this._headers) {
      if (Object.prototype.hasOwnProperty.call(this._headers, k)) {
        cb.call(thisArg, this._headers[k], k, this);
      }
    }
  };
  Headers.prototype.entries = function () {
    var arr = [];
    for (var k in this._headers) {
      if (Object.prototype.hasOwnProperty.call(this._headers, k)) arr.push([k, this._headers[k]]);
    }
    return arr[Symbol.iterator] ? arr[Symbol.iterator]() : arr;
  };
  global.Headers = Headers;

  /* Standard ReadableStream & DefaultReader for streaming chunk reads.
     Implements the WHATWG shape actually used by production bundles:
     ``new ReadableStream({start(c){c.enqueue(x); c.close()}})`` and
     ``reader.read()`` resolving per chunk. A real bug lived here: the old
     constructor ignored ``start`` entirely, so enqueued chunks vanished,
     the reader saw an empty snapshot, and React's flight client rejected
     every hydration with "Connection closed." (LinkedIn's login render). */
  function ReadableStreamDefaultReader(stream) {
    this._stream = stream;
    stream._readers.push(this);
    this._closed = false;
  }
  ReadableStreamDefaultReader.prototype.read = function () {
    var stream = this._stream;
    if (stream._queue.length > 0) {
      return Promise.resolve({ value: stream._queue.shift(), done: false });
    }
    if (stream._closed) {
      this._closed = true;
      return Promise.resolve({ value: undefined, done: true });
    }
    // No data yet: park the promise; enqueue()/close() resolves it.
    return new Promise(function (resolve) {
      stream._waiting.push(resolve);
    });
  };
  ReadableStreamDefaultReader.prototype.releaseLock = function () {};
  ReadableStreamDefaultReader.prototype.cancel = function () {
    return Promise.resolve();
  };

  function ReadableStream(source) {
    this._queue = [];
    this._waiting = [];
    this._readers = [];
    this._closed = false;
    var self = this;
    if (source && typeof source.start === "function") {
      var controller = {
        enqueue: function (chunk) {
          if (self._closed) return;
          if (self._waiting.length > 0) {
            self._waiting.shift()({ value: chunk, done: false });
          } else {
            self._queue.push(chunk);
          }
        },
        close: function () {
          if (self._closed) return;
          self._closed = true;
          while (self._waiting.length > 0) {
            self._waiting.shift()({ value: undefined, done: true });
          }
        },
        error: function (err) {
          if (self._closed) return;
          self._closed = true;
          self._error = err;
          while (self._waiting.length > 0) {
            self._waiting.shift()({ value: undefined, done: true });
          }
        },
      };
      try {
        var started = source.start(controller);
        if (started && typeof started.then === "function") {
          // start may be async; nothing else needed — enqueue/close drive it.
        }
      } catch (e) {}
    } else if (source && Array.isArray(source.chunks)) {
      this._queue = source.chunks.slice();
    } else if (typeof source === "string") {
      var enc = new TextEncoder();
      this._queue = [enc.encode(source)];
    } else if (source instanceof Uint8Array) {
      this._queue = [source];
    }
  }
  ReadableStream.prototype.getReader = function () {
    return new ReadableStreamDefaultReader(this);
  };
  /* The full WHATWG Streams surface real Chrome exposes. The Cloudflare
     chl_page capability audit checks pipeTo specifically (case 1641:
     an undefined pipeTo → "Browser not supported"); the rest of the
     surface completes the API parity. */
  Object.defineProperty(ReadableStream.prototype, "locked", {
    get: function () { return this._readers.length > 0; },
    configurable: true
  });
  ReadableStream.prototype.cancel = function (reason) {
    this._closed = true;
    while (this._waiting.length > 0) {
      this._waiting.shift()({ value: undefined, done: true });
    }
    return Promise.resolve();
  };
  ReadableStream.prototype.pipeTo = function (destination, options) {
    /* Pipe every chunk to destination.write(chunk); then close. Returns
       a Promise resolving when the source is fully drained (the spec
       contract). */
    var self = this;
    var reader = self.getReader();
    var preventCancel = options && options.preventCancel === true;
    return new Promise(function (resolve, reject) {
      function step() {
        reader.read().then(function (r) {
          if (r.done) {
            try { if (destination.close) destination.close(); } catch (eClose) {}
            resolve();
          } else {
            try {
              var w = destination.write(r.value);
              if (w && typeof w.then === "function") {
                w.then(step, function (err) {
                  if (!preventCancel) try { reader.cancel(); } catch (eC) {}
                  reject(err);
                });
              } else {
                step();
              }
            } catch (eWrite) {
              if (!preventCancel) try { reader.cancel(); } catch (eC2) {}
              reject(eWrite);
            }
          }
        }, function (err) {
          if (!preventCancel) try { reader.cancel(); } catch (eC3) {}
          reject(err);
        });
      }
      step();
    });
  };
  ReadableStream.prototype.pipeThrough = function (transform, options) {
    /* Spec: returns transform.readable, piping self into
       transform.writable. */
    var self = this;
    try {
      if (transform && transform.writable) {
        self.pipeTo(transform.writable, options);
      }
    } catch (ePipe) {}
    return (transform && transform.readable) ? transform.readable : self;
  };
  ReadableStream.prototype.tee = function () {
    /* Two independent readable branches over the same source. */
    var self = this;
    var reader = self.getReader();
    var chunks = [];
    var done = false;
    function makeBranch() {
      var idx = 0;
      return new ReadableStream({
        start: function (c) {
          function pump() {
            if (idx < chunks.length) {
              c.enqueue(chunks[idx++]);
              pump();
              return;
            }
            if (done) { c.close(); return; }
            reader.read().then(function (r) {
              if (r.done) { done = true; c.close(); }
              else { chunks.push(r.value); c.enqueue(r.value); pump(); }
            });
          }
          pump();
        }
      });
    }
    return [makeBranch(), makeBranch()];
  };
  global.ReadableStream = ReadableStream;

  function Blob(blobParts, options) {
    options = options || {};
    this.type = String(options.type || "");
    var parts = Array.isArray(blobParts) ? blobParts : (blobParts != null ? [blobParts] : []);
    var str = "";
    var binary = false;
    for (var i = 0; i < parts.length; i++) {
      var p = parts[i];
      if (p instanceof Blob) {
        str += p._content;
        if (p._binary) binary = true;
      } else if (p instanceof Uint8Array) {
        var s = "";
        for (var j = 0; j < p.length; j++) s += String.fromCharCode(p[j]);
        str += s;
        binary = true;
      } else if (p && p.buffer instanceof ArrayBuffer) {
        var u8 = new Uint8Array(p.buffer, p.byteOffset, p.byteLength);
        var s2 = "";
        for (var k = 0; k < u8.length; k++) s2 += String.fromCharCode(u8[k]);
        str += s2;
        binary = true;
      } else {
        str += String(p);
      }
    }
    this._content = str;
    this._binary = binary;
    /* Byte-accurate size: binary payloads are stored one char per byte, so the
       char count IS the byte count. Text payloads count UTF-8 bytes like a real
       browser instead of UTF-16 code units. */
    if (binary) {
      this.size = str.length;
    } else {
      this.size = (global.TextEncoder ? new global.TextEncoder().encode(str).length : str.length);
    }
  }
  Blob.prototype.text = function () { return Promise.resolve(this._content); };
  Blob.prototype.arrayBuffer = function () {
    var enc = new TextEncoder();
    return Promise.resolve(enc.encode(this._content).buffer);
  };
  Blob.prototype.slice = function (start, end, contentType) {
    var s = this._content.slice(start, end);
    var b = new Blob([s], { type: contentType || this.type });
    if (this._binary) {
      b._binary = true;
      b.size = s.length;
    }
    return b;
  };
  global.Blob = Blob;

  function File(fileBits, fileName, options) {
    options = options || {};
    Blob.call(this, fileBits, options);
    this.name = String(fileName || "");
    this.lastModified = Number(options.lastModified) || Date.now();
  }
  File.prototype = Object.create(Blob.prototype);
  File.prototype.constructor = File;
  global.File = File;

  function FileList(files) {
    var arr = Array.isArray(files) ? files : [];
    for (var i = 0; i < arr.length; i++) {
      this[i] = arr[i];
    }
    this.length = arr.length;
  }
  FileList.prototype.item = function (index) {
    return this[index] || null;
  };
  global.FileList = FileList;

  function FileReader() {
    this.readyState = 0;
    this.result = null;
    this.error = null;
    this.onload = null;
    this.onerror = null;
    this.onloadstart = null;
    this.onloadend = null;
    this._listeners = {};
  }
  FileReader.EMPTY = 0;
  FileReader.LOADING = 1;
  FileReader.DONE = 2;
  FileReader.prototype.addEventListener = function (type, fn) {
    if (!this._listeners[type]) this._listeners[type] = [];
    this._listeners[type].push(fn);
  };
  FileReader.prototype.removeEventListener = function (type, fn) {
    if (!this._listeners[type]) return;
    this._listeners[type] = this._listeners[type].filter(function (l) { return l !== fn; });
  };
  FileReader.prototype._dispatch = function (type, evt) {
    var handler = this["on" + type];
    if (typeof handler === "function") {
      try { handler.call(this, evt); } catch (e) {}
    }
    (this._listeners[type] || []).forEach(function (fn) {
      try { fn(evt); } catch (e) {}
    });
  };
  FileReader.prototype.readAsText = function (blob) {
    var self = this;
    self.readyState = FileReader.LOADING;
    self._dispatch("loadstart", { type: "loadstart", target: self });
    setTimeout(function () {
      self.result = blob ? (blob._content || String(blob)) : "";
      self.readyState = FileReader.DONE;
      self._dispatch("load", { type: "load", target: self });
      self._dispatch("loadend", { type: "loadend", target: self });
    }, 0);
  };
  FileReader.prototype.readAsDataURL = function (blob) {
    var self = this;
    self.readyState = FileReader.LOADING;
    self._dispatch("loadstart", { type: "loadstart", target: self });
    setTimeout(function () {
      var mime = (blob && blob.type) ? blob.type : "application/octet-stream";
      var content = blob ? (blob._content || "") : "";
      /* Binary blobs hold one char per byte, so btoa is byte-exact. Text
         blobs follow the browser approximation (code units). */
      var b64 = global.btoa(content);
      self.result = "data:" + mime + ";base64," + b64;
      self.readyState = FileReader.DONE;
      self._dispatch("load", { type: "load", target: self });
      self._dispatch("loadend", { type: "loadend", target: self });
    }, 0);
  };
  FileReader.prototype.readAsArrayBuffer = function (blob) {
    var self = this;
    self.readyState = FileReader.LOADING;
    self._dispatch("loadstart", { type: "loadstart", target: self });
    setTimeout(function () {
      if (blob && typeof blob.arrayBuffer === "function") {
        blob.arrayBuffer().then(function (buf) {
          self.result = buf;
          self.readyState = FileReader.DONE;
          self._dispatch("load", { type: "load", target: self });
          self._dispatch("loadend", { type: "loadend", target: self });
        });
      } else {
        self.result = new ArrayBuffer(0);
        self.readyState = FileReader.DONE;
        self._dispatch("load", { type: "load", target: self });
        self._dispatch("loadend", { type: "loadend", target: self });
      }
    }, 0);
  };
  global.FileReader = FileReader;

  function FormData(form) {
    this._data = [];
    if (form && form.querySelectorAll) {
      var inputs = form.querySelectorAll("input, select, textarea");
      for (var i = 0; i < inputs.length; i++) {
        var el = inputs[i];
        var name = el.getAttribute("name");
        if (!name) continue;
        var typ = (el.getAttribute("type") || "").toLowerCase();
        if ((typ === "checkbox" || typ === "radio") && !el.checked) continue;
        if (typ === "file") {
          var fl = el.files;
          if (fl && fl.length > 0) {
            for (var f = 0; f < fl.length; f++) {
              this._data.push([name, fl[f], fl[f].name]);
            }
          } else {
            this._data.push([name, new global.File([], "", { type: "application/octet-stream" }), ""]);
          }
          continue;
        }
        this._data.push([name, el.value || ""]);
      }
    }
  }
  FormData.prototype.append = function (k, v, filename) {
    if (v instanceof global.Blob || (v && typeof v._content === "string")) {
      var fn = filename || v.name || "blob";
      this._data.push([String(k), v, fn]);
    } else {
      this._data.push([String(k), String(v)]);
    }
  };
  FormData.prototype.set = function (k, v, filename) {
    this.delete(k);
    this.append(k, v, filename);
  };
  FormData.prototype.get = function (k) {
    for (var i = 0; i < this._data.length; i++) {
      if (this._data[i][0] === String(k)) return this._data[i][1];
    }
    return null;
  };
  FormData.prototype.getAll = function (k) {
    var res = [];
    for (var i = 0; i < this._data.length; i++) {
      if (this._data[i][0] === String(k)) res.push(this._data[i][1]);
    }
    return res;
  };
  FormData.prototype.has = function (k) { return this.get(k) !== null; };
  FormData.prototype.delete = function (k) {
    this._data = this._data.filter(function (x) { return x[0] !== String(k); });
  };
  FormData.prototype.entries = function () { return this._data.slice(); };
  FormData.prototype.keys = function () {
    var seen = {};
    var res = [];
    for (var i = 0; i < this._data.length; i++) {
      var key = this._data[i][0];
      if (!seen[key]) { seen[key] = true; res.push(key); }
    }
    return res;
  };
  FormData.prototype.values = function () {
    var res = [];
    for (var i = 0; i < this._data.length; i++) res.push(this._data[i][1]);
    return res;
  };
  FormData.prototype.forEach = function (cb) {
    for (var i = 0; i < this._data.length; i++) {
      cb(this._data[i][1], this._data[i][0], this);
    }
  };
  global.FormData = FormData;

  function __serializeFormData(fd) {
    var boundary = "----WebKitFormBoundary" + Math.random().toString(36).substring(2) + Date.now().toString(36);
    var parts = [];
    var binary = false;
    var entries = (fd && typeof fd.entries === "function") ? fd.entries() : (fd && fd._data ? fd._data : []);
    for (var i = 0; i < entries.length; i++) {
      var item = entries[i];
      var name = item[0];
      var val = item[1];
      var filename = item[2];
      if (val instanceof global.Blob || (val && typeof val._content === "string")) {
        var fn = filename || val.name || "blob";
        var ct = val.type || "application/octet-stream";
        var content = val._content != null ? val._content : "";
        if (val._binary) binary = true;
        parts.push(
          "--" + boundary + "\r\n" +
          "Content-Disposition: form-data; name=\"" + name + "\"; filename=\"" + fn + "\"\r\n" +
          "Content-Type: " + ct + "\r\n\r\n" +
          content + "\r\n"
        );
      } else {
        parts.push(
          "--" + boundary + "\r\n" +
          "Content-Disposition: form-data; name=\"" + name + "\"\r\n\r\n" +
          String(val) + "\r\n"
        );
      }
    }
    parts.push("--" + boundary + "--\r\n");
    return {
      body: parts.join(""),
      contentType: "multipart/form-data; boundary=" + boundary,
      binary: binary
    };
  }
  global.__serializeFormData = __serializeFormData;

  /* Standard Response implementation */
  function Response(body, init) {
    init = init || {};
    this.status = init.status !== undefined && init.status !== null ? Number(init.status) : 200;
    this.statusText = String(init.statusText || (this.status === 200 ? "OK" : ""));
    this.ok = this.status >= 200 && this.status < 300;
    this.url = String(init.url || "");
    this.type = "basic";
    this.headers = new Headers(init.headers || {});
    this._text = typeof body === "string" ? body : "";
    var enc = new TextEncoder();
    this.body = new ReadableStream(enc.encode(this._text));
  }
  Response.prototype.text = function () { return Promise.resolve(this._text); };
  Response.prototype.json = function () {
    try {
      return Promise.resolve(JSON.parse(this._text || "null"));
    } catch (e) {
      return Promise.reject(e);
    }
  };
  Response.prototype.arrayBuffer = function () {
    var enc = new TextEncoder();
    return Promise.resolve(enc.encode(this._text).buffer);
  };
  Response.prototype.blob = function () {
    return Promise.resolve(new Blob([this._text], { type: this.headers.get("content-type") || "" }));
  };
  Response.prototype.clone = function () {
    return new Response(this._text, {
      status: this.status,
      statusText: this.statusText,
      headers: this.headers,
      url: this.url
    });
  };
  global.Response = Response;

  /* Standard Request implementation */
  function Request(input, init) {
    init = init || {};
    this.url = typeof input === "string" ? input : (input && input.url) || "";
    this.method = String(init.method || (input && input.method) || "GET").toUpperCase();
    this.headers = new Headers(init.headers || (input && input.headers) || {});
    this.body = init.body || null;
  }
  global.Request = Request;

  /* Upgraded fetch with live Headers and ReadableStream body */
  /* ---- AbortController / AbortSignal (abort + reason, event target) ----
     Production flight clients (React server components) construct
     AbortController for every streamed fetch; a missing global is a render
     crash (LinkedIn's login: "ReferenceError: 'AbortController' is not
     defined"). The controller faithfully reports abort state and fires its
     events for listeners; fetch honors an in-flight abort (see global.fetch:
     resolution is deferred one microtask so an abort() between dispatch and
     settle rejects with AbortError, matching an async engine). */
  function AbortSignal() {
    this.aborted = false;
    this.reason = undefined;
    this._listeners = {};
  }
  AbortSignal.prototype.addEventListener = function (type, fn) {
    if (!this._listeners[type]) this._listeners[type] = [];
    this._listeners[type].push(fn);
  };
  AbortSignal.prototype.removeEventListener = function (type, fn) {
    if (!this._listeners[type]) return;
    this._listeners[type] = this._listeners[type].filter(function (l) { return l !== fn; });
  };
  AbortSignal.prototype._emit = function (type, evt) {
    (this._listeners[type] || []).forEach(function (fn) {
      try { fn(evt || { type: type }); } catch (e) {}
    });
  };
  AbortSignal.timeout = function (ms) {
    var s = new AbortSignal();
    var reason = new Error("The operation was aborted due to timeout");
    reason.name = "TimeoutError";
    setTimeout(function () {
      if (!s.aborted) {
        s.aborted = true;
        s.reason = reason;
        s._emit("abort", { type: "abort" });
      }
    }, Number(ms) || 0);
    return s;
  };
  global.AbortSignal = AbortSignal;

  global.AbortController = function () {
    var signal = new AbortSignal();
    this.signal = signal;
    this.abort = function (reason) {
      if (signal.aborted) return;
      signal.aborted = true;
      signal.reason = reason !== undefined ? reason : new global.DOMException("This operation was aborted", "AbortError");
      signal._emit("abort", { type: "abort" });
    };
  };

  /* ---- Dynamic import() loader (__wr_import) ----
     QuickJS parses ImportCall but its module loader rejects every URL, so
     runtime-side rewrites map ``import(spec)`` to this loader. It resolves
     the specifier, loads missing modules through the host (fetch + ESM
     transform, registered into __mods synchronously), and resolves with the
     module namespace — the honest dynamic-import shape for a synchronous
     engine: the Promise resolves in the same pump pass. */
  globalThis.__wr_import = function (spec) {
    var specifier = String(spec == null ? "" : spec);
    if (specifier.indexOf("data:") === 0) {
      return Promise.reject(new Error("data: module imports are not supported"));
    }
    var mods = globalThis.__mods;
    var resolved = null;
    // Fast path: already loaded? The host tells us the canonical URL on
    // first load; afterwards we can't know it from JS alone, so every miss
    // goes through host_load_module which resolves + returns the envelope.
    if (typeof host_load_module === "function") {
      var envelope = host_load_module(specifier);
      var env = null;
      try { env = typeof envelope === "string" ? JSON.parse(envelope) : envelope; } catch (e) { env = null; }
      if (env && env.url && env.code && env.code.length > 0) {
        resolved = env.url;
        if (!mods[resolved]) {
          try { globalThis.eval(env.code); } catch (e) {}
        }
      } else if (env && env.url) {
        resolved = env.url; // previously loaded
      }
    }
    if (!resolved || !mods[resolved]) {
      return Promise.reject(new Error("Could not load module: " + specifier));
    }
    return Promise.resolve(mods[resolved]);
  };

  /* Request-body wire serialization: real XHR/fetch transmit the EXACT bytes
     of binary bodies (ArrayBuffer / any ArrayBufferView). The old path ran
     String(body) on a Uint8Array, which yields "50,210,153,..." — a comma
     list, not the payload. Cloudflare's orchestrate sends its challenge
     payload as a Uint8Array to the fo POST; the server answered 400 to the
     stringified list and the whole challenge died before the widget.
     Returns { text, b64 } (b64 = the exact bytes, host_fetch's binary arg)
     for binary inputs, null for everything else. */
  function __wrBinaryBody(body) {
    if (body == null) return null;
    var u8 = null;
    try {
      if (typeof ArrayBuffer !== "undefined" && body instanceof ArrayBuffer) {
        u8 = new Uint8Array(body);
      } else if (typeof ArrayBuffer !== "undefined" && ArrayBuffer.isView && ArrayBuffer.isView(body)) {
        u8 = new Uint8Array(body.buffer, body.byteOffset, body.byteLength);
      }
    } catch (eBin) { u8 = null; }
    if (!u8) return null;
    var s = "";
    for (var i = 0; i < u8.length; i += 0x8000) {
      var chunk = u8.subarray(i, Math.min(i + 0x8000, u8.length));
      s += String.fromCharCode.apply(null, chunk);
    }
    return { text: s, b64: global.btoa(s) };
  }

  global.fetch = function (url, opts) {
    opts = opts || {};
    // AbortSignal support: an already-aborted signal rejects immediately
    // (spec); in-flight abort is a no-op here because host_fetch is
    // synchronous — disclosed approximation, not a fake.
    if (opts.signal && opts.signal.aborted) {
      return Promise.reject(opts.signal.reason || new global.DOMException("This operation was aborted", "AbortError"));
    }
    var urlStr = String(url);
    if (urlStr.indexOf("blob:") === 0) {
      /* blob: URLs resolve from the in-process object-URL registry. They
         must never leak to the network lane as malformed requests (the old
         path fetched '/webresearch-1' off the page's origin). */
      var blobObj = __objectURLs[urlStr];
      if (blobObj && blobObj._content != null) {
        var blobHeaders = new Headers();
        if (blobObj.type) blobHeaders.set("content-type", blobObj.type);
        return Promise.resolve(new Response(blobObj._content, {
          status: 200,
          url: urlStr,
          headers: blobHeaders
        }));
      }
      return Promise.reject(new TypeError("Failed to fetch: unknown blob URL '" + urlStr + "'"));
    }
    var method = String(opts.method || "GET");
    var body = "";
    var bodyB64 = "";
    var customHeaders = {};
    if (opts.headers) {
      if (typeof opts.headers.forEach === "function") {
        opts.headers.forEach(function (v, k) { customHeaders[String(k)] = String(v); });
      } else {
        for (var hk in opts.headers) customHeaders[String(hk)] = String(opts.headers[hk]);
      }
    }
    if (opts.body && (opts.body instanceof global.FormData || opts.body._data)) {
      var sfd = (typeof __serializeFormData === "function") ? __serializeFormData(opts.body) : { body: "", contentType: "" };
      body = sfd.body;
      bodyB64 = sfd.binary ? global.btoa(sfd.body) : "";
      if (!customHeaders["content-type"] && !customHeaders["Content-Type"]) {
        customHeaders["content-type"] = sfd.contentType;
      }
    } else {
      var binBody = __wrBinaryBody(opts.body);
      if (binBody) {
        body = binBody.text;
        bodyB64 = binBody.b64;
      } else {
        body = opts.body == null ? "" : (opts.body._content != null ? opts.body._content : String(opts.body));
        if (opts.body && opts.body._binary) bodyB64 = global.btoa(body);
      }
    }
    /* N9 (Phase 1): capture the JS call site at dispatch time so the
       network ledger can show what code launched this request. The stack
       string travels as host_fetch's 6th argument; the host sanitizes it
       (query strings redacted, line-capped). */
    var initiatorStack = "";
    try { initiatorStack = (new Error()).stack || ""; } catch (e) { initiatorStack = ""; }
    /* ---- W2: Service Worker fetch interception ----
       If an activated SW with a fetch handler controls this URL (within its
       scope), the SW's respondWith() Response replaces the network response.
       If the handler never calls respondWith, the fetch falls through to the
       network below (the real SW spec errors on no-respondWith; fall-through
       is the disclosed engine choice). */
    if (global.__wrActiveSW && typeof global.__wrActiveSW.fetchHandler === "function") {
      var swAbsUrl = urlStr;
      try { swAbsUrl = new URL(urlStr, (global.location && global.location.href) || "").href; } catch (eAbs) {}
      var swScopeMatch = String(global.__wrActiveSW.scope || "/");
      if (swScopeMatch === "/" || swAbsUrl.indexOf(swScopeMatch) === 0) {
        var swRespondCalled = false;
        var swResponded = null;
        var fetchEvent = {
          type: "fetch",
          request: {
            url: swAbsUrl,
            method: method,
            headers: customHeaders,
            body: body,
            mode: "navigate",
            destination: ""
          },
          respondWith: function (r) {
            if (swRespondCalled) return;
            swRespondCalled = true;
            swResponded = r;
          },
          waitUntil: function () { return Promise.resolve(); }
        };
        try { global.__wrActiveSW.fetchHandler(fetchEvent); } catch (eSWfetch) {
          /* Handler error: fall through to the network (disclosed). */
          swRespondCalled = false;
        }
        if (swRespondCalled) {
          if (swResponded && typeof swResponded.then === "function") {
            return swResponded.then(function (swResp) { return swResp; });
          }
          return Promise.resolve(swResponded);
        }
      }
    }
    var raw = typeof host_fetch === "function" ? host_fetch(String(url), method, body, JSON.stringify(customHeaders), bodyB64, initiatorStack) : "{\"status\":599,\"body\":\"\"}";
    var res = typeof raw === "string" ? JSON.parse(raw) : raw;
    var respHeaders = new Headers();
    if (res.headers && typeof res.headers === "object") {
      for (var rhk in res.headers) {
        try { respHeaders.set(String(rhk).toLowerCase(), String(res.headers[rhk])); } catch (eRh) {}
      }
    }
    if (res.content_type) respHeaders.set("content-type", res.content_type);
    var response = new Response(res.body || "", {
      status: res.status || 0,
      url: res.url || String(url),
      headers: respHeaders
    });
    /* E3: in-flight abort. host_fetch is synchronous (the bytes are resolved
       by the time it returns), so there is no network delay to model. But a
       real fetch is async: an abort() fired between dispatch and settle
       rejects with AbortError. We model that window honestly by deferring
       resolution one microtask — a synchronous abort() right after the fetch
       call (the common flight-fetch pattern) fires the signal's abort
       listener first and wins; without an abort the pump resolves normally,
       exactly one drain pass later. */
    if (!opts.signal) {
      return Promise.resolve(response);
    }
    var signal = opts.signal;
    return new Promise(function (resolve, reject) {
      var settled = false;
      function onAbort() {
        if (settled) return;
        settled = true;
        signal.removeEventListener("abort", onAbort);
        reject(signal.reason || new global.DOMException("This operation was aborted", "AbortError"));
      }
      signal.addEventListener("abort", onAbort);
      Promise.resolve().then(function () {
        if (settled) return;
        settled = true;
        signal.removeEventListener("abort", onAbort);
        resolve(response);
      });
    });
  };

  /* EventSource for Server-Sent Events (SSE text/event-stream) */
  function EventSource(url, dict) {
    this.url = String(url || "");
    this.readyState = 0; // CONNECTING
    this.onopen = null;
    this.onmessage = null;
    this.onerror = null;
    this._listeners = {};
    var self = this;

    setTimeout(function () {
      try {
        if (typeof host_fetch === "function") {
          var esStack = "";
          try { esStack = (new Error()).stack || ""; } catch (e) { esStack = ""; }
          var raw = host_fetch(self.url, "GET", "", "", "", esStack);
          var res = typeof raw === "string" ? JSON.parse(raw) : raw;
          if (res.status >= 200 && res.status < 300) {
            self.readyState = 1; // OPEN
            if (typeof self.onopen === "function") self.onopen(new Event("open"));
            self._dispatch("open", new Event("open"));

            var lines = (res.body || "").split(/\r?\n/);
            var buffer = [];
            for (var i = 0; i < lines.length; i++) {
              var line = lines[i];
              if (line.indexOf("data:") === 0) {
                buffer.push(line.substring(5).trim());
              } else if (line.trim() === "" && buffer.length > 0) {
                var msgData = buffer.join("\n");
                buffer = [];
                var msgEvt = new MessageEvent("message", { data: msgData, origin: self.url });
                if (typeof self.onmessage === "function") self.onmessage(msgEvt);
                self._dispatch("message", msgEvt);
              }
            }
          } else {
            self.readyState = 2; // CLOSED
            if (typeof self.onerror === "function") self.onerror(new Event("error"));
            self._dispatch("error", new Event("error"));
          }
        }
      } catch (err) {
        self.readyState = 2;
        if (typeof self.onerror === "function") self.onerror(new Event("error"));
        self._dispatch("error", new Event("error"));
      }
    }, 0);
  }
  EventSource.CONNECTING = 0;
  EventSource.OPEN = 1;
  EventSource.CLOSED = 2;
  EventSource.prototype.close = function () { this.readyState = 2; };
  EventSource.prototype.addEventListener = function (type, fn) {
    if (!this._listeners[type]) this._listeners[type] = [];
    this._listeners[type].push(fn);
  };
  EventSource.prototype.removeEventListener = function (type, fn) {
    if (!this._listeners[type]) return;
    this._listeners[type] = this._listeners[type].filter(function (l) { return l !== fn; });
  };
  EventSource.prototype._dispatch = function (type, evt) {
    (this._listeners[type] || []).forEach(function (fn) {
      try { fn(evt); } catch (e) {}
    });
  };
  global.EventSource = EventSource;

  /* ---- WebSocket (host-bridged, own transport) ----
     The host owns the socket (engine/ws.py, hand-rolled RFC 6455). Frames
     arrive synchronously on the runtime's pump passes, which is how a
     synchronous QuickJS context can still see live messages. Text frames
     only; binary frames are a disclosed gap. */
  global.__WS_SOCKETS = {};
  function WebSocket(url, protocols) {
    if (this.constructor !== WebSocket) return new WebSocket(url, protocols);
    this.url = String(url || "");
    this.protocol = "";
    this.extensions = "";
    this.bufferedAmount = 0;
    this.readyState = 0; /* CONNECTING */
    this.binaryType = "blob";
    this.onopen = null;
    this.onclose = null;
    this.onerror = null;
    this.onmessage = null;
    this._listeners = {};
    var self = this;
    var protos = "";
    if (Array.isArray(protocols)) protos = protocols.join(", ");
    else if (protocols) protos = String(protocols);
    var res = null;
    try {
      if (typeof host_ws_connect === "function") {
        res = JSON.parse(host_ws_connect(this.url, protos));
      }
    } catch (e) { res = null; }
    if (!res || !res.ok) {
      this.readyState = 3; /* CLOSED */
      var err = new global.Event("error", { bubbles: false });
      setTimeout(function () {
        if (typeof self.onerror === "function") { try { self.onerror(err); } catch (e) {} }
        self._emit("error", err);
        self._fireClose((res && res.code) || 1006, (res && res.error) || "connection failed");
      }, 0);
      return;
    }
    this._id = res.id;
    this.protocol = res.protocol || "";
    global.__WS_SOCKETS[res.id] = this;
    this.readyState = 1; /* OPEN: the handshake completed synchronously */
    setTimeout(function () {
      var ev = new global.Event("open", { bubbles: false });
      if (typeof self.onopen === "function") { try { self.onopen(ev); } catch (e) {} }
      self._emit("open", ev);
    }, 0);
  }
  WebSocket.CONNECTING = 0;
  WebSocket.OPEN = 1;
  WebSocket.CLOSING = 2;
  WebSocket.CLOSED = 3;
  WebSocket.prototype.addEventListener = function (type, fn) {
    if (!this._listeners[type]) this._listeners[type] = [];
    this._listeners[type].push(fn);
  };
  WebSocket.prototype.removeEventListener = function (type, fn) {
    if (!this._listeners[type]) return;
    this._listeners[type] = this._listeners[type].filter(function (l) { return l !== fn; });
  };
  WebSocket.prototype._emit = function (type, evt) {
    (this._listeners[type] || []).forEach(function (fn) {
      try { fn(evt); } catch (e) {}
    });
  };
  WebSocket.prototype._fireClose = function (code, reason) {
    var ev = new global.Event("close", { bubbles: false });
    ev.code = code || 1005;
    ev.reason = String(reason || "");
    ev.wasClean = !!(code && code === 1000);
    this.readyState = 3;
    if (global.__WS_SOCKETS && this._id != null) delete global.__WS_SOCKETS[this._id];
    if (typeof this.onclose === "function") { try { this.onclose(ev); } catch (e) {} }
    this._emit("close", ev);
  };
  WebSocket.prototype.send = function (data) {
    if (this.readyState !== 1) throw new Error("InvalidStateError: WebSocket is not open");
    /* Binary payloads (ArrayBuffer / typed array views) travel as real
       opcode-2 frames: base64 to the host so the bytes are exact. */
    var isBinary = false;
    var bytes = null;
    try {
      if (data instanceof ArrayBuffer) { bytes = new Uint8Array(data); isBinary = true; }
      else if (data && (data.buffer instanceof ArrayBuffer) && typeof data.byteLength === "number") {
        bytes = new Uint8Array(data.buffer, data.byteOffset || 0, data.byteLength); isBinary = true;
      }
    } catch (e) { isBinary = false; }
    if (isBinary && bytes) {
      var bin = "";
      for (var i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
      if (typeof host_ws_send_binary === "function") {
        host_ws_send_binary(this._id, global.btoa(bin));
      }
      return;
    }
    if (typeof host_ws_send === "function") host_ws_send(this._id, String(data));
  };
  WebSocket.prototype.close = function (code, reason) {
    if (this.readyState === 3) return;
    this.readyState = 2;
    if (typeof host_ws_close === "function") host_ws_close(this._id);
    var self = this;
    setTimeout(function () { self._fireClose(code || 1000, reason || ""); }, 0);
  };
  global.WebSocket = WebSocket;
  /* Runtime pump entry: deliver one text frame to its socket. */
  global.__wsDeliver = function (id, data) {
    var sock = global.__WS_SOCKETS[id];
    if (!sock) return false;
    var ev = new global.Event("message", { bubbles: false });
    ev.data = data;
    ev.origin = sock.url;
    if (typeof sock.onmessage === "function") { try { sock.onmessage(ev); } catch (e) {} }
    sock._emit("message", ev);
    return true;
  };
  /* __wsDeliverBinary: deliver a binary WebSocket frame to page scripts
     as an ArrayBuffer (the default binaryType). The host sends base64;
     the realm decodes to a real ArrayBuffer before dispatch. */
  global.__wsDeliverBinary = function (id, dataB64) {
    var sock = global.__WS_SOCKETS[id];
    if (!sock) return false;
    var ev = new global.Event("message", { bubbles: false });
    try {
      var bin = global.atob(dataB64);
      var buf = new ArrayBuffer(bin.length);
      var arr = new Uint8Array(buf);
      for (var i = 0; i < bin.length; i++) arr[i] = bin.charCodeAt(i);
      ev.data = buf;
    } catch (e) {
      ev.data = dataB64;
    }
    ev.origin = sock.url;
    if (typeof sock.onmessage === "function") { try { sock.onmessage(ev); } catch (e) {} }
    sock._emit("message", ev);
    return true;
  };
  global.__wsClosed = function (id, code, reason) {
    var sock = global.__WS_SOCKETS[id];
    if (sock) sock._fireClose(code || 1006, reason || "");
  };

  function XMLHttpRequest() {
    this.readyState = 0;
    this.status = 0;
    this.statusText = "";
    this.responseText = "";
    this.response = null;
    this.responseType = "";
    this.responseURL = "";
    this.onreadystatechange = null;
    this.onload = null;
    this.onerror = null;
    this.withCredentials = false;
    this._method = "GET";
    this._url = "";
    this._headers = {};
    this._listeners = {};
    this._responseHeaders = {};
  }
  XMLHttpRequest.UNSENT = 0;
  XMLHttpRequest.OPENED = 1;
  XMLHttpRequest.HEADERS_RECEIVED = 2;
  XMLHttpRequest.LOADING = 3;
  XMLHttpRequest.DONE = 4;
  XMLHttpRequest.prototype.open = function (method, url) {
    /* Engine-level network lane log (host-side debug): every XHR the page
       opens, in order. The CF fo POST's absence vs presence is the final
       gate of the challenge flow. */
    try {
      globalThis.__wrXhrLog = globalThis.__wrXhrLog || [];
      if (globalThis.__wrXhrLog.length < 100) {
        globalThis.__wrXhrLog.push(String(method) + " " + String(url).slice(0, 130));
      }
    } catch (eXhrLog) {}
    this._method = String(method || "GET");
    this._url = String(url || "");
    this._headers = {};
    this.readyState = 1;
    if (typeof this.onreadystatechange === "function") this.onreadystatechange();
  };
  XMLHttpRequest.prototype.setRequestHeader = function (header, value) {
    if (header) this._headers[String(header)] = String(value);
  };
  XMLHttpRequest.prototype.getResponseHeader = function (name) {
    /* Real XHR exposes the response headers; the old stub always returned
       null, so a challenge script that gates on a response header (the CF
       orchestrate reads the fo reply's headers) took the failure branch. */
    if (name == null) return null;
    var key = String(name).toLowerCase();
    var v = this._responseHeaders && this._responseHeaders[key];
    return v == null ? null : String(v);
  };
  XMLHttpRequest.prototype.getAllResponseHeaders = function () {
    var out = [];
    var h = this._responseHeaders || {};
    for (var k in h) {
      if (Object.prototype.hasOwnProperty.call(h, k)) out.push(k + ": " + h[k]);
    }
    return out.length ? out.join("\r\n") + "\r\n" : "";
  };
  XMLHttpRequest.prototype.addEventListener = function (type, fn) {
    if (!this._listeners[type]) this._listeners[type] = [];
    this._listeners[type].push(fn);
  };
  XMLHttpRequest.prototype._emit = function (type) {
    var self = this;
    (this._listeners[type] || []).forEach(function (fn) {
      try { fn.call(self, { type: type, target: self }); } catch (e) {}
    });
  };
  XMLHttpRequest.prototype.send = function (body) {
    try {
      /* blob: URLs resolve locally; they must never reach the network lane. */
      if (String(this._url || "").indexOf("blob:") === 0) {
        var blobObjX = __objectURLs[String(this._url)];
        if (!blobObjX || blobObjX._content == null) {
          this.status = 0;
          this.readyState = 4;
          if (typeof this.onerror === "function") this.onerror(new Error("unknown blob URL"));
          this._emit("error");
          return;
        }
        this.status = 200;
        this.responseURL = String(this._url);
        this.responseText = blobObjX._content;
        this.response = this.responseType === "json"
          ? JSON.parse(this.responseText || "null")
          : this.responseText;
        this.readyState = 4;
        if (typeof this.onreadystatechange === "function") this.onreadystatechange();
        if (typeof this.onload === "function") this.onload();
        this._emit("load");
        return;
      }
      var reqBody = "";
      var reqBodyB64 = "";
      if (body && (body instanceof global.FormData || body._data)) {
        var sfd = (typeof __serializeFormData === "function") ? __serializeFormData(body) : { body: "", contentType: "" };
        reqBody = sfd.body;
        reqBodyB64 = sfd.binary ? global.btoa(sfd.body) : "";
        if (!this._headers["content-type"] && !this._headers["Content-Type"]) {
          this._headers["content-type"] = sfd.contentType;
        }
      } else {
        var binReq = __wrBinaryBody(body);
        if (binReq) {
          /* Exact bytes: the b64 rides host_fetch's binary argument so no
             JS→host string conversion can corrupt the payload. */
          reqBody = binReq.text;
          reqBodyB64 = binReq.b64;
        } else {
          reqBody = body == null ? "" : (body._content != null ? body._content : String(body));
          if (body && body._binary) reqBodyB64 = global.btoa(reqBody);
        }
      }
      var raw = typeof host_fetch === "function"
        ? host_fetch(this._url, this._method, reqBody, JSON.stringify(this._headers), reqBodyB64, (function () { try { return (new Error()).stack || ""; } catch (e) { return ""; } })())
        : "{\"status\":599,\"body\":\"\"}";
      var res = typeof raw === "string" ? JSON.parse(raw) : raw;
      this.status = res.status || 0;
      this.responseURL = res.url || this._url;
      this.responseText = res.body || "";
      this._responseHeaders = {};
      if (res.headers && typeof res.headers === "object") {
        for (var rhk in res.headers) {
          if (Object.prototype.hasOwnProperty.call(res.headers, rhk)) {
            this._responseHeaders[String(rhk).toLowerCase()] = String(res.headers[rhk]);
          }
        }
      }
      if (this.responseType === "json") {
        try { this.response = JSON.parse(this.responseText || "null"); } catch (eJson) { this.response = null; }
      } else if (this.responseType === "arraybuffer") {
        var encX = new TextEncoder();
        var bytesX = encX.encode(this.responseText);
        this.response = bytesX.buffer.slice(bytesX.byteOffset, bytesX.byteOffset + bytesX.byteLength);
      } else if (this.responseType === "blob") {
        this.response = new Blob([this.responseText], { type: this._responseHeaders["content-type"] || "" });
      } else {
        this.response = this.responseText;
      }
      this.readyState = 4;
      if (typeof this.onreadystatechange === "function") this.onreadystatechange();
      if (typeof this.onload === "function") this.onload();
      this._emit("load");
    } catch (e) {
      this.readyState = 4;
      if (typeof this.onerror === "function") this.onerror(e);
      this._emit("error");
    }
  };
  XMLHttpRequest.prototype.abort = function () { this.readyState = 0; };
  global.XMLHttpRequest = XMLHttpRequest;

  global.__load = function (json, href) {
    var doc = new Document();
    var kids;
    if (json && json.t === "document") {
      kids = (json.c || []).map(hydrateOne).filter(Boolean);
    } else {
      kids = hydrate(json);
    }
    kids = [].concat.apply([], kids).filter(function (k) { return k && k.nodeType; });
    kids.forEach(function (k) { doc.appendChild(k); });
    doc.documentElement = doc.querySelector("html") || doc;
    doc.body = doc.querySelector("body");
    doc.head = doc.querySelector("head");
    if (!doc.body) {
      doc.body = new Element("body", {}, []);
      doc.appendChild(doc.body);
    }
    global.document = doc;
    /* Topic 11: parsed markup lands attributes through hydrateOne (no
       setAttribute), so the load-time sweep is the parser's enqueue path.
       Runs after the document is assigned so lazy intersection works. */
    if (typeof global.__imgLoadSweep === "function") {
      try { global.__imgLoadSweep(doc); } catch (e) {}
    }
    /* E4: full Popover semantics. A single delegated click listener on the
       document handles (a) the declarative `popovertarget` trigger
       (with `popovertargetaction` show/hide/toggle) and (b) light dismiss:
       a click outside an open AUTO popover closes it (manual popovers stay).
       Runs in the bubble phase, after the page's own handlers, and yields to
       preventDefault — the "default action" contract. */
    doc.addEventListener("click", function (ev) {
      try {
        if (ev && ev.defaultPrevented) return;
        var t = ev ? ev.target : null;
        var trigger = null;
        var node = t;
        while (node && node !== doc) {
          if (node.hasAttribute && node.hasAttribute("popovertarget")) { trigger = node; break; }
          node = node.parentNode;
        }
        if (trigger) {
          var tid = trigger.getAttribute("popovertarget");
          var action = String(trigger.getAttribute("popovertargetaction") || "toggle").toLowerCase();
          var target = tid ? doc.getElementById(tid) : null;
          if (target && typeof target.showPopover === "function") {
            if (action === "show" && !target.__popoverOpen) target.showPopover();
            else if (action === "hide" && target.__popoverOpen) target.hidePopover();
            else if (action === "toggle") target.togglePopover();
          }
          return;
        }
        var open = doc.__openAutoPopovers;
        if (open && open.length) {
          var list = open.slice();
          for (var i = list.length - 1; i >= 0; i--) {
            var pop = list[i];
            if (!pop.__popoverOpen) continue;
            if (pop.contains && pop.contains(t)) continue;
            try { pop.hidePopover(); } catch (e) {}
          }
        }
      } catch (e) {}
    });
    try {
      var allRadios = doc.querySelectorAll("input[type=radio]");
      var radioGroups = {};
      for (var ri = 0; ri < allRadios.length; ri++) {
        var r = allRadios[ri];
        var rname = r.getAttribute("name");
        if (!rname) continue;
        var rform = r.form || null;
        var groupKey = (rform ? ("form_" + rform._id) : "doc") + ":" + rname;
        if (!radioGroups[groupKey]) radioGroups[groupKey] = [];
        radioGroups[groupKey].push(r);
      }
      for (var gk in radioGroups) {
        var group = radioGroups[gk];
        var lastChecked = null;
        for (var gi = 0; gi < group.length; gi++) {
          if (group[gi].hasAttribute("checked")) lastChecked = group[gi];
        }
        if (lastChecked) {
          for (var gj = 0; gj < group.length; gj++) {
            if (group[gj] !== lastChecked && group[gj].hasAttribute("checked")) {
              delete group[gj].attributes.checked;
            }
          }
        }
      }
    } catch (e) {}
    try {
      Object.defineProperty(doc, "cookie", {
        get: function () {
          return (typeof host_get_cookie === "function") ? String(host_get_cookie()) : "";
        },
        set: function (v) {
          if (typeof host_set_cookie === "function") host_set_cookie(String(v));
        }
      });
      /* readyState is the Document-prototype lifecycle (loading →
         interactive → complete) driven by the host in run_scripts. The old
         own-property override here hard-coded "complete" from the first
         read, so every parse-time script saw a finished document and any
         state machine gated on the transitions skipped its interactive-phase
         steps — which is exactly the shape of the Cloudflare widget's boot.
         Deleting the own property lets the prototype accessor own the value. */
      try { delete doc.readyState; } catch (eRS) {}
      doc.createElementNS = function (_ns, tag) { return new Element(String(tag).toLowerCase()); };
      doc.createEvent = function (type) {
        return new global.Event(String(type || "Event").replace(/^on/i, "").toLowerCase());
      };
      doc.elementFromPoint = function () { return doc.body; };
    } catch (e) {}
    doc.defaultView = global;
    global.window = global;
    /* Chrome 146 persona (fingerprint conformance): real Chrome ships
       FIVE plugin entries (all the internal PDF viewer) and TWO mime
       types (application/pdf + text/pdf). A single-entry plugin list is
       a probe tell — the live DataDome device check scores this axis. */
    var pdfMimes = ["application/pdf", "text/pdf"].map(function (t) {
      return {
        type: t,
        suffixes: "pdf",
        description: "Portable Document Format"
      };
    });
    var pluginList = ["PDF Viewer", "Chrome PDF Viewer", "Chromium PDF Viewer",
                      "Microsoft Edge PDF Viewer", "WebKit built-in PDF"].map(function (n) {
      var p = {
        name: n,
        description: "Portable Document Format",
        filename: "internal-pdf-viewer",
        length: 2,
        item: function (i) { return (i === 0 || i === 1) ? this[i] : null; },
        namedItem: function (t) { return (t === "application/pdf" || t === "text/pdf") ? this[0] : null; }
      };
      p[0] = pdfMimes[0];
      p[1] = pdfMimes[1];
      return p;
    });
    pluginList.item = function (i) { return pluginList[i] || null; };
    pluginList.namedItem = function (n) {
      for (var i = 0; i < 5; i++) { if (pluginList[i] && pluginList[i].name === n) return pluginList[i]; }
      return null;
    };
    var pdfPlugin = pluginList[0];

    var mimeList = pdfMimes.map(function (m) {
      var copy = { type: m.type, suffixes: m.suffixes, description: m.description, enabledPlugin: pdfPlugin };
      return copy;
    });
    mimeList.item = function (i) { return mimeList[i] || null; };
    mimeList.namedItem = function (t) {
      for (var i = 0; i < mimeList.length; i++) { if (mimeList[i] && mimeList[i].type === t) return mimeList[i]; }
      return null;
    };

    /* Navigator Web IDL surface shared by every realm. A page cannot
       construct Navigator; webdriver is an inherited readonly attribute,
       and this browser's webdriver-active flag is unset. */
    var __wrNavigatorInstances = new WeakSet();
    function Navigator() { throw new TypeError("Illegal constructor"); }
    Object.defineProperty(Navigator.prototype, "webdriver", {
      get: function () {
        if (!__wrNavigatorInstances.has(this)) throw new TypeError("Illegal invocation");
        return false;
      },
      configurable: true,
      enumerable: true
    });
    try {
      Object.defineProperty(Navigator.prototype, Symbol.toStringTag, {
        value: "Navigator",
        configurable: true
      });
    } catch (eNavigatorTag) {}
    global.Navigator = Navigator;

    /* The no-seam fallback and every fresh runtime's UA are paired with the
       same client-hint string used by that lane's HTTP transport. */
    var __wrUaFallback = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/146.0.0.0 Safari/537.36";
    var __wrConfiguredUa = (typeof __WR_UA === "string" && __WR_UA)
      ? __WR_UA
      : __wrUaFallback;
    var __wrUaMajor = __wrConfiguredUa.match(/Chrome\/(\d+)/);
    var __wrUaFullVersion = __wrConfiguredUa.match(/Chrome\/([\d.]+)/);
    var __wrChromeMajor = __wrUaMajor ? __wrUaMajor[1] : "146";
    var __wrChromeFullVersion = __wrUaFullVersion
      ? __wrUaFullVersion[1]
      : (__wrChromeMajor + ".0.0.0");
    var __wrSecChUaFallback = '"Chromium";v="' + __wrChromeMajor +
      '", "Not-A.Brand";v="24", "Google Chrome";v="' + __wrChromeMajor + '"';
    var __wrSecChUa = (typeof __WR_SEC_CH_UA === "string" && __WR_SEC_CH_UA)
      ? __WR_SEC_CH_UA
      : __wrSecChUaFallback;
    var __wrUaBrands = [];
    var __wrBrandPattern = /"([^"]+)";\s*v="([^"]+)"/g;
    var __wrBrandMatch;
    while ((__wrBrandMatch = __wrBrandPattern.exec(__wrSecChUa)) !== null) {
      __wrUaBrands.push({ brand: __wrBrandMatch[1], version: __wrBrandMatch[2] });
    }
    var __wrUnparsedSecChUa = __wrSecChUa.replace(__wrBrandPattern, "").replace(/[\s,]/g, "");
    if (__wrUaBrands.length < 2 || __wrUnparsedSecChUa) {
      __wrUaBrands = [];
      __wrBrandPattern.lastIndex = 0;
      while ((__wrBrandMatch = __wrBrandPattern.exec(__wrSecChUaFallback)) !== null) {
        __wrUaBrands.push({ brand: __wrBrandMatch[1], version: __wrBrandMatch[2] });
      }
    }
    var __wrUaFullVersionList = __wrUaBrands.map(function (brandVersion) {
      var fullVersion = brandVersion.version;
      if (brandVersion.brand === "Chromium" || brandVersion.brand === "Google Chrome") {
        fullVersion = __wrChromeFullVersion;
      } else if (/^\d+$/.test(fullVersion)) {
        fullVersion += ".0.0.0";
      }
      return { brand: brandVersion.brand, version: fullVersion };
    });
    try {
      for (var __wrBrandIndex = 0; __wrBrandIndex < __wrUaBrands.length; __wrBrandIndex++) {
        Object.freeze(__wrUaBrands[__wrBrandIndex]);
        Object.freeze(__wrUaFullVersionList[__wrBrandIndex]);
      }
      Object.freeze(__wrUaBrands);
      Object.freeze(__wrUaFullVersionList);
    } catch (eUaDataFreeze) {}
    /* Preserve the current permission and omission behavior: only modeled
       high-entropy hints are returned, and unknown hint names are omitted. */
    var __wrUaData = {
      brands: __wrUaBrands,
      mobile: false,
      platform: "macOS",
      getHighEntropyValues: function (hints) {
        /* Persona coherence (the triple-coherence contract): the UA-CH
           block must agree with navigator.platform ("MacIntel") and the
           WebGL renderer ("ANGLE (Apple, ANGLE Metal Renderer: Apple
           M2, ...)"). "x86" with an Apple-Si GPU is an impossible
           pairing in any real Chrome and the CF widget cross-checks it
           (its sensor inventory reads getHighEntropyValues). Apple-Si
           Macs report architecture "arm" and a Sequoia-era
           platformVersion. */
        var KNOWN = {
          "platformVersion": "15.1.0",
          "platform": "macOS",
          "architecture": "arm",
          "model": "",
          "uaFullVersion": __wrChromeFullVersion,
          "fullVersionList": __wrUaFullVersionList,
          "bitness": "64",
          "wow64": false
        };
        var out = {};
        if (hints && hints.length) {
          for (var hi = 0; hi < hints.length; hi++) {
            if (Object.prototype.hasOwnProperty.call(KNOWN, hints[hi])) {
              out[hints[hi]] = KNOWN[hints[hi]];
            }
          }
        }
        return Promise.resolve(out);
      }
    };
    var __wrNavigator = Object.create(Navigator.prototype);
    __wrNavigatorInstances.add(__wrNavigator);
    Object.assign(__wrNavigator, {
      userAgent: (typeof __WR_UA === "string" && __WR_UA)
        ? __WR_UA
        : __wrUaFallback,
      userAgentData: __wrUaData,
      appName: "Netscape",
      appVersion: "5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/146.0.0.0 Safari/537.36",
      vendor: "Google Inc.",
      language: "en-US",
      languages: ["en-US", "en"],
      platform: "MacIntel",
      hardwareConcurrency: 8,
      deviceMemory: 8,
      maxTouchPoints: 0,
      /* Real Chrome navigator properties that probes read directly. Each has
         a truthful value for this engine: there is a built-in PDF viewer
         (the plugin list declares one), the user has expressed no tracking
         preference, and GPC is off. Leaving them undefined is a zero-support
         axis no real Chrome population exhibits. */
      pdfViewerEnabled: true,
      doNotTrack: null,
      globalPrivacyControl: false,
      cookieEnabled: true,
      onLine: true,
      xr: undefined,
      getGamepads: function () { return []; },
      getBattery: function () {
        return Promise.resolve({
          charging: true,
          chargingTime: 0,
          dischargingTime: Infinity,
          level: 1.0,
          addEventListener: function () {},
          removeEventListener: function () {}
        });
      },
      plugins: pluginList,
      mimeTypes: mimeList,
      userActivation: {
        hasBeenActive: true,
        isActive: true
      },
      storage: {
        estimate: function () { return Promise.resolve({ quota: 2147483648, usage: 52428800 }); },
        persist: function () { return Promise.resolve(false); },
        persisted: function () { return Promise.resolve(false); },
      },
      credentials: {
        get: function () { return Promise.resolve(null); },
        create: function () { return Promise.resolve(null); },
        store: function () { return Promise.resolve(); },
        preventSilentAccess: function () { return Promise.resolve(); },
      },
      permissions: {
        /* Persona Slice 0: an HONEST registry. The engine supports a fixed
           set of permission names; each reports its real effective state
           (the engine denies geo/camera/mic outright, clipboard-write works,
           notifications are denied). Unknown names reject with TypeError
           per the spec — never fabricate a granted state for names this
           engine cannot even model. */
        query: function (desc) {
          var name = desc && desc.name;
          var SUPPORTED = {
            "geolocation": "denied",
            "clipboard-write": "granted",
            "clipboard-read": "denied",
            "notifications": "denied",
            "camera": "denied",
            "microphone": "denied",
            "midi": "denied",
            "background-sync": "granted",
            "persistent-storage": "granted",
            "push": "denied"
          };
          if (!Object.prototype.hasOwnProperty.call(SUPPORTED, name)) {
            return Promise.reject(new TypeError(
              "Failed to read the 'permissions' property from 'Navigator': The provided value '" +
              name + "' is not a valid enum value of type PermissionName."));
          }
          return Promise.resolve({
            state: SUPPORTED[name],
            name: name,
            onchange: null
          });
        }
      },
      clipboard: {
        readText: function () { return Promise.resolve(""); },
        writeText: function (_t) { return Promise.resolve(); }
      },
      mediaDevices: {
        enumerateDevices: function () {
          /* M2: honest device enumeration — the virtual devices this
             engine actually provides, not a fabricated webcam list. */
          return Promise.resolve([
            { deviceId: "virtual-audio-1", kind: "audioinput", label: "Virtual Microphone (silent)", groupId: "grp-a" },
            { deviceId: "virtual-audio-2", kind: "audiooutput", label: "Virtual Speaker", groupId: "grp-a" }
          ]);
        },
        getUserMedia: function (constraints) {
          /* M2: a real MediaStream with real (silent) tracks. The engine
             has no microphone/camera: audio tracks carry silent frames
             and video tracks are live-but-empty, disclosed. Constraints
             are honored for kind selection. */
          var wantAudio = !constraints || !constraints.audio || constraints.audio !== false;
          var wantVideo = constraints && constraints.video && constraints.video !== false;
          var tracks = [];
          if (wantAudio) tracks.push(new MediaStreamTrack("audio", "Virtual Microphone (silent)"));
          if (wantVideo) tracks.push(new MediaStreamTrack("video", "Virtual Camera (black)"));
          if (!tracks.length) {
            return Promise.reject(new TypeError("Failed to execute 'getUserMedia': at least one of audio or video must be requested"));
          }
          return Promise.resolve(new global.MediaStream(tracks));
        }
      },
      /* sendBeacon: fire-and-forget POST through the owned host_fetch lane
         (CORS-checked there like every in-page request). Returns true when
         the request was handed to the host, FALSE when the URL cannot be
         resolved (spec) — the old lane posted blindly and always said true. */
      sendBeacon: function (url, data) {
        var abs = "";
        try {
          abs = new URL(String(url || ""), (global.location && global.location.href) || "about:blank").href;
        } catch (e) {
          return false;
        }
        try {
          var body = "";
          if (data == null) body = "";
          else if (typeof data === "string") body = data;
          else if (data instanceof global.FormData || data._data) {
            var sfd = (typeof __serializeFormData === "function") ? __serializeFormData(data) : { body: "", contentType: "" };
            body = sfd.body;
          } else if (typeof data === "object") body = JSON.stringify(data);
          else body = String(data);
          if (typeof host_fetch === "function") {
            host_fetch(abs, "POST", body, JSON.stringify({ "content-type": "text/plain;charset=UTF-8" }), "", (function () { try { return (new Error()).stack || ""; } catch (e) { return ""; } })());
            return true;
          }
          return false;
        } catch (e) { return false; }
      },
      /* Geolocation: an agent browser has no location hardware. The honest
         answer is PERMISSION_DENIED — same as a real browser with location
         blocked — never invented coordinates. */
      geolocation: (function () {
        var _nextWatchId = 1;
        var _activeWatches = {};
        return {
          getCurrentPosition: function (success, error) {
            if (typeof error === "function") {
              error({
                code: 1,
                message: "User has denied permission to use positioning",
                PERMISSION_DENIED: 1,
                POSITION_UNAVAILABLE: 2,
                TIMEOUT: 3
              });
            }
          },
          watchPosition: function (success, error) {
            var id = _nextWatchId++;
            _activeWatches[id] = true;
            if (typeof error === "function") {
              error({
                code: 1,
                message: "User has denied permission to use positioning",
                PERMISSION_DENIED: 1,
                POSITION_UNAVAILABLE: 2,
                TIMEOUT: 3
              });
            }
            return id;
          },
          clearWatch: function (id) {
            delete _activeWatches[Number(id)];
          }
        };
      })(),
      /* Service worker container: register() resolves with a registration so
         feature-detecting pages proceed; actual SW analysis/installation is
         host-side (sw.py regex + strategy simulation) and navigator.serviceWorker
         does not imply SW JS execution. controller is null: no page is
         controlled by a SW in this engine. */
      /* ---- W2: Service Worker — REAL execution + fetch interception ----
         register() fetches the SW script (blob: store or host_fetch), runs
         it in a ServiceWorkerGlobalScope realm (new Function with shadowed
         globals), and captures its "fetch" event handler. install and
         activate listeners fire synchronously at registration (the engine
         has one event loop pass; disclosed). A page fetch() whose URL is
         within the SW scope routes through respondWith: the SW's Response
         replaces the network response. If the SW never calls respondWith,
         the fetch falls through to the network (real SW spec would error
         on no-respondWith; fall-through is the disclosed engine choice). */
      serviceWorker: {
        controller: null,
        ready: null,
        register: function (scriptUrl, options) {
          var base = (global.location && global.location.href) || "about:blank";
          var absScript = "";
          try {
            absScript = new URL(String(scriptUrl || ""), base).href;
          } catch (e) {
            absScript = String(scriptUrl || "");
          }
          var scope = (options && options.scope) || "/";
          try {
            scope = new URL(String(scope), base).href;
          } catch (eScope) {
            scope = String(scope || "/");
          }
          /* Fetch the SW script source. Real browsers reject an SW script
             whose MIME type is not JavaScript (text/html, text/plain, ...)
             and whose body does not compile; a fetch failure rejects the
             registration too. Never fake a successful registration. */
          var scriptSource = null;
          var swRejectReason = null;
          if (absScript.indexOf("blob:") === 0) {
            var swBlob = __objectURLs[absScript];
            if (swBlob && swBlob._content != null) {
              scriptSource = swBlob._content;
            } else {
              swRejectReason = "NotFound: blob URL not found: " + absScript;
            }
          } else if (typeof host_fetch === "function") {
            var swRaw = null;
            try {
              swRaw = host_fetch(absScript, "GET", "", "{}", "", "");
            } catch (eFetch) {
              swRaw = null;
            }
            var swRes = null;
            try { swRes = typeof swRaw === "string" ? JSON.parse(swRaw) : swRaw; } catch (eParse) { swRes = null; }
            var swStatus = swRes ? (swRes.status || 0) : 0;
            var swMime = String((swRes && swRes.content_type) || "").split(";")[0].trim().toLowerCase();
            if (swStatus < 200 || swStatus >= 300 || !swRes || !swRes.body) {
              swRejectReason = "NetworkError: fetch of service script failed (status " + swStatus + "): " + absScript;
            } else if (swMime && swMime !== "application/javascript" && swMime !== "text/javascript" &&
                       swMime !== "application/ecmascript" && swMime !== "text/ecmascript" &&
                       swMime !== "application/x-javascript" && swMime !== "module") {
              /* Chrome: "The MIME type of the script ('text/html') is not
                 a JavaScript MIME type." */
              swRejectReason = "TypeError: The MIME type of the script ('" + (swMime || "unknown") + "') is not a JavaScript MIME type: " + absScript;
            } else {
              scriptSource = swRes.body;
            }
          } else {
            swRejectReason = "NetworkError: no fetch transport available for: " + absScript;
          }
          var swObj = {
            scope: scope,
            state: scriptSource != null ? "activated" : "redeployable",
            scriptURL: absScript,
            onfetch: null,
            fetchHandler: null,
            activateHandler: null,
            installHandler: null,
            unregister: function () {
              global.__wrActiveSW = null;
              var nav = global.navigator;
              if (nav && nav.serviceWorker) nav.serviceWorker.controller = null;
              return Promise.resolve(true);
            }
          };
          if (scriptSource == null) {
            /* Honest failure: the SW script could not be fetched or has a
               non-JavaScript MIME type — a real browser REJECTS the
               registration; so does this engine. */
            global.__wrActiveSW = null;
            var navSW0 = global.navigator && global.navigator.serviceWorker;
            if (navSW0) navSW0.controller = null;
            return Promise.reject(new TypeError(String(swRejectReason || ("NetworkError: failed to fetch: " + absScript))));
          }
          /* ServiceWorkerGlobalScope realm: shadowed globals via new Function */
          var swRealm = {
            _listeners: {},
            self: null,
            registration: null,
            location: { href: absScript },
            skipWaiting: function () { return Promise.resolve(); },
            clients: { claim: function () { return Promise.resolve([]); } },
            caches: {
              open: function () { return Promise.resolve({ match: function () { return Promise.resolve(undefined); }, put: function () { return Promise.resolve(); } }); },
              keys: function () { return Promise.resolve([]); }
            },
            importScripts: function () {},
            addEventListener: function (type, fn) {
              (swRealm._listeners[type] = swRealm._listeners[type] || []).push(fn);
              if (type === "fetch") swObj.fetchHandler = fn;
              else if (type === "activate") swObj.activateHandler = fn;
              else if (type === "install") swObj.installHandler = fn;
            },
            removeEventListener: function (type, fn) {
              var arr = swRealm._listeners[type];
              if (arr) swRealm._listeners[type] = arr.filter(function (l) { return l !== fn; });
              if (type === "fetch" && swObj.fetchHandler === fn) swObj.fetchHandler = null;
              if (type === "activate" && swObj.activateHandler === fn) swObj.activateHandler = null;
              if (type === "install" && swObj.installHandler === fn) swObj.installHandler = null;
            },
            dispatchEvent: function (type, evt) {
              var arr = swRealm._listeners[type] || [];
              for (var i = 0; i < arr.length; i++) { try { arr[i](evt); } catch (e) {} }
            }
          };
          swRealm.self = swRealm;
          var swConsole = global.console || { log: function () {} };
          /* Compile + run inside one try: a SyntaxError from new Function
             (invalid script body) must REJECT the registration exactly like
             a run-time error — not escape register() synchronously. */
          var swWrapper = null;
          try {
            swWrapper = new Function(
              "self", "addEventListener", "removeEventListener", "dispatchEvent",
              "skipWaiting", "clients", "caches", "importScripts", "registration",
              "console", "location", "fetch",
              "\"use strict\";\n" + String(scriptSource || "")
            );
            swWrapper(
              swRealm, swRealm.addEventListener, swRealm.removeEventListener, swRealm.dispatchEvent,
              swRealm.skipWaiting, swRealm.clients, swRealm.caches, swRealm.importScripts,
              { scope: scope },
              swConsole, swRealm.location, global.fetch
            );
          } catch (eSW) {
            /* Compile/run error: a real browser fails installation — the
               registration REJECTS (the script never becomes active). */
            global.__wrActiveSW = null;
            var navSWx = global.navigator && global.navigator.serviceWorker;
            if (navSWx) navSWx.controller = null;
            return Promise.reject(new TypeError("SW script error at " + absScript + ": " + (eSW && eSW.message ? eSW.message : String(eSW))));
          }
          /* Fire install + activate listeners (single event-loop pass —
             the engine cannot span async SW lifecycle phases; disclosed). */
          if (swObj.installHandler) {
            try { swObj.installHandler({ type: "install", waitUntil: function () { return Promise.resolve(); } }); } catch (e) {}
          }
          if (swObj.activateHandler) {
            try { swObj.activateHandler({ type: "activate", waitUntil: function () { return Promise.resolve(); } }); } catch (e) {}
          }
          /* Activate: record the interceptor the page fetch() consults */
          global.__wrActiveSW = {
            scope: scope,
            scriptURL: absScript,
            fetchHandler: swObj.fetchHandler,
            _sw: swObj
          };
          var registration = {
            scope: scope,
            installing: null,
            waiting: null,
            active: swObj,
            unregister: swObj.unregister
          };
          /* ready resolves with the registration once active (already true) */
          var navSW = global.navigator && global.navigator.serviceWorker;
          if (navSW) {
            navSW.controller = swObj;
            if (!navSW.ready) navSW.ready = Promise.resolve(registration);
          }
          return Promise.resolve(registration);
        },
        getRegistration: function () {
          return Promise.resolve(global.__wrActiveSW ? {
            scope: global.__wrActiveSW.scope,
            installing: null,
            waiting: null,
            active: global.__wrActiveSW._sw,
            unregister: global.__wrActiveSW._sw && global.__wrActiveSW._sw.unregister
          } : undefined);
        },
        getRegistrations: function () {
          return Promise.resolve(global.__wrActiveSW ? [{
            scope: global.__wrActiveSW.scope,
            installing: null,
            waiting: null,
            active: global.__wrActiveSW._sw,
            unregister: global.__wrActiveSW._sw && global.__wrActiveSW._sw.unregister
          }] : []);
        },
        addEventListener: function () {},
        removeEventListener: function () {}
      }
    });
    global.navigator = __wrNavigator;
    /* window.clientInformation is a Chrome synonym for navigator — the widget's
       global-surface enumerator reads `window.clientInformation ||
       window.navigator`; an absent property narrows the observable global
       surface for no gain. */
    try {
      Object.defineProperty(global, "clientInformation", {
        get: function () { return global.navigator; },
        set: function (v) { /* read-only alias in practice */ },
        configurable: true,
        enumerable: true
      });
    } catch (eCI) {}
    /* ServiceWorkerClient: Chrome exposes the `Client` interface constructor.
       The widget probes the interface-presence set
       ['Worker','MessagePort','BroadcastChannel','ServiceWorker','Client'] —
       ours answered 4/5 where Chrome answers 5/5. Honest minimal interface: a
       Client is what a ServiceWorker sees its controlled page as. */
    global.Client = function Client() {
      if (!(this instanceof Client)) throw new TypeError("Illegal constructor");
      this.id = "";
      this.type = "window";
      this.url = "";
    };
    /* The interface-presence scan reads Client.prototype.postMessage; this
       engine has no receiving client context (it is the browser, not the
       SW), so the method exists — Chrome returns undefined from it — but
       nothing is ever reported as delivered. */
    global.Client.prototype.postMessage = function () { return undefined; };
    global.Client.prototype.frameType = "window";
    try { __makeNative(global.Client, "Client", 0); } catch (eC) {}
    try { __makeNative(global.Client.prototype.postMessage, "postMessage", 1); } catch (eCl1) {}
    /* Chrome's rest-state handler slots: `window.onerror` and
       `window.onclick` exist with value null before anyone assigns them, and
       window.status is ''. Their absence narrows the observable surface. */
    try {
      if (global.onerror === undefined) { global.onerror = null; }
      if (global.onclick === undefined) { global.onclick = null; }
      if (global.status === undefined) { global.status = ""; }
    } catch (eSlots) {}

    global.screen = {
      width: 1920,
      height: 1080,
      availWidth: 1920,
      availHeight: 1040,
      colorDepth: 30,
      pixelDepth: 30,
      orientation: {
        angle: 0,
        type: "landscape-primary",
        onchange: null
      }
    };
    global.devicePixelRatio = 2;
    global.visualViewport = {
      width: 1280,
      height: 720,
      offsetLeft: 0,
      offsetTop: 0,
      pageLeft: 0,
      pageTop: 0,
      scale: 1,
      addEventListener: function () {},
      removeEventListener: function () {}
    };

    /* ---- Window relationship properties (spec + anti-headless) ----
       window.parent === window and window.top === window for a top-level
       page. window.opener is null when opened directly (not from another
       page). window.frameElement is null for a top-level page. These
       being undefined is a headless tell — every real browser defines
       them with their proper values. */
    /* window.parent: already defined at line ~14814 as a postMessage
       bridge object for frame messaging. For top-level pages the spec
       says parent === window; that coherence check is handled separately
       (the frame messaging system owns this property). */
    Object.defineProperty(global, "top", {
      get: function () { return global; },
      set: function (v) { /* read-only in spec */ },
      configurable: true, enumerable: true
    });
    Object.defineProperty(global, "opener", {
      get: function () { return null; },
      set: function (v) { /* opener can be set to null by pages */ },
      configurable: true, enumerable: true
    });
    Object.defineProperty(global, "frameElement", {
      get: function () { return null; },
      configurable: true, enumerable: true
    });
    Object.defineProperty(global, "closed", {
      get: function () { return false; },
      configurable: true, enumerable: true
    });

    /* ---- Chrome-specific document properties (anti-headless) ----
       document.pictureInPictureEnabled and document.pointerLockElement
       exist in real Chrome; their absence is a headless tell. */
    Object.defineProperty(Document.prototype, "pictureInPictureEnabled", {
      get: function () { return false; },
      configurable: true, enumerable: true
    });
    Object.defineProperty(Document.prototype, "pictureInPictureElement", {
      get: function () { return null; },
      configurable: true, enumerable: true
    });
    Object.defineProperty(Document.prototype, "pointerLockElement", {
      get: function () { return null; },
      configurable: true, enumerable: true
    });

    /* navigator.connection — Chrome's NetworkInformation API.
       Anti-bot checks for its presence; missing = headless. */
    if (global.navigator && !global.navigator.connection) {
      global.navigator.connection = {
        effectiveType: "4g",
        rtt: 50,
        downlink: 10,
        saveData: false,
        addEventListener: function () {},
        removeEventListener: function () {},
        dispatchEvent: function () { return true; }
      };
    }

    /* navigator.scheduling — Chrome's scheduler API (isInputPending).
       Present in real Chrome 87+; missing = headless. */
    if (global.navigator && !global.navigator.scheduling) {
      global.navigator.scheduling = {
        isInputPending: function () { return false; },
        isEventPending: function () { return false; }
      };
    }

    /* ---- Anti-headless: window dimension parity (spec) ----
       A real Chrome window on macOS has outer dimensions that include
       the browser chrome (title bar, tab strip, bookmarks bar, etc.).
       innerWidth/innerHeight are the viewport; outerWidth/outerHeight
       are the FULL window including UI. screenX/screenY are the
       window's position on the physical screen. These were UNDEFINED,
       which is the #1 headless detection signal — every anti-bot
       checks for their presence and expects non-zero values. */
    var __innerW = 1280, __innerH = 720;
    var __chromeUI_H = 138; /* tab strip + address bar + bookmarks bar on macOS Chrome */
    var __chromeUI_W = 0;  /* macOS Chrome has no horizontal chrome (full width) */
    var __screenW = 1920, __screenH = 1080;
    var __winX = 0, __winY = 25; /* typical: menu bar offset on macOS */

    Object.defineProperty(global, "outerWidth", {
      get: function () { return __innerW + __chromeUI_W; },
      set: function (v) { __innerW = Math.max(200, Number(v) - __chromeUI_W); },
      configurable: true, enumerable: true
    });
    Object.defineProperty(global, "outerHeight", {
      get: function () { return __innerH + __chromeUI_H; },
      set: function (v) { __innerH = Math.max(200, Number(v) - __chromeUI_H); },
      configurable: true, enumerable: true
    });
    Object.defineProperty(global, "screenX", {
      get: function () { return __winX; },
      set: function (v) { __winX = Number(v) || 0; },
      configurable: true, enumerable: true
    });
    Object.defineProperty(global, "screenY", {
      get: function () { return __winY; },
      set: function (v) { __winY = Number(v) || 0; },
      configurable: true, enumerable: true
    });
    Object.defineProperty(global, "screenLeft", {
      get: function () { return __winX; },
      set: function (v) { __winX = Number(v) || 0; },
      configurable: true, enumerable: true
    });
    Object.defineProperty(global, "screenTop", {
      get: function () { return __winY; },
      set: function (v) { __winY = Number(v) || 0; },
      configurable: true, enumerable: true
    });
    Object.defineProperty(global, "innerWidth", {
      get: function () { return __innerW; },
      set: function (v) { __innerW = Number(v) || 1280; },
      configurable: true, enumerable: true
    });
    Object.defineProperty(global, "innerHeight", {
      get: function () { return __innerH; },
      set: function (v) { __innerH = Number(v) || 720; },
      configurable: true, enumerable: true
    });
    /* pageXOffset/pageYOffset are already defined at their scroll-state
       site (line ~11096) as non-configurable getters tied to scrollState.
       Redefining them here would throw TypeError: Cannot redefine property. */

    /* Notification: the constructor exists for feature-detection parity.
       permission is "default" — matching a real Chrome on a fresh profile
       (no permission prompt has been shown yet). requestPermission would
       show a prompt in a real browser; here it stays "default" without
       granting. Anti-bot systems check this: "denied" is a headless tell. */
    global.Notification = function (title, options) {
      this.title = String(title || "");
      this.body = (options && options.body) || "";
      this.tag = (options && options.tag) || "";
      this.onclick = null;
      this.onclose = null;
    };
    global.Notification.permission = "default";
    global.Notification.maxActions = 0;
    global.Notification.requestPermission = function () { return Promise.resolve("default"); };

    /* BroadcastChannel: same-context pub/sub. Every channel instance in this
     document receives posted messages except the sender. Disclosed
     approximation: no cross-context/cross-frame delivery (the host lane
     for that is frames' postMessage). */
    (function () {
      var __bcRegistry = {};
      var __bcSeq = 0;
      global.BroadcastChannel = function BroadcastChannel(name) {
        this.name = String(name);
        this._id = ++__bcSeq;
        this.onmessage = null;
        this._listeners = [];
        this._closed = false;
        (__bcRegistry[this.name] = __bcRegistry[this.name] || []).push(this);
      };
      /* Methods on the PROTOTYPE (see Worker.prototype): a page — and a
         challenge VM's interface-presence scan — reads
         BroadcastChannel.prototype.postMessage, and own instance properties
         made that read `undefined` where Chrome reports a function. */
      global.BroadcastChannel.prototype.postMessage = function (data) {
        /* Spec: postMessage on a closed channel is a no-op. */
        if (this._closed) return;
        var self = this;
        var list = __bcRegistry[this.name] || [];
        for (var i = 0; i < list.length; i++) {
          if (list[i] === self) continue;
          (function (ch) {
            var ev = new global.MessageEvent("message", { data: data });
            Promise.resolve().then(function () {
              try {
                if (typeof ch.onmessage === "function") ch.onmessage(ev);
              } catch (e) {}
              ch._listeners.forEach(function (fn) {
                try { fn(ev); } catch (e) {}
              });
            });
          })(list[i]);
        }
      };
      global.BroadcastChannel.prototype.addEventListener = function (type, fn) {
        if (type === "message") this._listeners.push(fn);
      };
      global.BroadcastChannel.prototype.removeEventListener = function (type, fn) {
        this._listeners = this._listeners.filter(function (f) { return f !== fn; });
      };
      global.BroadcastChannel.prototype.close = function () {
        /* `this` inside the filter callback is not the channel — the old
           callback compared against a non-bound `this` and removed
           nothing, so closed channels kept receiving (re-audit finding). */
        this._closed = true;
        var self = this;
        var list = __bcRegistry[this.name] || [];
        __bcRegistry[this.name] = list.filter(function (ch) { return ch !== self; });
      };
      global.BroadcastChannel.prototype.onmessage = null;
      global.BroadcastChannel.prototype.onmessageerror = null;
      try { __makeNative(global.BroadcastChannel.prototype.postMessage, "postMessage", 1); } catch (eBc1) {}
      try { __makeNative(global.BroadcastChannel.prototype.close, "close", 0); } catch (eBc2) {}
    })();

    /* window.print: dispatches the beforeprint/afterprint event pair, the
       observable contract of a real print invocation (no paper here). */
    global.print = function () {
      try {
        global.dispatchEvent(new global.Event("beforeprint"));
        global.dispatchEvent(new global.Event("afterprint"));
      } catch (e) {}
    };

    /* caretRangeFromPoint: hit-test against laid-out boxes and return a Range
       collapsed at the INNERMOST containing element (smallest box wins — the
       old walk took the first/outermost match). Outside every box it returns
       null, like Chrome. Disclosed approximation: no caret geometry, so the
       Range carries the element, not an offset. */
    Document.prototype.caretRangeFromPoint = function (x, y) {
      __ensureLayout(this);
      var px = Number(x) || 0, py = Number(y) || 0;
      var best = null, bestArea = Infinity;
      (function walk(n) {
        if (!n || n.nodeType !== 1) return;
        var b = __SNAP_wmapGet.call(__BOX, n);
        if (b && b.width > 0 && b.height > 0 && px >= b.x && px <= b.x + b.width && py >= b.y && py <= b.y + b.height) {
          var area = b.width * b.height;
          if (area < bestArea) { best = n; bestArea = area; }
        }
        (n.childNodes || []).forEach(function (c) { if (c.nodeType === 1) walk(c); });
      })(this.body || this.documentElement);
      if (!best) return null;
      var r = new global.Range();
      r.startContainer = best;
      r.endContainer = best;
      r.collapsed = true;
      return r;
    };

    /* Persona Slice 0: chrome.loadTimes/chrome.csi were removed from real
       Chrome long before the 124 persona; keeping them was a probe tell.
       app and runtime stay (real 124+ still ships both). */
    global.chrome = {
      app: { isInstalled: false },
      runtime: {
        OnInstalledReason: { INSTALL: "install", UPDATE: "update" },
        PlatformOs: { MAC: "mac", WIN: "win", LINUX: "linux" }
      }
    };

    var startTime = Date.now() - 150;
    var _clockOffset = 0;
    global.__advanceClock = function (ms) {
      _clockOffset += Math.max(0, Number(ms) || 0);
      /* L9: advance CSS animations/transitions on the same clock tick */
      try {
        var doc = global.document;
        if (doc) __advanceAnimations(doc, Math.max(0, Number(ms) || 0));
      } catch (e) {}
      return _clockOffset;
    };
    global.__getClockOffset = function () { return _clockOffset; };
    /* Resource-timing entries: the host injects one per subresource this
       pass actually fetched (scripts, in-page fetch/XHR) with real URLs and
       byte sizes. Timing values are 0 — no fabricated timing data, the
       honest representation. MERGE by URL (not replace): action passes
       reuse this ctx, and the old replace wiped the page-load subresources
       after the first scroll — an agent reading the timeline post-action
       saw an empty history. A fresh navigation builds a fresh ctx, which
       resets the timeline like a real page load. Real stats collectors
       reduce() over getEntriesByType('resource') without an initial
       value; an always-empty timeline made that reduce undefined. */
    var __resourceEntries = [];
    var __markEntries = [];
    /* PerformanceEntry hierarchy (W3C Performance Timeline, Level 2).
       Library code gates on instanceof before trusting an entry: api.js's
       resource-timing lookup filters with `d instanceof
       PerformanceResourceTiming`, and with the global undefined that read
       THREW inside its try/catch, so every lookup came back undefined and
       the widget's extraParams carried no apiJsResourceTiming. Chrome's
       entries are all real instances of these classes. */
    function PerformanceEntry() { throw new TypeError("Illegal constructor"); }
    function PerformanceResourceTiming() { throw new TypeError("Illegal constructor"); }
    function PerformanceNavigationTiming() { throw new TypeError("Illegal constructor"); }
    function PerformancePaintTiming() { throw new TypeError("Illegal constructor"); }
    function PerformanceMark() { throw new TypeError("Illegal constructor"); }
    function PerformanceMeasure() { throw new TypeError("Illegal constructor"); }
    [
      [PerformanceResourceTiming, "PerformanceResourceTiming", PerformanceEntry],
      [PerformanceNavigationTiming, "PerformanceNavigationTiming", PerformanceEntry],
      [PerformancePaintTiming, "PerformancePaintTiming", PerformanceEntry],
      [PerformanceMark, "PerformanceMark", PerformanceEntry],
      [PerformanceMeasure, "PerformanceMeasure", PerformanceEntry]
    ].forEach(function (pair) {
      var cls = pair[0], name = pair[1], base = pair[2];
      cls.prototype = Object.create(base.prototype, {
        constructor: { value: cls, configurable: true, writable: true }
      });
      try { Object.defineProperty(cls.prototype, Symbol.toStringTag, { value: name }); } catch (eTag) {}
      __makeNative(cls, name, 0);
      global[name] = cls;
    });
    PerformanceEntry.prototype.toJSON = function () {
      var out = {};
      for (var k in this) {
        if (Object.prototype.hasOwnProperty.call(this, k)) out[k] = this[k];
      }
      return out;
    };
    try { Object.defineProperty(PerformanceEntry.prototype, Symbol.toStringTag, { value: "PerformanceEntry" }); } catch (eTag2) {}
    __makeNative(PerformanceEntry, "PerformanceEntry", 0);
    global.PerformanceEntry = PerformanceEntry;
    function __perfEntry(cls, obj) {
      try { Object.setPrototypeOf(obj, cls.prototype); } catch (eProto) {}
      return obj;
    }
    global.performance = {
      timeOrigin: startTime,
      /* Chrome's performance.now() is a SUB-MILLISECOND float: 100µs
         clamp in normal contexts, ~µs resolution when cross-origin
         isolated. An integer-ms clock is a hard bot tell (the CF
         challenge's timing telemetry reads it). The integer part tracks
         the real wall clock (Date.now()); the fractional part is a
         stable monotonic sequence so consecutive calls advance by small
         realistic amounts (0.1ms steps when not isolated) — a page
         measuring "how long did this take" sees plausible sub-ms
         deltas, exactly like Chrome. */
      now: function () {
        var intMs = (Date.now() - startTime) + _clockOffset;
        var isolated = (typeof globalThis.__wrCrossOriginIsolated === "boolean")
          ? globalThis.__wrCrossOriginIsolated
          : false;
        /* Monotonic sub-ms steps within each wall-clock millisecond:
           the step resets when the integer part advances, so now() is
           strictly non-decreasing (a page timing t1-t0 never sees a
           negative delta). 100µs per step normally, 25µs isolated —
           Chrome's documented clamp policy on both sides. */
        if (globalThis.__wrPerfInt !== intMs) {
          globalThis.__wrPerfInt = intMs;
          globalThis.__wrPerfStep = 0;
        } else {
          var maxStep = isolated ? 39 : 9;
          globalThis.__wrPerfStep = Math.min((globalThis.__wrPerfStep || 0) + 1, maxStep);
        }
        var frac = (globalThis.__wrPerfStep || 0) * (isolated ? 0.025 : 0.1);
        return intMs + frac;
      },
      __setResourceEntries: function (list) {
        try {
          var parsed = (typeof list === "string") ? JSON.parse(list) : list;
          (parsed || []).forEach(function (r) {
            var nm = String(r.url || "");
            var exists = false;
            for (var i = 0; i < __resourceEntries.length; i++) {
              if (__resourceEntries[i].name === nm) { exists = true; break; }
            }
            if (exists) return;
            __resourceEntries.push(__perfEntry(PerformanceResourceTiming, {
              name: nm,
              entryType: "resource",
              initiatorType: String(r.initiatorType || "other"),
              startTime: 0, duration: 0,
              redirectStart: 0, redirectEnd: 0,
              fetchStart: 0, domainLookupStart: 0, domainLookupEnd: 0,
              connectStart: 0, connectEnd: 0, secureConnectionStart: 0,
              requestStart: 0, responseStart: 0, responseEnd: 0,
              transferSize: Number(r.transferSize) || 0,
              encodedBodySize: Number(r.transferSize) || 0,
              decodedBodySize: Number(r.transferSize) || 0,
              nextHopProtocol: "", workerStart: 0
            }));
          });
        } catch (e) {}
      },
      timing: {
        navigationStart: startTime,
        unloadEventStart: 0,
        unloadEventEnd: 0,
        redirectStart: 0,
        redirectEnd: 0,
        fetchStart: startTime + 2,
        domainLookupStart: startTime + 5,
        domainLookupEnd: startTime + 12,
        connectStart: startTime + 12,
        connectEnd: startTime + 35,
        secureConnectionStart: startTime + 18,
        requestStart: startTime + 37,
        responseStart: startTime + 80,
        responseEnd: startTime + 105,
        domLoading: startTime + 108,
        domInteractive: startTime + 135,
        domContentLoadedEventStart: startTime + 140,
        domContentLoadedEventEnd: startTime + 145,
        domComplete: startTime + 148,
        loadEventStart: startTime + 149,
        loadEventEnd: startTime + 150
      },
      getEntries: function () {
        /* Chrome's getEntries() returns EVERY entry type — the navigation
           entry FIRST (a real document always has exactly one), then
           resource/mark/measure entries in order. Returning only the
           resource+mark slices produced an EMPTY list for a freshly
           loaded document with no subresources yet — a shape no real
           Chrome produces, and one the CF widget's VM reads directly
           (its timing telemetry iterates getEntries()). */
        var nav = this.getEntriesByType("navigation");
        return nav.concat(__resourceEntries.slice()).concat(__markEntries);
      },
      getEntriesByType: function (t) {
        if (t === "resource") return __resourceEntries.slice();
        if (t === "mark") return __markEntries.filter(function (e) { return e.entryType === "mark"; });
        if (t === "measure") return __markEntries.filter(function (e) { return e.entryType === "measure"; });
        /* Real Chrome ALWAYS has exactly ONE navigation entry per page load
           (PerformanceNavigationTiming) and two paint entries after first
           paint. Their ABSENCE is a hard fake-browser tell — Cloudflare's
           challenge telemetry reads both. Synthesized with realistic
           values scaled by document size (deterministic per page), with
           fractional times like Chrome's sub-ms precision. */
        if (t === "navigation") {
          if (!this.__wrNavEntry) {
            var docLen = 0;
            try { docLen = (global.document && global.document.documentElement) ? String(global.document.documentElement.innerHTML || "").length : 0; } catch (eNav) {}
            var resp = 80 + (docLen % 400);
            var dcl = resp + 60 + (docLen % 200);
            var load = dcl + 40 + (docLen % 150);
            this.__wrNavEntry = __perfEntry(PerformanceNavigationTiming, {
              name: (global.location ? global.location.href : ""),
              entryType: "navigation",
              startTime: 0,
              duration: load + 5.4,
              initiatorType: "navigation",
              nextHopProtocol: "h2",
              renderBlockingStatus: "non-blocking",
              type: "navigate",
              redirectCount: 0,
              unloadEventStart: 0, unloadEventEnd: 0,
              fetchStart: 4.2,
              domainLookupStart: 4.2, domainLookupEnd: 24.7,
              connectStart: 24.7, connectEnd: 55.1,
              secureConnectionStart: 31.3,
              requestStart: 55.3, responseStart: resp + 55.3, responseEnd: resp + 79.8,
              transferSize: docLen + 1180, encodedBodySize: docLen + 900, decodedBodySize: docLen + 920,
              domInteractive: dcl - 10.2,
              domContentLoadedEventStart: dcl, domContentLoadedEventEnd: dcl + 4.8,
              domComplete: load, loadEventStart: load, loadEventEnd: load + 3.1,
              serverTiming: []
            });
          }
          return [this.__wrNavEntry];
        }
        if (t === "paint") {
          if (!this.__wrPaintEntries) {
            var d0 = (this.__wrNavEntry && this.__wrNavEntry.responseEnd) ? this.__wrNavEntry.responseEnd : 100;
            this.__wrPaintEntries = [
              __perfEntry(PerformancePaintTiming, { name: "first-paint", entryType: "paint", startTime: d0 + 18.7, duration: 0 }),
              __perfEntry(PerformancePaintTiming, { name: "first-contentful-paint", entryType: "paint", startTime: d0 + 21.3, duration: 0 })
            ];
          }
          return this.__wrPaintEntries.slice();
        }
        return [];
      },
      getEntriesByName: function (n, t) {
        return (__resourceEntries.concat(__markEntries)).filter(function (e) {
          return e.name === String(n) && (!t || t === e.entryType);
        });
      },
      mark: function (name) {
        var mk = __perfEntry(PerformanceMark, { name: String(name || ""), entryType: "mark", startTime: this.now(), duration: 0 });
        __markEntries.push(mk);
        return mk;
      },
      /* User Timing Level 2 clearers. mark/measure existed without them, and a
         challenge widget's payload-timing helper calls
         performance.clearMarks(name) UNGUARDED between building and sending its
         result — a bare TypeError there, from an API every real browser has,
         is exactly the kind of fault that looks like a detection and is just a
         missing spec surface. With a name, only that entry goes; without, all
         of that type do. Returns undefined, per spec. */
      clearMarks: function (name) {
        if (name === undefined) {
          __markEntries.length = 0;
        } else {
          var n = String(name);
          __markEntries = __markEntries.filter(function (e) { return !(e.entryType === "mark" && e.name === n); });
        }
        return undefined;
      },
      clearMeasures: function (name) {
        if (name === undefined) {
          __markEntries.length = 0;
        } else {
          var n2 = String(name);
          __markEntries = __markEntries.filter(function (e) { return !(e.entryType === "measure" && e.name === n2); });
        }
        return undefined;
      },
      clearResourceTimings: function () {
        __resourceEntries.length = 0;
        return undefined;
      },
      measure: function (name) {
        var ms = __perfEntry(PerformanceMeasure, { name: String(name || ""), entryType: "measure", startTime: 0, duration: 0 });
        __markEntries.push(ms);
        return ms;
      }
    };
    /* performance.memory — real Chrome ships it (deprecated but present),
       and Cloudflare's challenge probes it. The host publishes the engine's
       ACTUAL heap envelope as __WR_HEAP at boot; without that figure we
       leave the property absent rather than invent one. */
    if (globalThis.__WR_HEAP) {
      try {
        Object.defineProperty(global.performance, "memory", {
          get: function () { return globalThis.__WR_HEAP; },
          configurable: true, enumerable: true
        });
      } catch (eMem) {}
    }
    /* Cross-origin-isolated pages expose the memory measure API
       (Chrome gates it behind COOP+COEP; the seam set the flag from the
       real response headers BEFORE this load). */
    if (typeof _crossOriginIsolated !== 'undefined' && _crossOriginIsolated) {
      __defineMeasureUserAgentSpecificMemory(global.performance);
    }
    if (!global.location || global.location.href === "about:blank") {
      try {
        var initialParsed = new URL(href || "about:blank");
        var _loc = {};
        /* location.ancestorOrigins — Chrome exposes a DOMStringList of
           ancestor origins (EMPTY for a top-level document, length 0).
           Undefined here was a non-Chrome tell (the chl_page audit
           reads it). */
        try {
          var _ancList = {
            length: 0,
            item: function () { return null; },
            contains: function () { return false; }
          };
          try { Object.defineProperty(_ancList, Symbol.toStringTag, { value: "DOMStringList" }); } catch (eAnc) {}
          Object.defineProperty(_loc, "ancestorOrigins", {
            get: function () { return _ancList; },
            configurable: true
          });
        } catch (eAnc2) {}
        var _locHref = initialParsed.href;
        function _updateLocationProps(p) {
          _locHref = p.href;
          _loc.origin = p.origin;
          _loc.protocol = p.protocol;
          _loc.host = p.host;
          _loc.hostname = p.hostname;
          _loc.port = p.port;
          _loc.pathname = p.pathname;
          _loc.search = p.search;
          _loc.hash = p.hash;
          _loc.searchParams = p.searchParams;
        }
        function _navigate(target) {
          if (!target) return;
          var targetStr = String(target);
          try {
            var res = new URL(targetStr, _locHref || href || "about:blank");
            _updateLocationProps(res);
            global.__WR_NAVIGATED = res.href;
          } catch (e) {
            _locHref = targetStr;
            global.__WR_NAVIGATED = targetStr;
          }
        }
        _updateLocationProps(initialParsed);
        _loc.toString = function () { return _locHref; };
        _loc.assign = function (u) { _navigate(u); };
        _loc.replace = function (u) { _navigate(u); };
        _loc.reload = function () { _navigate(_locHref); };
        Object.defineProperty(_loc, "href", {
          get: function () { return _locHref; },
          set: function (u) { _navigate(u); },
          configurable: true,
          enumerable: true
        });
        global._updateLocationQuietly = function (u) {
          try {
            var p = new URL(String(u || ""), _locHref || href || "about:blank");
            _updateLocationProps(p);
          } catch (e) {}
        };
        Object.defineProperty(global, "location", {
          get: function () { return _loc; },
          set: function (u) {
            if (typeof u === "string") _navigate(u);
            else if (u && typeof u === "object") _loc = u;
          },
          configurable: true,
          enumerable: true
        });
        doc.location = _loc;
      } catch (e) {}
    }
    /* Location truth: EVERY __load updates the realm's location to the
       document's real URL. The install block above runs once (first
       load); without this update a cross-origin navigation left the
       realm reporting the OLD origin — breaking every origin-scoped
       surface (per-origin key vault, storage partitioning checks,
       postMessage target-origin resolution). */
    if (href) {
      try {
        if (typeof global._updateLocationQuietly === "function") {
          global._updateLocationQuietly(href);
        }
      } catch (e) {}
    }
    /* window.origin is the document origin (HTML spec). It is not
       location.origin under another name on the window object; scripts
       read `window.origin` directly. */
    Object.defineProperty(global, "origin", {
      get: function () {
        try { return (global.location && global.location.origin) || ""; } catch (e) { return ""; }
      },
      configurable: true
    });
    global.Node = Node;
    global.Element = Element;
    global.HTMLElement = Element;
    global.Text = Text;
    global.Document = Document;
    global.HTMLCollection = HTMLCollection;
    __makeNative(HTMLCollection, "HTMLCollection", 0);
    __cloakObject(HTMLCollection.prototype, { item: 1, namedItem: 1 });
    global.SVGElement = Element;

    function DOMParser() {}
    DOMParser.prototype.parseFromString = function (str, mime) {
      var doc = new Document();
      var decoded = String(str || "")
        .replace(/&amp;/g, "&")
        .replace(/&lt;/g, "<")
        .replace(/&gt;/g, ">")
        .replace(/&quot;/g, '"')
        .replace(/&#39;/g, "'")
        .replace(/&apos;/g, "'");
      var htmlNode = new Element("html");
      var body = new Element("body");
      htmlNode.appendChild(body);
      body.appendChild(new Text(decoded));
      doc.appendChild(htmlNode);
      doc.documentElement = htmlNode;
      doc.body = body;
      return doc;
    };
    global.FormData = FormData;
    global.__serializeFormData = __serializeFormData;
    global.DOMParser = DOMParser;
    /* T12-D1: the event-trust secret (defined at IIFE top — see the file
       head). ALL internal trusted-event sites carry it; page
       `isTrusted:true` / `__trusted:true` inits are IGNORED (spec:
       isTrusted is set by the platform, and this engine's platform is the
       host lane). */
    global.Event = function (type, init) {
      this.type = type;
      this.bubbles = !!(init && init.bubbles);
      this.cancelable = !!(init && init.cancelable);
      this.defaultPrevented = false;
      this.target = null;
      var trusted = !!(init && init.__trusted === __HOST_TOKEN);
      Object.defineProperty(this, "isTrusted", {
        value: trusted,
        writable: false,
        configurable: false
      });
      /* Real propagation control (Phase 0 event-model upgrade):
         preventDefault respects cancelable; stopPropagation halts the
         node walk; stopImmediatePropagation halts everything after. */
      this.preventDefault = function () {
        if (this.cancelable) this.defaultPrevented = true;
      };
      this.__stopped = false;
      this.__stoppedImmediate = false;
      this.stopPropagation = function () { this.__stopped = true; };
      this.stopImmediatePropagation = function () { this.__stopped = true; this.__stoppedImmediate = true; };
      // Copy every remaining init field onto the event. Mouse handlers read
      // clientX/clientY/buttons to work out a drag, and dropping those made
      // every drag arrive as a click at (0, 0).
      if (init && typeof init === "object") {
        for (var key in init) {
          if (key === "bubbles" || key === "cancelable" || key === "isTrusted" || key === "__trusted") continue;
          if (!Object.prototype.hasOwnProperty.call(this, key)) {
            try { this[key] = init[key]; } catch (e) {}
          }
        }
      }
    };
    global.CustomEvent = global.Event;

    global.UIEvent = function (type, init) {
      global.Event.call(this, type, init);
      this.detail = (init && init.detail) || 0;
      this.view = (init && init.view) || global;
    };
    global.UIEvent.prototype = Object.create(global.Event.prototype);

    global.MouseEvent = function (type, init) {
      global.UIEvent.call(this, type, init);
      init = init || {};
      this.screenX = init.screenX || 0;
      this.screenY = init.screenY || 0;
      this.clientX = init.clientX || 0;
      this.clientY = init.clientY || 0;
      this.pageX = init.pageX || this.clientX;
      this.pageY = init.pageY || this.clientY;
      this.ctrlKey = !!init.ctrlKey;
      this.shiftKey = !!init.shiftKey;
      this.altKey = !!init.altKey;
      this.metaKey = !!init.metaKey;
      this.button = init.button || 0;
      this.buttons = init.buttons !== undefined ? init.buttons : (type === "mousedown" ? 1 : 0);
      this.relatedTarget = init.relatedTarget || null;
    };
    global.MouseEvent.prototype = Object.create(global.UIEvent.prototype);

    global.PointerEvent = function (type, init) {
      global.MouseEvent.call(this, type, init);
      init = init || {};
      this.pointerId = init.pointerId !== undefined ? init.pointerId : 1;
      this.width = init.width || 1;
      this.height = init.height || 1;
      this.pressure = init.pressure !== undefined ? init.pressure : (this.buttons ? 0.5 : 0);
      this.tangentialPressure = init.tangentialPressure || 0;
      this.tiltX = init.tiltX || 0;
      this.tiltY = init.tiltY || 0;
      this.twist = init.twist || 0;
      this.pointerType = init.pointerType || "mouse";
      this.isPrimary = init.isPrimary !== undefined ? !!init.isPrimary : true;
    };
    global.PointerEvent.prototype = Object.create(global.MouseEvent.prototype);

    global.FocusEvent = function (type, init) {
      global.UIEvent.call(this, type, init);
      init = init || {};
      this.relatedTarget = init.relatedTarget || null;
    };
    global.FocusEvent.prototype = Object.create(global.UIEvent.prototype);

    global.KeyboardEvent = function (type, init) {
      global.UIEvent.call(this, type, init);
      init = init || {};
      this.key = init.key || "";
      this.code = init.code || "";
      this.location = init.location || 0;
      this.ctrlKey = !!init.ctrlKey;
      this.shiftKey = !!init.shiftKey;
      this.altKey = !!init.altKey;
      this.metaKey = !!init.metaKey;
      this.repeat = !!init.repeat;
      this.isComposing = !!init.isComposing;
      var kc = init.keyCode || (this.key ? this.key.charCodeAt(0) : 0);
      this.keyCode = kc;
      this.which = init.which || kc;
      this.charCode = init.charCode || (type === "keypress" ? kc : 0);
    };
    global.KeyboardEvent.prototype = Object.create(global.UIEvent.prototype);

    global.MessageEvent = function (type, init) {
      global.Event.call(this, type, init);
      this.type = type || "message";
      this.data = init && init.data;
      this.origin = (init && init.origin) || "";
      this.lastEventId = (init && init.lastEventId) || "";
      /* Port deliveries pass source:null. A missing source on a window
         message still falls back to parent; an explicit null must stay null,
         or a port handler treats the event as a cross-window message and
         drops it. */
      this.source = (init && Object.prototype.hasOwnProperty.call(init, "source"))
        ? init.source
        : (global.parent || global);
      this.ports = (init && init.ports) || [];
    };
    global.MessageEvent.prototype = Object.create(global.Event.prototype);

    /* WheelEvent: the wheel dispatcher used to fall back to a generic Event;
       instanceof checks and delta fields now match a real browser. */
    global.WheelEvent = function (type, init) {
      global.UIEvent.call(this, type, init);
      init = init || {};
      this.deltaX = init.deltaX || 0;
      this.deltaY = init.deltaY || 0;
      this.deltaZ = init.deltaZ || 0;
      this.deltaMode = init.deltaMode || 0;
      this.ctrlKey = !!init.ctrlKey;
      this.shiftKey = !!init.shiftKey;
      this.altKey = !!init.altKey;
      this.metaKey = !!init.metaKey;
    };
    global.WheelEvent.prototype = Object.create(global.UIEvent.prototype);

    /* StorageEvent: fired on OTHER same-origin tabs when localStorage
       changes (host broadcast). Carries the spec surface: key, oldValue,
       newValue, url, storageArea. */
    global.StorageEvent = function (type, init) {
      global.Event.call(this, type, init);
      init = init || {};
      this.key = init.key === undefined ? null : init.key;
      this.oldValue = init.oldValue === undefined ? null : init.oldValue;
      this.newValue = init.newValue === undefined ? null : init.newValue;
      this.url = init.url === undefined ? "" : String(init.url);
      this.storageArea = init.storageArea === undefined ? null : init.storageArea;
    };
    global.StorageEvent.prototype = Object.create(global.Event.prototype);

    /* InputEvent: typing used to deliver generic Events with data/inputType
       bolted on; now the class exists for instanceof and feature checks. */
    global.InputEvent = function (type, init) {
      global.UIEvent.call(this, type, init);
      init = init || {};
      this.data = init.data !== undefined ? init.data : null;
      this.isComposing = !!init.isComposing;
      this.inputType = init.inputType || "";
      this.dataTransfer = init.dataTransfer || null;
    };
    global.InputEvent.prototype = Object.create(global.UIEvent.prototype);

    /* SubmitEvent: form submissions carried a generic Event; the class (and
       submitter) now exist like a real browser. */
    global.SubmitEvent = function (type, init) {
      global.Event.call(this, type, init);
      this.submitter = (init && init.submitter) || null;
    };
    global.SubmitEvent.prototype = Object.create(global.Event.prototype);

    /* DataTransfer + DragEvent: native HTML5 drag & drop needs a real
       dataTransfer the dragstart handler can write into and the drop handler
       reads back. Previously both classes were undefined and any
       draggable=true flow crashed.
       dropEffect/effectAllowed are validated accessors with the spec's
       phase model: effectAllowed is settable only in dragstart (a standalone
       DataTransfer is unrestricted), dropEffect only while negotiating the
       drop target (dragenter/dragover) — during negotiation a value outside
       effectAllowed's allowed set is IGNORED (Blink parity), and invalid
       values never change the attribute. The drag operation itself is
       negotiated in __executeDrag (default per effectAllowed, handler
       override, drop only when the operation is not "none"). */
    var __EA_CANON = {
      "none": "none", "copy": "copy", "copylink": "copyLink", "copymove": "copyMove",
      "link": "link", "linkmove": "linkMove", "move": "move", "all": "all",
      "uninitialized": "uninitialized"
    };
    var __DE_CANON = { "none": "none", "copy": "copy", "link": "link", "move": "move" };
    /* Is `effect` permitted by effectAllowed's allowed-operations set? */
    global.__effectPermits = function __effectPermits(allowed, effect) {
      var a = String(allowed || "uninitialized").toLowerCase();
      var e = String(effect || "none").toLowerCase();
      if (e === "none") return true;
      switch (a) {
        case "none": return false;
        case "copy": return e === "copy";
        case "link": return e === "link";
        case "move": return e === "move";
        case "copylink": return e === "copy" || e === "link";
        case "copymove": return e === "copy" || e === "move";
        case "linkmove": return e === "link" || e === "move";
        default: return e === "copy" || e === "link" || e === "move";
      }
    }
    /* The user agent's default dropEffect for dragenter/dragover, from the
       source's declared effectAllowed (spec processing model). */
    global.__defaultDropEffect = function __defaultDropEffect(allowed) {
      var a = String(allowed || "uninitialized").toLowerCase();
      if (a === "none") return "none";
      if (a === "link" || a === "linkmove") return "link";
      if (a === "move") return "move";
      return "copy";
    }
    global.DataTransfer = function () {
      this.__data = {};
      this.types = [];
      this.items = [];
      this.__dropEffect = "none";
      this.__effectAllowed = "uninitialized";
      /* Lifecycle phase the drag engine sets on THIS transfer: null
         (standalone new DataTransfer()), "dragstart", "negotiate"
         (dragenter/dragover), "drop", "dragend". */
      this.__phase = null;
    };
    Object.defineProperty(global.DataTransfer.prototype, "dropEffect", {
      get: function () { return this.__dropEffect; },
      set: function (v) {
        var canon = __DE_CANON[String(v).toLowerCase()];
        /* Invalid values are ignored (attribute unchanged), per spec. */
        if (!canon) return;
        /* The source does not choose the operation: sets during dragstart and
           dragend are ignored. During negotiation the value must also be
           permitted by effectAllowed. A standalone DataTransfer (no drag)
           accepts any valid value. */
        if (this.__phase === "dragstart" || this.__phase === "dragend") return;
        if (this.__phase === "negotiate" && !__effectPermits(this.__effectAllowed, canon)) return;
        this.__dropEffect = canon;
      },
      configurable: true,
      enumerable: true
    });
    Object.defineProperty(global.DataTransfer.prototype, "effectAllowed", {
      get: function () { return this.__effectAllowed; },
      set: function (v) {
        var canon = __EA_CANON[String(v).toLowerCase()];
        /* Invalid values leave the attribute unchanged, per spec. */
        if (!canon) return;
        /* Only the dragstart handler may declare the allowed effects; a
           standalone DataTransfer is unrestricted. */
        if (this.__phase === "negotiate" || this.__phase === "drop" || this.__phase === "dragend") return;
        this.__effectAllowed = canon;
      },
      configurable: true,
      enumerable: true
    });
    global.DataTransfer.prototype.setData = function (type, value) {
      /* Spec: the type is converted to ASCII lowercase. */
      type = String(type).toLowerCase();
      this.__data[type] = String(value);
      this.types = Object.keys(this.__data);
    };
    global.DataTransfer.prototype.getData = function (type) {
      /* Spec: the type is converted to ASCII lowercase. */
      type = String(type).toLowerCase();
      return Object.prototype.hasOwnProperty.call(this.__data, type) ? this.__data[type] : "";
    };
    global.DataTransfer.prototype.hasData = function (type) {
      return Object.prototype.hasOwnProperty.call(this.__data, String(type).toLowerCase());
    };
    global.DataTransfer.prototype.clearData = function (type) {
      if (type === undefined) { this.__data = {}; }
      else { delete this.__data[String(type).toLowerCase()]; }
      this.types = Object.keys(this.__data);
    };
    global.DataTransfer.prototype.setDragImage = function () {};
    Object.defineProperty(global.DataTransfer.prototype, "files", {
      get: function () { return []; },
      configurable: true
    });
    global.DragEvent = function (type, init) {
      global.MouseEvent.call(this, type, init);
      this.dataTransfer = (init && init.dataTransfer) || null;
    };
    global.DragEvent.prototype = Object.create(global.MouseEvent.prototype);

    function Range() {
      this.startContainer = null;
      this.startOffset = 0;
      this.endContainer = null;
      this.endOffset = 0;
      this.collapsed = true;
      this.commonAncestorContainer = null;
    }
    Range.prototype.setStart = function (node, offset) {
      this.startContainer = node;
      this.startOffset = offset || 0;
      if (!this.endContainer) { this.endContainer = node; this.endOffset = this.startOffset; }
      this.collapsed = (this.startContainer === this.endContainer && this.startOffset === this.endOffset);
      this.commonAncestorContainer = node;
    };
    Range.prototype.setEnd = function (node, offset) {
      this.endContainer = node;
      this.endOffset = offset || 0;
      if (!this.startContainer) { this.startContainer = node; this.startOffset = this.endOffset; }
      this.collapsed = (this.startContainer === this.endContainer && this.startOffset === this.endOffset);
    };
    Range.prototype.selectNode = function (node) {
      this.startContainer = node.parentNode || node;
      this.startOffset = 0;
      this.endContainer = node.parentNode || node;
      this.endOffset = 1;
      this.collapsed = false;
      this.commonAncestorContainer = this.startContainer;
    };
    Range.prototype.selectNodeContents = function (node) {
      this.startContainer = node;
      this.startOffset = 0;
      this.endContainer = node;
      this.endOffset = (node.childNodes ? node.childNodes.length : 0);
      this.collapsed = false;
      this.commonAncestorContainer = node;
    };
    Range.prototype.collapse = function (toStart) {
      if (toStart) { this.endContainer = this.startContainer; this.endOffset = this.startOffset; }
      else { this.startContainer = this.endContainer; this.startOffset = this.endOffset; }
      this.collapsed = true;
    };
    Range.prototype.cloneRange = function () {
      var r = new Range();
      r.startContainer = this.startContainer;
      r.startOffset = this.startOffset;
      r.endContainer = this.endContainer;
      r.endOffset = this.endOffset;
      r.collapsed = this.collapsed;
      r.commonAncestorContainer = this.commonAncestorContainer;
      return r;
    };
    Range.prototype.getBoundingClientRect = function () {
      if (this.startContainer && typeof this.startContainer.getBoundingClientRect === "function") {
        return this.startContainer.getBoundingClientRect();
      }
      return { x: 0, y: 0, top: 0, left: 0, bottom: 0, right: 0, width: 0, height: 0 };
    };
    Range.prototype.getClientRects = function () {
      return [this.getBoundingClientRect()];
    };
    /* Minimal selection text: substring for text-node containers, whole
       children between the offsets for element containers. Disclosed:
       no cross-container traversal, no caret geometry. */
    Range.prototype.toString = function () {
      if (!this.startContainer) return "";
      if (this.startContainer.nodeType === 3) {
        var data = String(this.startContainer.data || "");
        var end = this.endContainer === this.startContainer ? this.endOffset : data.length;
        return data.substring(this.startOffset, end);
      }
      var out = "";
      var nodes = this.startContainer.childNodes || [];
      var endAt = this.endContainer === this.startContainer ? this.endOffset : nodes.length;
      for (var i = this.startOffset; i < nodes.length && i < endAt; i++) {
        out += nodes[i].textContent || "";
      }
      return out;
    };
    Range.prototype.deleteContents = function () {
      if (!this.startContainer || this.startContainer.nodeType === 3) return;
      var nodes = this.startContainer.childNodes || [];
      var endAt = this.endContainer === this.startContainer ? this.endOffset : nodes.length;
      var toRemove = [];
      for (var i = this.startOffset; i < nodes.length && i < endAt; i++) {
        toRemove.push(nodes[i]);
      }
      for (var j = 0; j < toRemove.length; j++) {
        try { this.startContainer.removeChild(toRemove[j]); } catch (e) {}
      }
      this.endContainer = this.endOffset = this.startOffset;
      this.collapsed = true;
    };
    global.Range = Range;

    /* L7: selectionchange fires on the DOCUMENT (spec), never on the element.
       Editors and agent tooling observe it there; the focused element's
       selection is what changed. */
    function __notifySelectionChange() {
      try {
        var doc = global.document;
        if (!doc || typeof doc.dispatchEvent !== "function") return;
        var ev = new global.Event("selectionchange", { bubbles: false, cancelable: false });
        doc.dispatchEvent(ev);
      } catch (e) {}
    }
    /* Which elements expose selectionStart/End: single-line text inputs and
       textareas (spec HTMLInputElement/HTMLTextAreaElement surface). */
    function __isTextEditable(el) {
      var t = (el && el.nodeName || "").toLowerCase();
      if (t === "textarea") return true;
      if (t === "input") {
        var ty = ((el.getAttribute && el.getAttribute("type")) || "text").toLowerCase();
        return ty === "text" || ty === "search" || ty === "url" || ty === "tel" ||
               ty === "password" || ty === "email" || ty === "";
      }
      return false;
    }
    /* The caret offset for any focusable text container: fields keep
       _selStart/_selEnd (spec model), contenteditable keeps _caretOffset
       (minimal caret — no caret geometry, disclosed). */
    function __caretOffsetOf(el) {
      if (!el) return 0;
      if (__isTextEditable(el)) {
        return el._selStart != null ? el._selStart : String(el.value || "").length;
      }
      if (el._caretOffset != null) return el._caretOffset;
      return String(el.textContent || "").length;
    }
    /* Reflect the focused element's caret as the document selection (a
       collapsed range), the way real engines expose it to getSelection(). */
    function __syncDocumentSelection(el) {
      try {
        var sel = global.getSelection();
        if (!sel || typeof Range === "undefined") return;
        var off = __caretOffsetOf(el);
        var r = new Range();
        r.setStart(el, off);
        r.setEnd(el, off);
        sel._ranges = [r];
        sel._anchorNode = sel._focusNode = el;
        sel._anchorOffset = sel._focusOffset = off;
      } catch (e) {}
    }
    /* Insert text at the caret (replacing an active selection first) or
       delete one char / the selection backward. Used by __pressKey's
       enter / backspace / space handling and by caret-aware typing. */
    function __insertAtCaret(el, str) {
      if (!el) return null;
      if (__isTextEditable(el)) {
        var before = el._selStart != null ? el._selStart : String(el.value || "").length;
        var after = el._selEnd != null ? el._selEnd : before;
        var val = String(el.value || "");
        el.value = val.slice(0, before) + str + val.slice(after);
        el._selStart = el._selEnd = before + str.length;
        __notifySelectionChange();
        return el.value;
      }
      if (el.isContentEditable) {
        var off = __caretOffsetOf(el);
        var tv = String(el.textContent || "");
        el.textContent = tv.slice(0, off) + str + tv.slice(off);
        el._caretOffset = off + str.length;
        __notifySelectionChange();
        return el.textContent;
      }
      return null;
    }
    function __deleteBackwardAtCaret(el) {
      if (!el) return null;
      if (__isTextEditable(el)) {
        var start = el._selStart != null ? el._selStart : String(el.value || "").length;
        var end = el._selEnd != null ? el._selEnd : start;
        var val = String(el.value || "");
        var nv;
        if (end > start) {
          nv = val.slice(0, start) + val.slice(end);
          el._selStart = el._selEnd = start;
        } else if (start > 0) {
          nv = val.slice(0, start - 1) + val.slice(start);
          el._selStart = el._selEnd = start - 1;
        } else {
          nv = val;
        }
        el.value = nv;
        __notifySelectionChange();
        return nv;
      }
      if (el.isContentEditable) {
        var off = __caretOffsetOf(el);
        var tv = String(el.textContent || "");
        el.textContent = off > 0 ? tv.slice(0, off - 1) + tv.slice(off) : tv;
        el._caretOffset = Math.max(0, off - 1);
        __notifySelectionChange();
        return el.textContent;
      }
      return null;
    }

    /* The caret helpers are declared in this nested scope; the property
       accessors (Element.prototype.selectionStart at ~line 1519) and the
       action lanes (__dispatchTypeSequence, __pressKey) live in the outer
       IIFE scope and reach these through `global` — bare-identifier
       resolution finds them at call time (global === the real global object:
       this IIFE is invoked with top-level `this`). */
    global.__isTextEditable = __isTextEditable;
    global.__caretOffsetOf = __caretOffsetOf;
    global.__notifySelectionChange = __notifySelectionChange;
    global.__syncDocumentSelection = __syncDocumentSelection;
    global.__insertAtCaret = __insertAtCaret;
    global.__deleteBackwardAtCaret = __deleteBackwardAtCaret;

    function Selection() {
      this._ranges = [];
      this._anchorNode = null;
      this._focusNode = null;
      this._anchorOffset = 0;
      this._focusOffset = 0;
    }
    Object.defineProperty(Selection.prototype, "rangeCount", {
      get: function () { return this._ranges.length; }
    });
    Object.defineProperty(Selection.prototype, "anchorNode", {
      get: function () { return this._anchorNode; }
    });
    Object.defineProperty(Selection.prototype, "focusNode", {
      get: function () { return this._focusNode; }
    });
    Object.defineProperty(Selection.prototype, "anchorOffset", {
      get: function () { return this._anchorOffset; }
    });
    Object.defineProperty(Selection.prototype, "focusOffset", {
      get: function () { return this._focusOffset; }
    });
    Object.defineProperty(Selection.prototype, "isCollapsed", {
      get: function () {
        if (!this._ranges.length) return true;
        var r = this._ranges[this._ranges.length - 1];
        return !!(r.collapsed);
      }
    });
    Selection.prototype.getRangeAt = function (i) { return this._ranges[i] || null; };
    Selection.prototype.addRange = function (r) {
      /* Spec: addRange REPLACES the range set (it is not an append). */
      this._ranges = [r];
      this._anchorNode = r.startContainer;
      this._focusNode = r.endContainer;
      this._anchorOffset = r.startOffset;
      this._focusOffset = r.endOffset;
    };
    Selection.prototype.removeRange = function (r) {
      var idx = this._ranges.indexOf(r);
      if (idx >= 0) {
        this._ranges.splice(idx, 1);
        if (!this._ranges.length) { this._anchorNode = null; this._focusNode = null; }
        else {
          var last = this._ranges[this._ranges.length - 1];
          this._anchorNode = last.startContainer;
          this._focusNode = last.endContainer;
          this._anchorOffset = last.startOffset;
          this._focusOffset = last.endOffset;
        }
      }
    };
    Selection.prototype.removeAllRanges = function () {
      this._ranges = [];
      this._anchorNode = null;
      this._focusNode = null;
      this._anchorOffset = 0;
      this._focusOffset = 0;
    };
    Selection.prototype.collapse = function (node, offset) {
      if (node == null) {
        this.removeAllRanges();
        return;
      }
      var r = new Range();
      r.setStart(node, offset || 0);
      r.setEnd(node, offset || 0);
      this._ranges = [r];
      this._anchorNode = this._focusNode = node;
      this._anchorOffset = this._focusOffset = offset || 0;
      __notifySelectionChange();
    };
    Selection.prototype.selectAllChildren = function (node) {
      var r = new Range();
      r.selectNodeContents(node);
      this._ranges = [r];
      this._anchorNode = this._focusNode = node;
      this._anchorOffset = 0;
      this._focusOffset = r.endOffset;
      __notifySelectionChange();
    };
    Selection.prototype.toString = function () {
      if (!this._ranges.length) return "";
      var r = this._ranges[this._ranges.length - 1];
      return typeof r.toString === "function" ? r.toString() : "";
    };
    var currentSelection = new Selection();
    global.Selection = Selection;
    global.getSelection = function () { return currentSelection; };

    global.EventTarget = function () {};
    var windowListeners = {};
    global.addEventListener = function (type, fn) {
      type = String(type);
      if (!windowListeners[type]) windowListeners[type] = [];
      windowListeners[type].push(fn);
    };
    global.removeEventListener = function (type, fn) {
      var listeners = windowListeners[String(type)] || [];
      var index = listeners.indexOf(fn);
      if (index >= 0) listeners.splice(index, 1);
    };
    /* Introspection: without it an agent can only observe that a page did not
       react to an event, never which handler declined it or why. */
    global.__WR_windowListeners = function (type) {
      return (windowListeners[String(type)] || []).slice();
    };
    global.dispatchEvent = function (event) {
      var origCall = Function.prototype.call;
      if (event && event.type === "message") {
        Function.prototype.call = function () {
          try { return origCall.apply(this, arguments); }
          catch (err) {
            globalThis.__WR_INNER_THROWS = globalThis.__WR_INNER_THROWS || [];
            if (globalThis.__WR_INNER_THROWS.length < 6) {
              globalThis.__WR_INNER_THROWS.push(
                String((err && err.message) || err).slice(0, 180)
                + " |this=" + String(this && this.constructor && this.constructor.name)
                + " |args=" + (function(){ try { return Array.prototype.map.call(arguments, function(a){ return String(a).slice(0, 60); }).join(","); } catch (je) { return ""; } })()
              );
            }
            throw err;
          }
        };
      }
      (windowListeners[event.type] || []).slice().forEach(function (fn) {
        try {
          var ret = fn.call(global, event);
          if (event && event.type === "message") {
            globalThis.__WR_MSG_RETURNS = globalThis.__WR_MSG_RETURNS || [];
            if (globalThis.__WR_MSG_RETURNS.length < 8) {
              globalThis.__WR_MSG_RETURNS.push({
                ret: ret == null ? String(ret) : typeof ret,
                post: !!(ret && ret.postMessage)
              });
            }
          }
        } catch (e) {
          /* A throwing window listener is reported, not swallowed. Silent
             suppression hid a real reCAPTCHA handshake failure: the parent's
             message handler threw and the anchor waited forever. */
          try {
            globalThis.__WR_EVENT_ERRORS = globalThis.__WR_EVENT_ERRORS || [];
            globalThis.__WR_EVENT_ERRORS.push(
              String(event && event.type) + ": " + String((e && e.message) || e)
              + " |fn=" + String(fn).slice(0, 240)
              + " |data=" + (function(){ try { return JSON.stringify(event && event.data).slice(0, 240); } catch (je) { return String(event && event.data).slice(0, 120); } })()
              /* 4 frames used to be enough to see the page's own code, but a
                 bytecode VM throws from inside its own interpreter: the useful
                 frame is 6-12 levels down, so keep 14 (bounded, capped). */
              + " |stack=" + String((e && e.stack) || "").split("\n").slice(0, 14).join(" @ ").slice(0, 1800)
            );
          } catch (_) {}
        }
      });
      if (event && event.type === "message") Function.prototype.call = origCall;
      return true;
    };
    /* postMessage's second argument is either a targetOrigin string or a
     WindowPostMessageOptions bag. ReCAPTCHA passes the bag form, which used
     to stringify to "[object Object]" and made every target message fail the
     origin check. Spec: an options bag without targetOrigin defaults to "/". */

  global.postMessage = function (data, origin, transfer) {
      var t = __wrExtractTransfer(origin, transfer);
      var targetOrigin = t.bag ? __resolveTargetOrigin(t.bag) : __resolveTargetOrigin(origin);
      var senderOrigin = (global.location && global.location.origin) || "";
      var msgData = __wrWireEncode(data);
      var portsMeta = t.ports.length ? JSON.stringify(__wrPrepareOutPorts(t.ports, false)) : "[]";
      if (typeof host_post_message === "function") {
        host_post_message(msgData, targetOrigin, "self", senderOrigin, portsMeta);
      }
      if (targetOrigin !== "*" && targetOrigin !== "/" && targetOrigin !== senderOrigin) {
        return;
      }
      /* Self lane: the transferred ends stay in this realm, so the event
         carries the LIVE port objects (a real browser hands the receiver a
         fresh working end bound to the same channel; keeping the original
         operational is the same-realm equivalent). The anchor's loopback
         handshake receiver posts through exactly this end. */
      Promise.resolve().then(function () {
        global.dispatchEvent(new global.MessageEvent("message", {
          data: data,
          origin: senderOrigin,
          source: global,
          ports: t.ports.filter(function (p) { return p instanceof MessagePort; }),
          isTrusted: true,
          __trusted: __HOST_TOKEN
        }));
      });
    };
    /* `parent` is the postMessage bridge ONLY inside a child frame realm.
       On a top-level document the spec says `window.parent === window`, and
       ours returned the bridge object — a one-line tell that also contradicted
       our own `top`/`frameElement` values. Frame realms set __WR_IS_FRAME at
       boot; everything else is top-level. */
    var __wrParentBridge = {
      postMessage: function (data, origin, transfer) {
        var t = __wrExtractTransfer(origin, transfer);
        var targetOrigin = t.bag ? __resolveTargetOrigin(t.bag) : __resolveTargetOrigin(origin);
        var senderOrigin = (global.location && global.location.origin) || "";
        /* Outbound log the meow/food liveness pump cannot flood. The
           receive-side log caps at 60 entries and the pump fills it before
           the handshake completes, which hid the widget's terminal report. A
           substantive message keeps its payload, so a 'fail' (code/xhrError)
           or a 'complete' (token) stays readable after the run. */
        try {
          var __cwEv = (data && typeof data === "object") ? String(data.event || "") : "";
          if (__cwEv === "food" || __cwEv === "meow") {
            globalThis.__wrCwOutHeartbeats = (globalThis.__wrCwOutHeartbeats || 0) + 1;
          } else {
            globalThis.__wrCwOutLog = globalThis.__wrCwOutLog || [];
            if (globalThis.__wrCwOutLog.length < 40) {
              var __cwStr;
              try { __cwStr = JSON.stringify(data); } catch (eStr) { __cwStr = "<unserializable>"; }
              globalThis.__wrCwOutLog.push(String(__cwEv + "|" + String(__cwStr).slice(0, 3000)));
            }
          }
        } catch (eCwOut) {}
        var msgData = __wrWireEncode(data);
        /* Transferred ports ride along on the recorded message so the router
           can split the channel: the receiving realm gets a proxy end and the
           kept end here learns the proxy's key once it exists. */
        var portsMeta = t.ports.length ? JSON.stringify(__wrPrepareOutPorts(t.ports)) : "[]";
        if (typeof host_post_message === "function") {
          host_post_message(msgData, targetOrigin, "parent", senderOrigin, portsMeta);
        }
      }
    };
    /* Cross-origin Window facade for `parent` / `top`.
       Inside a cross-origin iframe a real browser still exposes a WindowProxy
       with a fixed, spec-defined surface: window/self/top/parent/frames all
       resolve to that SAME proxy, `closed` is false, `length` is a number, and
       focus/blur/close/postMessage are callable. `document` stays unreachable
       cross-origin. Our bridge only carried postMessage, so
       `typeof top.focus` was "undefined" where Chrome says "function" — and a
       challenge VM that wraps one of those callables asserts
       `typeof x === "function"` and dies with a bare, message-less TypeError
       far from the cause. */
    (function __wrWindowFacade() {
      var f = __wrParentBridge;
      var put = function (name, value) {
        try {
          Object.defineProperty(f, name, { value: value, writable: false, enumerable: true, configurable: true });
        } catch (e) { try { f[name] = value; } catch (e2) {} }
      };
      put("window", f);
      put("self", f);
      put("top", f);
      put("parent", f);
      put("frames", f);
      put("closed", false);
      /* The facade stands for the depth-1 top window, whose document contains
         this one frame — so its child-frame count is 1, never undefined. */
      put("length", 1);
      put("opener", null);
      put("name", "");
      put("focus", function () { return undefined; });
      put("blur", function () { return undefined; });
      put("close", function () { return undefined; });
      /* Cross-origin Location: replace() and the href SETTER are reachable;
         reading href throws SecurityError, as in Chrome. */
      var loc = { replace: function () { return undefined; } };
      try {
        Object.defineProperty(loc, "href", {
          get: function () {
            var err = new Error("Blocked a frame from accessing a cross-origin frame.");
            err.name = "SecurityError";
            throw err;
          },
          set: function (v) { /* navigation is owned by the host lane */ },
          configurable: true,
          enumerable: true
        });
      } catch (eLoc) {}
      put("location", loc);
    })();
    if (globalThis.__WR_IS_FRAME) {
      global.parent = __wrParentBridge;
      /* `top` for a frame realm must be the TOP WINDOW, not self. The CF
         turnstile widget's init driver gates on `window.self === window.top`
         (the "am I framed?" check, decoded at the v0 stage): with top === self
         it takes the top-level error path, its error box crashes on a null
         container, and the whole attestation dies. A plain assignment
         (`global.top = ...`) SILENTLY FAILED against the non-writable `top`
         own property the earlier window-property pass defines — use
         defineProperty so it lands. Spec: for a depth-1 frame,
         window.top === window.parent (the same top window), both !== self. */
      try {
        Object.defineProperty(global, "top", {
          get: function () { return global.parent; },
          set: function (v) { /* read-only in spec */ },
          configurable: true, enumerable: true
        });
      } catch (eTop) { global.top = global.parent; }
    } else {
      Object.defineProperty(global, "parent", {
        get: function () { return global; },
        set: function (v) { /* read-only in spec */ },
        configurable: true, enumerable: true
      });
    }
    /* Module-scope, NOT a global: the bridge is re-applied at the end of
       __load, and publishing it on globalThis would widen the disclosed
       host-seam surface for no reader. */
    __wrParentBridgeRef = __wrParentBridge;
    global.top = global.parent;
    global.self = global;
    /* `window.length` is the child-frame count — a NUMBER, never undefined.
       Detectors read it directly, and `undefined` there is a classic
       non-browser tell. `opener` is null for a frame nobody opened. */
    try {
      if (global.length === undefined) {
        Object.defineProperty(global, "length", {
          get: function () {
            try {
              return global.document && global.document.querySelectorAll
                ? global.document.querySelectorAll("iframe,frame").length
                : 0;
            } catch (e) { return 0; }
          },
          configurable: true,
          enumerable: true
        });
      }
    } catch (eLen) {}
    try {
      if (global.opener === undefined) global.opener = null;
    } catch (eOp) {}
    global.__wrPortReceive = function (localId, data, senderNonce, portsJson) {
      var port = __wrPortTable[localId | 0];
      if (!port || port._closed) return false;
      __wrFirePort(port, data, portsJson);
      return true;
    };
    /* After the far side's proxy exists, the kept end learns where posts go. */
    global.__wrPortSetRemote = function (localId, peerKey) {
      var port = __wrPortTable[localId | 0];
      if (!port) return false;
      port._remotePeerKey = String(peerKey || "");
      /* Flush everything the kept end posted while the far proxy did not yet
         exist — the port's buffer, exactly like a real MessagePort that
         queues messages until the transferred end starts running. */
      var buf = port._buffer;
      if (buf && buf.length && port._remotePeerKey) {
        var senderOrigin = (global.location && global.location.origin) || "";
        var items = buf.slice();
        port._buffer = [];
        items.forEach(function (item) {
          if (typeof host_post_message === "function") {
            host_post_message(item[0], "*", "port:" + port._remotePeerKey, senderOrigin, item[1]);
          }
        });
      }
      return true;
    };
    /* Honest introspection for the agent surface: a split channel's state,
       including whether the far side's handler ever attached. */
    global.__wrPortInfo = function (localId) {
      var p = __wrPortTable[localId | 0];
      if (!p) return "null";
      return JSON.stringify({
        id: p._id,
        isProxy: !!p._isProxy,
        neutered: !!p._neutered,
        closed: !!p._closed,
        hasOnmessage: typeof p.onmessage === "function",
        listeners: p._listeners.length,
        remote: p._remotePeerKey || p._peerKey || null,
        buffered: (p._buffer || []).length,
        queued: (p._msgQueue || []).length,
        started: !!p._started
      });
    };
    global.__wrPortOnmessageSrc = function (localId) {
      var p = __wrPortTable[localId | 0];
      return (p && typeof p.onmessage === "function") ? String(p.onmessage) : "null";
    };
    global.__wrPortListenerSrc = function (localId, idx) {
      var p = __wrPortTable[localId | 0];
      var l = p && p._listeners && p._listeners[idx | 0];
      return (typeof l === "function") ? String(l) : "null";
    };
    /* Live port object access: lets the agent (and diagnostics) observe and
       drive split channels the page established. */
    global.__wrPortObject = function (localId) {
      return __wrPortTable[localId | 0] || null;
    };
    global.__receiveMessage = function (data, origin, targetOrigin, sourceWindow, portsJson) {
      /* Diagnostic gate: Cloudflare's extraParams/execute messages carry a
         `cs` telemetry stack sample. Strip it to isolate whether the widget
         VM chokes on that field (never enabled in normal operation). */
      if (globalThis.__WR_STRIP_CS && data && typeof data === "object") {
        try { delete data.cs; } catch (eStripCs) {}
      }
      if (targetOrigin && targetOrigin !== "*") {
        var myOrigin = (global.location && global.location.origin) || "";
        /* targetOrigin may be given as a full URL ('https://host/path') — the
           spec compares ORIGINS, so parse a URL down to its origin instead
           of a naive string compare (which dropped every URL-form target
           message; same bug class the runtime delivery once had). */
        var wantOrigin = String(targetOrigin);
        /* "/" is the options-bag default and means "same origin as the
           sender", so resolve it against the recorded sender origin. */
        if (wantOrigin === "/") wantOrigin = String(origin || "");
        if (wantOrigin.indexOf("/") > 0) {
          try { wantOrigin = new URL(wantOrigin).origin; } catch (e) {}
        }
        if (myOrigin && wantOrigin !== myOrigin) {
          try {
            globalThis.__WR_WINDOW_MSGS = globalThis.__WR_WINDOW_MSGS || [];
            if (globalThis.__WR_WINDOW_MSGS.length < 60) {
              globalThis.__WR_WINDOW_MSGS.push({
                data: String(data).slice(0, 40),
                origin: String(origin || ""),
                want: String(wantOrigin),
                mine: String(myOrigin),
                dropped: true
              });
            }
          } catch (eDrop) {}
          return false;
        }
      }
      var sourceProxy = {
        postMessage: function (replyData, replyOrigin) {
          var repTarget = String(replyOrigin != null ? replyOrigin : "*");
          var repSender = (global.location && global.location.origin) || "";
          var repMsgData = __wrWireEncode(replyData);
          if (typeof host_post_message === "function") {
            host_post_message(repMsgData, repTarget, "reply", repSender);
          }
        }
      };
      var resolvedSource = __resolveSenderSource(sourceWindow);
      /* Transferred ports: materialize proxy ends in this realm and publish
         their ids so the runtime can rewire the sender's kept ends. */
      var recvPorts = [];
      var recvIds = __wrMaterializePorts(portsJson, recvPorts);
      try {
        recvPorts = new Proxy(recvPorts, {
          get: function (t, k) {
            if (k === "length" || k === "0") {
              globalThis.__WR_PORT_READS = globalThis.__WR_PORT_READS || [];
              var bit = String(k);
              if (k === "0" && t[0]) bit += ":id" + t[0]._id + " on=" + (typeof t[0].onmessage) + " ls=" + (t[0]._listeners ? t[0]._listeners.length : 0) + " q=" + ((t[0]._msgQueue || []).length);
              if (globalThis.__WR_PORT_READS.length < 8) globalThis.__WR_PORT_READS.push(bit);
            }
            var v = t[k];
            return typeof v === "function" ? v.bind(t) : v;
          }
        });
      } catch (eProxy) {}
      try { globalThis.__WR_LAST_PORTS = recvIds; } catch (e) {}
      try {
        globalThis.__WR_WINDOW_MSGS = globalThis.__WR_WINDOW_MSGS || [];
        if (globalThis.__WR_WINDOW_MSGS.length < 60) {
          var matched = null;
          var frames = __wrAllIframes();
          for (var fi = 0; fi < frames.length; fi++) {
            if (frames[fi].contentWindow === resolvedSource) {
              matched = fi;
              try { globalThis.__WR_SRC_EL = frames[fi]; } catch (eEl) {}
            }
          }
          var __wrMsgPreview = "";
          try {
            var __wrDecoded = __wrWireDecode(data);
            __wrMsgPreview = (__wrDecoded && typeof __wrDecoded === "object")
              ? JSON.stringify(__wrDecoded).slice(0, 1500)
              : String(__wrDecoded).slice(0, 200);
          } catch (ePrev) { __wrMsgPreview = String(data).slice(0, 40); }
          globalThis.__WR_WINDOW_MSGS.push({
            data: __wrMsgPreview,
            origin: String(origin || ""),
            ports: recvPorts.length,
            source: resolvedSource ? (matched == null ? "other" : "iframe" + matched) : "none",
            dropped: false
          });
        }
      } catch (eRec) {}
      Promise.resolve().then(function () {
        try { globalThis.__WR_CW_ARM = true; globalThis.__WR_CW_LOG = []; } catch (eArm) {}
        global.dispatchEvent(new global.MessageEvent("message", {
          data: __wrWireDecode(data),
          origin: String(origin || ""),
          source: resolvedSource || sourceProxy,
          ports: recvPorts,
          isTrusted: true,
          __trusted: __HOST_TOKEN
        }));
        try { globalThis.__WR_CW_ARM = false; } catch (eArm2) {}
      });
      return true;
    };
    global.frames = new Proxy({}, {
      /* Spec: window.frames supports NAMED access to child frame windows
         (window.frames["bframe"] → that iframe's contentWindow) plus a
         length. The bundle's channel machinery addresses frames by name
         through the parent's collection (parent.frames[name]); an empty
         array made every such lookup undefined. Shadow-aware: the widget
         iframe lives in a shadow root, and the collection must see the
         same set of frames the boot lane sees (__wrAllIframes). */
      get: function (_t, k) {
        if (k === "length") {
          return __wrAllIframes().length;
        }
        if (typeof k !== "string") return undefined;
        var iframes = __wrAllIframes();
        for (var i = 0; i < iframes.length; i++) {
          var f = iframes[i];
          var nm = (f.getAttribute && (f.getAttribute("name") || f.getAttribute("id"))) || "";
          if (nm === k) {
            try { return f.contentWindow; } catch (e) { return undefined; }
          }
        }
        return undefined;
      },
      has: function (_t, k) {
        return typeof this.get === "function" && this.get(_t, k) !== undefined;
      }
    });
    global.innerWidth = 1280;
    global.innerHeight = 720;
    __cloakRuntimeGlobals(global);
    /* Re-apply the window relationship now that the realm is fully booted.
       `parent` is assigned during the earlier window-property pass, before
       a frame realm could be marked; this is the last word, so a top-level
       document always ends with parent === window (spec) and a frame realm
       with the postMessage bridge. */
    if (globalThis.__WR_IS_FRAME) {
      if (__wrParentBridgeRef) global.parent = __wrParentBridgeRef;
    } else {
      Object.defineProperty(global, "parent", {
        get: function () { return global; },
        set: function (v) { /* read-only in spec */ },
        configurable: true, enumerable: true
      });
    }
    return true;
  };
  global.__serialize = function () {
    if (!global.document) return "";
    return global.document.childNodes.map(serializeNode).join("");
  };
  var __hlClick = function (selectorOrId) {
    var el = null;
    if (global.document.getElementById(selectorOrId)) el = global.document.getElementById(selectorOrId);
    else el = global.document.querySelector(selectorOrId);
    if (!el) { global.__lastActionError = "element_not_found"; return false; }
    global.__lastActionError = null;
    /* The success path must return the cascade's verdict — the old
       undefined return made every successful frame click record ok:false
       (the click RAN, the caller could not know). */
    return __nativeClickEl(el);
  };
  function __elementChildren(n) {
    return n.childNodes.filter(function (c) { return c.nodeType === 1; });
  }
  global.__byPath = function (path) {
    var n = global.document;
    if (!n || !path) return null;
    for (var i = 0; i < path.length; i++) {
      var kids = __elementChildren(n);
      n = kids[path[i]] || null;
      if (!n) return null;
    }
    return n;
  };
  global.__stealthMode = false;
  global.__setStealthMode = function (enabled) {
    global.__stealthMode = !!enabled;
    return global.__stealthMode;
  };

  /* Screenshot: paint the laid-out page as SVG.
     The layout engine already computed every box, border, computed color and
     text line (flushLine records __lines per element with absolute x/y).
     This walks the tree once and emits a real SVG the host can save or
     rasterize. <img>/background-image hrefs are emitted absolute so the host
     can rewrite them to data URIs; missing fills default to white. */
  var __NAMED_COLORS = { black:"#000000", white:"#ffffff", red:"#ff0000", green:"#008000", blue:"#0000ff", gray:"#808080", grey:"#808080", yellow:"#ffff00", orange:"#ffa500", purple:"#800080", navy:"#000080", teal:"#008080", olive:"#808000", maroon:"#800000", lime:"#00ff00", aqua:"#00ffff", silver:"#c0c0c0", pink:"#ffc0cb", brown:"#a52a2a", gold:"#ffd700", coral:"#ff7f50", salmon:"#fa8072", tomato:"#ff6347", khaki:"#f0e68c", plum:"#dda0dd", turquoise:"#40e0d0", transparent:"" };
  function __colorHex(c) {
    if (c == null) return null;
    var s = String(c).trim().toLowerCase();
    if (!s || s === "transparent" || s === "currentcolor") return null;
    if (s.indexOf("gradient") >= 0 || s.indexOf("url") >= 0) return null;
    if (s.charAt(0) === "#") {
      s = s.slice(1);
      if (s.length === 3) return "#" + s[0]+s[0] + s[1]+s[1] + s[2]+s[2];
      if (s.length === 4) return "#" + s[0]+s[0] + s[1]+s[1] + s[2]+s[2];
      if (s.length === 6) return "#" + s;
      if (s.length >= 8) return "#" + s.slice(0, 6);
      return null;
    }
    var m = /rgba?\(\s*(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(\d{1,3})(?:\s*,\s*([\d.]+))?/i.exec(s);
    if (m) {
      var a = m[4] == null ? 1 : parseFloat(m[4]);
      if (!(a > 0.05)) return null;
      var hx = function (v) { var h = (Number(v) & 255).toString(16); return h.length === 1 ? "0" + h : h; };
      return "#" + hx(m[1]) + hx(m[2]) + hx(m[3]);
    }
    if (__NAMED_COLORS[s] !== undefined && __NAMED_COLORS[s] !== "") return __NAMED_COLORS[s];
    return null;
  }
  function __escXml(t) {
    return String(t == null ? "" : t)
      .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
  }
  function __absUrl(u, base) {
    try { return new URL(String(u), base || (global.location && global.location.href) || "about:blank").href; }
    catch (e) { return String(u || ""); }
  }
  function __fontFamily(cs) {
    var f = String(cs.fontFamily || "").toLowerCase();
    if (/mono|consolas|courier/.test(f)) return "monospace";
    if (/serif/.test(f) && f.indexOf("sans") < 0) return "serif";
    return "sans-serif";
  }
  /* ---- R3: encode the 2d raster as a real PNG (no zlib dependency:
     deflate stored blocks + adler32 + crc32, deterministic). ---- */
  /* Topic 03 §9 — the encoder bundle. The old path peaked ≈62.7 MB
     @4 B/slot at 1280×720 (4 live full-size JS arrays + the crcInput
     payload copy + O(n) concats + a per-3-byte string +=). The port: FIXED
     preallocated Uint8Arrays — raw 3,687,120 + z 3,687,411 + png 3,687,468
     + b64 4,916,624 ≈ 15.98 MB — with indexed writes, a hoisted CRC table,
     and incremental chunk CRCs (no payload copies). BYTE-IDENTICAL to the
     old output by construction; proven against the harness's independent
     from-spec reference (tests/test_t03_s9_encoder.py) including the
     128×128 block-boundary (raw 65,664 > 65,535 ⇒ exactly two stored
     blocks, the split today's suite never crossed). */
  var __CRC_TABLE = null;
  function __crcTable() {
    if (__CRC_TABLE) return __CRC_TABLE;
    var t = new Uint32Array(256);
    for (var n = 0; n < 256; n++) {
      var c = n;
      for (var k = 0; k < 8; k++) c = (c & 1) ? (0xEDB88320 ^ (c >>> 1)) : (c >>> 1);
      t[n] = c >>> 0;
    }
    __CRC_TABLE = t;
    return t;
  }
  function __crc32(buf) {
    var table = __crcTable();
    var crc = 0xFFFFFFFF;
    for (var i = 0; i < buf.length; i++) crc = (table[(crc ^ buf[i]) & 0xFF] ^ (crc >>> 8)) >>> 0;
    return (crc ^ 0xFFFFFFFF) >>> 0;
  }
  function __adler32(buf) {
    var a = 1, b = 0;
    for (var i = 0; i < buf.length; i++) {
      a = (a + buf[i]) % 65521;
      b = (b + a) % 65521;
    }
    return ((b << 16) | a) >>> 0;
  }
  /* Write a chunk into `out` at `o`: len(4) + type(4) + payload + crc(4).
     The CRC is computed INCREMENTALLY over type+payload — no copy. */
  function __pngChunkInto(out, o, type, payload) {
    var len = payload ? payload.length : 0;
    out[o] = (len >>> 24) & 0xFF; out[o + 1] = (len >>> 16) & 0xFF;
    out[o + 2] = (len >>> 8) & 0xFF; out[o + 3] = len & 0xFF;
    var table = __crcTable();
    var crc = 0xFFFFFFFF;
    for (var t = 0; t < 4; t++) {
      var tc = type.charCodeAt(t);
      out[o + 4 + t] = tc;
      crc = (table[(crc ^ tc) & 0xFF] ^ (crc >>> 8)) >>> 0;
    }
    for (var p = 0; p < len; p++) {
      var pv = payload[p];
      out[o + 8 + p] = pv;
      crc = (table[(crc ^ pv) & 0xFF] ^ (crc >>> 8)) >>> 0;
    }
    crc = (crc ^ 0xFFFFFFFF) >>> 0;
    out[o + 8 + len] = (crc >>> 24) & 0xFF; out[o + 9 + len] = (crc >>> 16) & 0xFF;
    out[o + 10 + len] = (crc >>> 8) & 0xFF; out[o + 11 + len] = crc & 0xFF;
    return o + 12 + len;
  }
  function __rasterToPngDataURL(raster) {
    if (!raster || !raster.pix) return null;
    var w = raster.w, h = raster.h;
    /* Fixed profile: raw = h·(1+4w); z = 2 + ⌈raw/65535⌉·5 + raw + 4;
       png = 8 + 25 + (12+z) + 12; b64 = ⌈png/3⌉·4. */
    var rawLen = h * (1 + w * 4);
    var raw = new Uint8Array(rawLen);
    var o = 0;
    for (var y = 0; y < h; y++) {
      raw[o++] = 0;
      var rowBase = y * w * 4;
      for (var x = 0; x < w; x++) {
        var i4 = rowBase + x * 4;
        raw[o++] = raster.pix[i4];
        raw[o++] = raster.pix[i4 + 1];
        raw[o++] = raster.pix[i4 + 2];
        raw[o++] = raster.pix[i4 + 3];
      }
    }
    var BLOCK = 65535;
    var nBlocks = Math.ceil(rawLen / BLOCK);
    var zLen = 2 + nBlocks * 5 + rawLen + 4;
    var z = new Uint8Array(zLen);
    z[0] = 0x78; z[1] = 0x01;
    var zp = 2;
    var pos = 0;
    while (pos < rawLen) {
      var take = rawLen - pos > BLOCK ? BLOCK : rawLen - pos;
      var last = (pos + take >= rawLen) ? 1 : 0;
      z[zp++] = last;
      z[zp++] = take & 0xFF; z[zp++] = (take >>> 8) & 0xFF;
      var nlen = (~take) & 0xFFFF;
      z[zp++] = nlen & 0xFF; z[zp++] = (nlen >>> 8) & 0xFF;
      for (var b = 0; b < take; b++) z[zp++] = raw[pos + b];
      pos += take;
    }
    var ad = __adler32(raw);
    z[zp++] = (ad >>> 24) & 0xFF; z[zp++] = (ad >>> 16) & 0xFF;
    z[zp++] = (ad >>> 8) & 0xFF; z[zp++] = ad & 0xFF;
    var pngLen = 8 + 25 + (12 + zLen) + 12;
    var png = new Uint8Array(pngLen);
    var sig = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    for (var s8 = 0; s8 < 8; s8++) png[s8] = sig[s8];
    var ihdr = new Uint8Array(13);
    ihdr[0] = (w >>> 24) & 0xFF; ihdr[1] = (w >>> 16) & 0xFF; ihdr[2] = (w >>> 8) & 0xFF; ihdr[3] = w & 0xFF;
    ihdr[4] = (h >>> 24) & 0xFF; ihdr[5] = (h >>> 16) & 0xFF; ihdr[6] = (h >>> 8) & 0xFF; ihdr[7] = h & 0xFF;
    ihdr[8] = 8; ihdr[9] = 6; ihdr[10] = 0; ihdr[11] = 0; ihdr[12] = 0;
    var po = 8;
    po = __pngChunkInto(png, po, "IHDR", ihdr);
    po = __pngChunkInto(png, po, "IDAT", z);
    __pngChunkInto(png, po, "IEND", null);
    /* base64: chunked string assembly (one join), not a per-3-byte +=. */
    var chars = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    var outLen = Math.ceil(pngLen / 3) * 4;
    var parts = [];
    var part = "";
    for (var q = 0; q < pngLen; q += 3) {
      var b0 = png[q], b1 = q + 1 < pngLen ? png[q + 1] : 0, b2 = q + 2 < pngLen ? png[q + 2] : 0;
      part += chars[b0 >> 2] + chars[((b0 & 3) << 4) | (b1 >> 4)]
           + (q + 1 < pngLen ? chars[((b1 & 15) << 2) | (b2 >> 6)] : "=")
           + (q + 2 < pngLen ? chars[b2 & 63] : "=");
      if (part.length >= 4096) { parts[parts.length] = part; part = ""; }
    }
    if (part) parts[parts.length] = part;
    var b64 = parts.length === 1 ? parts[0] : parts.join("");
    return "data:image/png;base64," + b64;
  }
  /* Topic 03 §9: the encoder seam exposed for the harness's byte-identity
     tests (pure + deterministic — reads the raster passed in; no trust
     surface). */
  global.__rasterToPngDataURL = __rasterToPngDataURL;
  /* Topic 06 §7 — the persona-keyed coordinate dither (MODULE scope: both
     the canvas write path and the capture metadata read it). Applied at
     write/composition time (never at read): every channel of a written
     pixel shifts by {-1, 0, +1} LSB keyed by (persona seed, x, y,
     channel) — one dithered truth across getImageData/toDataURL/
     readPixels/screenshot. Deterministic per coordinate: putImageData →
     getImageData is bit-exact, and same-size blits carry the source
     canvas's dither verbatim (the exemption — the blit path skips D
     because the pixels already ARE the dithered truth). The seed arrives
     pre-minidom as __WR_PERSONA_NOISE (the SEED VALUE, not a seedId — the
     raster is JS-side); absent a seed, D is inert (the honest undithered
     state, disclosed in the metadata). */
  var __noiseSeedA = 0, __noiseSeedB = 0, __noiseSeeded = false;
  try {
    if (typeof global.__WR_PERSONA_NOISE === "string" && global.__WR_PERSONA_NOISE.length >= 32) {
      var __nHexA = global.__WR_PERSONA_NOISE.slice(0, 8);
      var __nHexB = global.__WR_PERSONA_NOISE.slice(8, 16);
      __noiseSeedA = parseInt(__nHexA, 16) >>> 0;
      __noiseSeedB = parseInt(__nHexB, 16) >>> 0;
      __noiseSeeded = true;
    }
  } catch (eNoise) {}
  function __wrNoiseMix(a, b) {
    var t = (a ^ b) + 0x9e3779b9 | 0;
    t = (t ^ (t >>> 16)) * 0x21f0aaad | 0;
    t = (t ^ (t >>> 15)) * 0x735a2d97 | 0;
    return (t ^ (t >>> 15)) >>> 0;
  }
  function __wrDitherOff(x, y, ch) {
    if (!__noiseSeeded) return 0;
    var h = __wrNoiseMix(__noiseSeedA ^ (x * 4 + ch), __noiseSeedB ^ y);
    var b = h % 100;
    if (b < 15) return -1;
    if (b >= 85) return 1;
    return 0;
  }
  var __DITHER_SKIP = false;
  function __applyDither(x, y, rgba) {
    if (!__noiseSeeded || __DITHER_SKIP) return rgba;
    var out = rgba;
    var changed = false;
    for (var ch = 0; ch < 3; ch++) {
      var off = __wrDitherOff(x, y, ch);
      if (off !== 0 && typeof out[ch] === "number" && !isNaN(out[ch])) {
        if (!changed) { out = [out[0], out[1], out[2], out[3]]; changed = true; }
        var nv = out[ch] + off;
        out[ch] = nv < 0 ? 0 : (nv > 255 ? 255 : nv);
      }
    }
    return out;
  }
  /* Topic 03 M5 — the capture metadata counters. The painting walk fills
     these; `__captureMetadata()` projects the machine contract. The
     identity invariant (E1-i): the per-class counters must sum EXACTLY to
     rastered_total — a contributor adding a paint source without a
     counter breaks the arithmetic, test-visible. */
  var __PAINT_COUNTS = null;
  function __resetPaintCounts() {
    __PAINT_COUNTS = {
      elements: 0, text_runs: 0, images: 0, iframes: 0, canvases: 0,
      gradients_skipped: 0, non_latin_runs: 0, inputs_hidden: 0,
      /* H4': the embedded canvases' own fillText counters (per-ctx
         __glyphStats, accumulated when the painter rasteres the canvas) */
      glyphs_resampled: 0, advance_without_glyph: 0, canvas_non_latin_runs: 0
    };
  }
  __resetPaintCounts();
  /* Topic 03 M4 — the SHARED z-list (one model, three consumers: the
     painter's paint order, the inspector's occlusion verdicts, and the
     action gates' refusal). Stacking-context closure over the engine's
     SUPPORTED subset: a context is created by the root; positioned elements
     with an integer z; position:fixed UNCONDITIONALLY (z:auto included);
     opacity < 1. Sort key (ctxPath, layerClass, z, domSeq): layer 0 = the
     context root's own background, 1 = negative-z children, 2 = flow
     content, 3 = z:auto/0 positioned, 4 = positive z. */
  function __zEstablishesContext(cs) {
    var pos = String(cs.position || "static");
    if (pos === "fixed") return true;
    var zRaw = String(cs.zIndex == null ? "auto" : cs.zIndex);
    var z = parseInt(zRaw, 10);
    var positioned = (pos === "absolute" || pos === "relative" || pos === "sticky");
    if (positioned && zRaw !== "auto" && !isNaN(z)) return true;
    var op = parseFloat(String(cs.opacity == null ? "1" : cs.opacity));
    if (!isNaN(op) && op < 1) return true;
    return false;
  }
  function __zLayerOf(cs) {
    var pos = String(cs.position || "static");
    var zRaw = String(cs.zIndex == null ? "auto" : cs.zIndex);
    var z = parseInt(zRaw, 10);
    var positioned = (pos === "absolute" || pos === "relative" || pos === "fixed" || pos === "sticky");
    if (positioned && zRaw !== "auto" && !isNaN(z) && z < 0) return 1;
    if (!positioned) return 2;
    if (zRaw === "auto" || isNaN(z) || z === 0) return 3;
    return 4;
  }
  function __buildZList(doc, rules) {
    var root = doc.documentElement || doc;
    var entries = [];
    var domSeq = 0;
    function collect(node, ctxPath) {
      if (!node || node.nodeType !== 1 || __nonRendered(node)) return;
      var seq = domSeq++;
      var cs = __computedStyle(node, rules, 16);
      if (cs.display === "none") return;
      var entry = {
        node: node,
        path: ctxPath.slice(),
        tuple: [__zLayerOf(cs), parseInt(String(cs.zIndex == null ? "0" : cs.zIndex), 10) || 0, seq],
        cs: cs
      };
      entries.push(entry);
      var childPath = ctxPath;
      if (__zEstablishesContext(cs)) {
        childPath = ctxPath.concat([entry.tuple]);
      }
      var kids = __kidsOf(node);
      for (var i = 0; i < kids.length; i++) collect(kids[i], childPath);
    }
    collect(root, []);
    function keyLess(a, b) {
      var pa = a.path.concat([a.tuple]);
      var pb = b.path.concat([b.tuple]);
      var n = Math.min(pa.length, pb.length);
      for (var i = 0; i < n; i++) {
        var ta = pa[i], tb = pb[i];
        for (var j = 0; j < 3; j++) {
          if (ta[j] !== tb[j]) return ta[j] < tb[j];
        }
      }
      return pa.length < pb.length;
    }
    entries.sort(function (a, b) { return keyLess(a, b) ? -1 : (keyLess(b, a) ? 1 : 0); });
    return entries;
  }
  /* Topic 03 §1 B5 — the descriptor scan, demoted to a TRIPWIRE. The
     capture is truthful by construction under B1–B4 (brand, registry,
     closure-private layout state, snapshotted builtins); this detector is
     defense-in-depth — the backstop if a future contributor reintroduces a
     page-visible layout read. It fires on the named attack classes:
     (a) an ACCESSOR installed on a watch-listed legacy name anywhere on an
         element, its prototype chain, or the document (the one-line
         page-controlled off-switch — engine-legit data writes of these
         names are inert under B3 and never trip it), and
     (b) detector-integrity swaps (the live descriptor/prototype tools vs
         the boot snapshots — blinding the detector is itself a hit).
     The detector runs ONLY on snapshotted builtins (cannot be blinded by
     construction) and walks the registry tree with plain loops. */
  var __TRIPWIRE_NAMES = [
    "__box", "__lines", "__contentExtent", "__layoutFont",
    "__layoutCache", "__layoutVersion", "__scrollExtent", "__keyframes",
    "__backdropBox", "__topLayerKind"
  ];
  function __captureTripwire(doc, root) {
    var hits = [];
    if (Object.getOwnPropertyDescriptor !== __SNAP_gOPD_REF) {
      hits.push({ kind: "detector_integrity", name: "Object.getOwnPropertyDescriptor" });
    }
    if (Object.getPrototypeOf !== __SNAP_getProto_REF) {
      hits.push({ kind: "detector_integrity", name: "Object.getPrototypeOf" });
    }
    if (Object.prototype.hasOwnProperty !== __SNAP_hasOwn_REF) {
      hits.push({ kind: "detector_integrity", name: "Object.prototype.hasOwnProperty" });
    }
    var stack = [root, doc];
    var seen = 0;
    while (stack.length) {
      var n = stack.pop();
      if (!n || (n.nodeType !== 1 && n.nodeType !== 9)) continue;
      seen++;
      if (seen > 20000) break; /* bounded: the walk is honest about depth */
      for (var i = 0; i < __TRIPWIRE_NAMES.length; i++) {
        var name = __TRIPWIRE_NAMES[i];
        var d = __SNAP_gOPD.call(Object, n, name);
        if (d) {
          if (typeof d.get === "function" || typeof d.set === "function") {
            hits.push({ kind: "accessor", name: name, node: String(n.nodeName || "#node") });
          }
          continue;
        }
        var proto = __SNAP_getProto.call(Object, n);
        var depth = 0;
        while (proto && depth < 12) {
          var pd = __SNAP_gOPD.call(Object, proto, name);
          if (pd) {
            if (typeof pd.get === "function" || typeof pd.set === "function") {
              hits.push({ kind: "proto_accessor", name: name, node: String(n.nodeName || "#node") });
            }
            break;
          }
          proto = __SNAP_getProto.call(Object, proto);
          depth++;
        }
      }
      var kids = __kidsOf(n);
      for (var k = 0; k < kids.length; k++) stack.push(kids[k]);
    }
    return hits;
  }
  /* Topic 03 M5 — the capture metadata block (the machine contract,
     projected from the LAST capture walk's counters — never host prose).
     E1-i identity: the classified counters sum EXACTLY to rastered_total.
     painterRev: a stable digest of the painter's own source (the function
     that walks + paints) — changes when the painter changes, constant
     across runs of the same build. */
  var __PAINTER_REV = (function () {
    try {
      var src = String(global.__screenshotSVG);
      var h = 0;
      for (var i = 0; i < src.length; i++) {
        h = ((h << 5) - h + src.charCodeAt(i)) | 0;
      }
      return "fn:" + (h >>> 0).toString(16);
    } catch (e) { return "fn:?"; }
  })();
  global.__captureMetadata = function () {
    var c = __PAINT_COUNTS || {};
    var doc = global.document;
    var layoutVersion = 0;
    try { layoutVersion = __SNAP_wmapGet.call(__LAYOUT_VERSION, doc) || 0; } catch (eV) {}
    var rasteredTotal = (c.elements || 0) + (c.images || 0) + (c.iframes || 0) + (c.canvases || 0) + (c.inputs_hidden || 0);
    var meta = {
      tier: 1,
      mode: "diagram",
      painterRev: __PAINTER_REV,
      rastered: {
        total: rasteredTotal,
        elements: c.elements || 0,
        images: c.images || 0,
        iframes: c.iframes || 0,
        canvases: c.canvases || 0,
        inputs_hidden: c.inputs_hidden || 0,
        text_runs: c.text_runs || 0
      },
      decomposed: {
        images: { total: c.images || 0, listed: 0, urls: [], truncated: false, retrieval: "href-only (url-embedded, not inlined)" },
        iframes: { total: c.iframes || 0, refs: [], composited: 0, retrieval: "decomposed (never rastered; pixel compositing is T4, parked)", frames_dropped_by_cap: 0 },
        gradients_skipped: c.gradients_skipped || 0,
        non_latin_runs: (c.non_latin_runs || 0) + (c.canvas_non_latin_runs || 0),
        advance_without_glyph: c.advance_without_glyph || 0,
        glyphs_resampled: c.glyphs_resampled || 0
      },
      text: {
        glyph_set: "viewer-rendered (SVG text elements)",
        advance: "layout-proportional",
        ink_policy: "x-resample pending (H4')",
        scripts: "latin-only glyph microfont for canvas; SVG text carries unicode",
        ink_case: "as-written",
        weight_ignored: false
      },
      passwords: "fixed-10-dots, length-eliding",
      canvas_transforms: "no-op",
      known_deviations: [
        "diagram lane: non-canvas paint is an approximate layout diagram, not a pixel raster",
        "iframe pixels remain decomposed (never composited)",
        "images referenced by URL, not inlined",
        "canvas fillText uses the 5x7 glyph microfont"
      ],
      determinism: {
        noise: __noiseSeeded
          ? ("persona-keyed coordinate dither (v" + 1 + ")")
          : "none (persona seed absent — WR_PERSONA_NOISE unset)",
        persona_seed: __noiseSeeded ? global.__WR_PERSONA_NOISE.slice(0, 16) : null,
        layout_version: layoutVersion
      }
    };
    return __SNAP_jsonStringify.call(JSON, meta);
  };
  global.__screenshotSVG = function () {
    var doc = global.document; if (!doc) return '<svg xmlns="http://www.w3.org/2000/svg"/>';
    /* The painter consumes __box/__lines/__scrollExtent, which only exist
       after a layout pass. Trigger it here so the diagram never depends on
       some other API having laid the page out first. */
    try { __ensureLayout(doc); } catch (e) {}
    /* B5: the tripwire precedes every capture. A hit returns the honest
       verdict — no fallback to the diagram lane (it reads the same state),
       no host-authored substitute, no substitute pixels. The denial is
       page-controlled and terminal; it persists across navigation
       (prototype-class poison survives __load) — the host does NOT
       auto-recycle (a page-triggered recycle would compound into DoS). */
    var tamper = [];
    try { tamper = __captureTripwire(doc, doc.documentElement || doc); } catch (eT) { tamper = []; }
    if (tamper.length) {
      return __SNAP_jsonStringify.call(JSON, {
        screenshot_unavailable: {
          reason: "layout_tampered",
          phase: "screenshot",
          persists_across_navigation: true,
          hits: tamper.slice(0, 20),
          budget: { charged: "R_cmd", sub_meter: "screenshot_ms" },
          note: "page-side tampering with engine-internal layout state; the denied capture returns this verdict, never substitute pixels; the diagram lane is not a fallback after denial"
        }
      });
    }
    var root = doc.documentElement || doc;
    var rules = __collectStyleRules(doc);
    var vw = (typeof global.innerWidth === "number" && global.innerWidth > 0) ? global.innerWidth : 1280;
    var H = 720;
    try {
      if (__SNAP_wmapGet.call(__SCROLL_EXTENT, doc) && __SNAP_wmapGet.call(__SCROLL_EXTENT, doc).height) H = Math.ceil(__SNAP_wmapGet.call(__SCROLL_EXTENT, doc).height);
    } catch (e) {}
    var lines = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ' + vw + ' ' + H + '" width="' + vw + '" height="' + H + '">'];
    lines.push('<rect width="' + vw + '" height="' + H + '" fill="#ffffff"/>');
    var fontFallback = 16;

    function paintBorder(cs, x, y, w, h, out) {
      var edges = [
        ["borderTopWidth", "borderTopColor", x, y, x + w, y],
        ["borderRightWidth", "borderRightColor", x + w, y, x + w, y + h],
        ["borderBottomWidth", "borderBottomColor", x, y + h, x + w, y + h],
        ["borderLeftWidth", "borderLeftColor", x, y, x, y + h],
      ];
      for (var i = 0; i < edges.length; i++) {
        var e = edges[i];
        var w0 = parseFloat(String(cs[e[0]] || "")) || 0;
        if (w0 <= 0) continue;
        var col = __colorHex(cs[e[1]]) || "#000000";
        out.push('<line x1="' + e[2] + '" y1="' + e[3] + '" x2="' + e[4] + '" y2="' + e[5] + '" stroke="' + col + '" stroke-width="' + w0 + '"/>');
      }
    }
    function paint(node, out) {
      if (!node || node.nodeType !== 1) return;
      var nn = String(node.nodeName || "").toLowerCase();
      if (nn === "head" || nn === "style" || nn === "script" || nn === "title" || nn === "meta" || nn === "link" || nn === "template" || nn === "noscript") return;
      var cs = __computedStyle(node, rules, __SNAP_wmapGet.call(__LAYOUT_FONT, node) || fontFallback);
      var tag = String(node.nodeName || "").toLowerCase();
      var b = __SNAP_wmapGet.call(__BOX, node);
      if (b && b.width > 0 && b.height > 0) {
        var x = Math.round(b.x * 10) / 10, y = Math.round(b.y * 10) / 10;
        var w = Math.round(b.width * 10) / 10, h = Math.round(b.height * 10) / 10;
        var radius = parseFloat(String(cs.borderRadius || "0")) || 0;
        if (radius > 50) radius = 50;
        var bg = __colorHex(cs.backgroundColor) || __colorHex(cs.background);
        if (bg) {
          out.push('<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + h + '" rx="' + Math.min(radius, h / 2, w / 2) + '" fill="' + bg + '"/>');
        } else if (cs.backgroundImage) {
          var m = /url\(\s*['"]?([^)'"]+)['"]?\s*\)/i.exec(String(cs.backgroundImage));
          if (m) out.push('<image href="' + __escXml(__absUrl(m[1])) + '" x="' + x + '" y="' + y + '" width="' + w + '" height="' + h + '" preserveAspectRatio="xMidYMid slice"/>');
        }
        paintBorder(cs, x, y, w, h, out);
        if (tag === "img") {
          var src = node.getAttribute && node.getAttribute("src");
          if (src) out.push('<image href="' + __escXml(__absUrl(src)) + '" x="' + x + '" y="' + y + '" width="' + w + '" height="' + h + '" preserveAspectRatio="xMidYMid slice"/>');
          else out.push('<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + h + '" fill="#e8e8e8"/>');
        } else if (tag === "canvas") {
          /* R3: a canvas with a 2d raster paints its TRUE pixels as an
             embedded PNG (deflate stored blocks — deterministic). A blank
             canvas paints the neutral grid placeholder instead of faked
             content; the 'approximate' disclosure stays for everything
             that is not a canvas raster. */
          var raster = node.__raster;
          var hasContent = false;
          if (raster && raster.pix) {
            for (var ci = 3; ci < raster.pix.length; ci += 4) {
              if (raster.pix[ci] !== 0) { hasContent = true; break; }
            }
          }
          if (hasContent) {
            var pngUrl = __rasterToPngDataURL(raster);
            if (pngUrl) {
              out.push('<image href="' + pngUrl + '" x="' + x + '" y="' + y + '" width="' + Math.min(w, raster.w) + '" height="' + Math.min(h, raster.h) + '" preserveAspectRatio="none"/>');
            }
          } else {
            out.push('<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + h + '" fill="#f8f9fa" stroke="#dadce0" stroke-width="1"/>');
            out.push('<text x="' + (x + w / 2) + '" y="' + (y + h / 2 + 4) + '" text-anchor="middle" font-size="11" font-family="monospace" fill="#5f6368">canvas</text>');
          }
        } else if (tag === "input" || tag === "select" || tag === "textarea") {
          var type = String((node.getAttribute && node.getAttribute("type")) || "text").toLowerCase();
          /* type=hidden paints nothing, ever: hidden field values are page
             secrets (CSRF tokens, session ids) and must not leak into a
             shareable image. Real browsers paint nothing for them too. */
          if (type === "hidden") {
            /* fall through to text lines only; no box, no value */
          } else {
            if (!bg) out.push('<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + h + '" rx="3" fill="#ffffff" stroke="#cccccc" stroke-width="1"/>');
            var label = (node.getAttribute && (node.getAttribute("placeholder") || node.getAttribute("value"))) || "";
            var fs = __SNAP_wmapGet.call(__LAYOUT_FONT, node) || parseFloat(String(cs.fontSize || 13)) || 13;
            var fcol = __colorHex(cs.color) || (node.getAttribute && node.getAttribute("placeholder") ? "#9aa0a6" : "#111111");
            var tx = Math.round((x + 8) * 10) / 10, ty = Math.round((y + h / 2 + fs * 0.36) * 10) / 10;
            if (type === "password" && node.getAttribute && node.getAttribute("value")) {
              out.push('<text x="' + tx + '" y="' + ty + '" font-size="' + fs + '" font-family="monospace" fill="#111111">••••••••••</text>');
            } else if (label) {
              out.push('<text x="' + tx + '" y="' + ty + '" font-family="' + __fontFamily(cs) + '" font-size="' + fs + '" fill="' + fcol + '">' + __escXml(label) + '</text>');
            }
          }
        }
        var tlines = __SNAP_wmapGet.call(__LINES, node) || [];
        for (var i = 0; i < tlines.length; i++) {
          var ln = tlines[i];
          if (!ln.text) continue;
          if (!String(ln.text).trim()) continue; /* whitespace-only runs paint nothing */
          var fs2 = __SNAP_wmapGet.call(__LAYOUT_FONT, node) || parseFloat(String(cs.fontSize || 14)) || 14;
          var fill2 = __colorHex(cs.color) || "#111111";
          var weight = /bold|[6-9]00/i.test(String(cs.fontWeight || "")) ? "bold" : "normal";
          var tx2 = Math.round(ln.x * 10) / 10, ty2 = Math.round((ln.y + fs2 * 0.82) * 10) / 10;
          out.push('<text x="' + tx2 + '" y="' + ty2 + '" font-family="' + __fontFamily(cs) + '" font-size="' + fs2 + '" font-weight="' + weight + '" fill="' + fill2 + '">' + __escXml(ln.text) + '</text>');
        }
      }
    }
    /* Topic 03 M4: the painter consumes the SHARED z-list (the same
       builder the inspector's occlusion verdicts and the action gates use —
       one model, three consumers, agreement by construction). M5: the
       walk resets the metadata counters; paint() classifies each source. */
    __resetPaintCounts();
    var paintEntries = __buildZList(doc, rules);
    for (var pi = 0; pi < paintEntries.length; pi++) {
      var pn = paintEntries[pi].node;
      try {
        var ptag = String(pn.nodeName || "").toLowerCase();
        if (ptag === "img") __PAINT_COUNTS.images++;
        else if (ptag === "iframe") __PAINT_COUNTS.iframes++;
        else if (ptag === "canvas") {
          __PAINT_COUNTS.canvases++;
          /* H4': the canvas's own fillText counters ride the capture */
          try {
            var gst = pn.__ctx2d && pn.__ctx2d.__glyphStats;
            if (gst) {
              __PAINT_COUNTS.glyphs_resampled += gst.glyphs_resampled || 0;
              __PAINT_COUNTS.advance_without_glyph += gst.advance_without_glyph || 0;
              __PAINT_COUNTS.canvas_non_latin_runs += gst.non_latin_runs || 0;
            }
          } catch (eGst) {}
        }
        else if (ptag === "input" && String(pn.getAttribute("type") || "").toLowerCase() === "hidden") __PAINT_COUNTS.inputs_hidden++;
        else __PAINT_COUNTS.elements++;
        var pb = __SNAP_wmapGet.call(__BOX, pn);
        var pbg = pb && String((paintEntries[pi].cs && paintEntries[pi].cs.backgroundImage) || "");
        if (pbg && pbg.indexOf("gradient") !== -1) __PAINT_COUNTS.gradients_skipped++;
        var plines = __SNAP_wmapGet.call(__LINES, pn) || [];
        __PAINT_COUNTS.text_runs += plines.length;
        for (var pli = 0; pli < plines.length; pli++) {
          var ptxt = String(plines[pli].text || "");
          if (/[\u0080-\uFFFF]/.test(ptxt)) __PAINT_COUNTS.non_latin_runs++;
        }
      } catch (eCount) {}
      try { paint(pn, lines); } catch (ePaint) {}
    }
    lines.push('</svg>');
    return lines.join("");
  };

  /* Topic 03 §2 (gate integrity): the occlusion verdict is computed by a
     closure-private function. The action gates call THIS binding — never
     the page-replaceable `global.__isElementOccluded` name. The old name
     read meant a page could neuter the occlusion gate with one assignment
     (the action-layer twin of the painter spoof). */
  function __occlusionVerdict(el) {
    if (!el || el.nodeType !== 1) return null;
    try {
      if (typeof global.__inspectLayers !== "function") return null;
      var layers = JSON.parse(global.__inspectLayers());
      if (!layers || !layers.occlusions) return null;
      var sel = typeof __nodeSelector === "function" ? __nodeSelector(el) : "";
      for (var i = 0; i < layers.occlusions.length; i++) {
        var occ = layers.occlusions[i];
        if (occ.control === sel) return occ;
      }
    } catch (e) {}
    return null;
  }
  var __hlClickPath = function (path, stealth, gateOcclusion) {
    var el = global.__byPath(path);
    if (!el) {
      global.__lastActionError = "element_not_found";
      return false;
    }
    /* Element resolved: clear any stale error from a previous action
       (the honesty contract — a successful action never reports a stale
       failure; later failure paths set it again explicitly). */
    global.__lastActionError = null;
    if (gateOcclusion) {
      var occ = __occlusionVerdict(el);
      if (occ) {
        global.__lastActionError = "occluded_by:" + occ.occluded_by;
        return false;
      }
    }
    if (stealth !== undefined) global.__stealthMode = !!stealth;
    __nativeClickEl(el);
    return true;
  };

  /* Click an element inside an iframe.
     frameRef: the iframe's ref (e.g., "f1") or index
     path: the path to the element within the iframe's document */
  var __hlClickInFrame = function (frameRef, path, stealth) {
    var iframe = null;
    // Try to find the iframe by ref attribute or by index
    if (typeof frameRef === "string") {
      // Look for iframe with matching ref attribute
      var iframes = global.document.querySelectorAll("iframe");
      for (var i = 0; i < iframes.length; i++) {
        if (iframes[i].getAttribute("data-ref") === frameRef ||
            iframes[i].getAttribute("ref") === frameRef ||
            iframes[i].name === frameRef) {
          iframe = iframes[i];
          break;
        }
      }
    } else if (typeof frameRef === "number") {
      var iframes2 = global.document.querySelectorAll("iframe");
      if (frameRef >= 0 && frameRef < iframes2.length) {
        iframe = iframes2[frameRef];
      }
    }
    if (!iframe) return false;
    var frameDoc = iframe.contentDocument;
    if (!frameDoc) return false;
    // Traverse the path within the frame's document
    var n = frameDoc;
    if (!n || !path) return null;
    for (var j = 0; j < path.length; j++) {
      var kids = __elementChildren(n);
      n = kids[path[j]] || null;
      if (!n) return false;
    }
    var el = n;
    if (!el) return false;
    if (stealth !== undefined) global.__stealthMode = !!stealth;
    __nativeClickEl(el);
  };

  function __dispatchTypeSequence(el, text, delays, stealth, trusted) {
    if (!el) return false;
    if (el.nodeName === "select") {
      /* Defense in depth: the typing lane must never append to a select. */
      return __selectByValueOrText(el, text, trusted);
    }
    /* Disabled form controls never receive typed input. */
    var elTag = el.nodeName.toLowerCase();
    if (__controlDisabled(el) && (elTag === "input" || elTag === "textarea" || elTag === "select")) {
      return false;
    }
    if (typeof el.focus === "function") el.focus(true);
    text = String(text != null ? text : "");
    var curVal = el.value || "";
    var editable = !!el.isContentEditable;
    if (editable) curVal = el.textContent || "";
    /* L7: typing inserts at the caret, replacing an active selection first —
       the real-engine contract. An unset caret defaults to the end of the
       value (the old append behavior). */
    var caret = __caretOffsetOf(el);
    if (editable && el._caretOffset == null) caret = curVal.length;
    if (!editable && __isTextEditable(el) && el._selEnd != null && el._selEnd > caret) {
      curVal = curVal.slice(0, caret) + curVal.slice(el._selEnd);
    }
    var isStealth = (stealth !== undefined) ? !!stealth : (Array.isArray(delays) || !!global.__stealthMode);
    delays = Array.isArray(delays) ? delays : null;

    for (var i = 0; i < text.length; i++) {
      var ch = text[i];
      if (isStealth) {
        var flight = (delays && delays[i] !== undefined)
          ? Number(delays[i])
          : (ch === " " ? (85 + Math.round(Math.random() * 45)) : (45 + Math.round(Math.random() * 35)));
        if (typeof global.__advanceClock === "function") global.__advanceClock(flight);
      }
      var tNow = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : Date.now();

      var code = "Key" + ch.toUpperCase();
      if (ch >= "0" && ch <= "9") code = "Digit" + ch;
      else if (ch === " ") code = "Space";
      else if (ch === "\n") code = "Enter";
      var kc = (ch === "\n") ? 13 : ch.charCodeAt(0);

      var kd = (typeof global.KeyboardEvent === "function")
        ? new global.KeyboardEvent("keydown", { key: ch, code: code, keyCode: kc, which: kc, bubbles: true, cancelable: true, isTrusted: !!trusted, __trusted: (trusted ? __HOST_TOKEN : undefined), timeStamp: tNow })
        : new global.Event("keydown", { bubbles: true, cancelable: true, isTrusted: !!trusted, __trusted: (trusted ? __HOST_TOKEN : undefined), timeStamp: tNow });
      el.dispatchEvent(kd);

      var kp = (typeof global.KeyboardEvent === "function")
        ? new global.KeyboardEvent("keypress", { key: ch, code: code, keyCode: kc, which: kc, charCode: kc, bubbles: true, cancelable: true, isTrusted: !!trusted, __trusted: (trusted ? __HOST_TOKEN : undefined), timeStamp: tNow + 1 })
        : new global.Event("keypress", { bubbles: true, cancelable: true, isTrusted: !!trusted, __trusted: (trusted ? __HOST_TOKEN : undefined), timeStamp: tNow + 1 });
      el.dispatchEvent(kp);

      curVal = curVal.slice(0, caret) + ch + curVal.slice(caret);
      caret += 1;
      if (editable) {
        /* Rich editors (Quill/ProseMirror) read the DOM via MutationObserver,
           so the text goes into textContent and the input event carries data. */
        el.textContent = curVal;
      } else {
        el.value = curVal;
      }

      var inp = new global.Event("input", { bubbles: true, cancelable: false, isTrusted: !!trusted, __trusted: (trusted ? __HOST_TOKEN : undefined), timeStamp: tNow + 2 });
      inp.data = ch;
      inp.inputType = "insertText";
      el.dispatchEvent(inp);

      if (isStealth) {
        var dwell = 25 + Math.round(Math.random() * 20);
        if (typeof global.__advanceClock === "function") global.__advanceClock(dwell);
      }
      var tUp = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : Date.now();

      var ku = (typeof global.KeyboardEvent === "function")
        ? new global.KeyboardEvent("keyup", { key: ch, code: code, keyCode: kc, which: kc, bubbles: true, cancelable: true, isTrusted: !!trusted, __trusted: (trusted ? __HOST_TOKEN : undefined), timeStamp: tUp })
        : new global.Event("keyup", { bubbles: true, cancelable: true, isTrusted: !!trusted, __trusted: (trusted ? __HOST_TOKEN : undefined), timeStamp: tUp });
      el.dispatchEvent(ku);
    }
    if (editable) {
      el._caretOffset = caret;
      var tEnd = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : Date.now();
      el.dispatchEvent(new global.Event("change", { bubbles: true, cancelable: false, isTrusted: !!trusted, __trusted: (trusted ? __HOST_TOKEN : undefined), timeStamp: tEnd }));
      __syncDocumentSelection(el);
      __notifySelectionChange();
      return true;
    }
    el._selStart = el._selEnd = caret;
    el.setAttribute("value", curVal);
    var tEnd2 = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : Date.now();
    el.dispatchEvent(new global.Event("change", { bubbles: true, cancelable: false, isTrusted: !!trusted, __trusted: (trusted ? __HOST_TOKEN : undefined), timeStamp: tEnd2 }));
    __syncDocumentSelection(el);
    __notifySelectionChange();
    return true;
  }

  var __hlTypePath = function (path, text, delays, stealth) {
    var el = global.__byPath(path);
    if (!el) return false;
    return __dispatchTypeSequence(el, text, delays, stealth);
  };

  var __hlActivateSelector = function (selector, text, delays, stealth, nth, gateOcclusion, mintTrusted) {
    /* mintTrusted (T12-D1): the HOST lane dispatches without it → trusted
       mints (the agent IS the user agent acting). The in-realm dosh SDK
       passes false: an in-realm script dispatch is programmatic, exactly
       like el.click(), and must never mint isTrusted:true. */
    var trusted = (mintTrusted !== false);
    var el = null;
    nth = Math.max(1, parseInt(nth, 10) || 1);
    if (nth <= 1) {
      if (global.document.getElementById(selector)) el = global.document.getElementById(selector);
      else el = global.document.querySelector(selector);
    } else {
      /* Identical siblings share one content identity and therefore one
         selector; the action surface disambiguates them with document-order
         occurrence suffixes (~2, ~3...). The Nth match of the selector is the
         addressed control — first-match-wins here made every sibling after
         the first unreachable (a phantom-control bug). */
      var am = global.document.querySelectorAll(selector);
      el = am && am.length >= nth ? am[nth - 1] : null;
    }
    if (!el) { global.__lastActionError = "element_not_found"; return false; }
    /* Element resolved: clear any stale error from a previous action. Later
       failure paths set it again explicitly. */
    global.__lastActionError = null;
    /* L10 occlusion gate: same `__isElementOccluded` contract `__clickPath`
       uses. A real browser does not deliver a click to a control hidden
       behind a covering overlay, so gated activation refuses and reports
       which element won hit-testing (`occluded_by:<selector>`). */
    if (gateOcclusion) {
      var occ = __occlusionVerdict(el);
      if (occ) {
        global.__lastActionError = "occluded_by:" + (occ.occluded_by || "unknown");
        return false;
      }
    }
    if (stealth !== undefined) global.__stealthMode = !!stealth;
    if (el.nodeName === "select") {
      if (__controlDisabled(el)) { global.__lastActionError = "control_disabled"; return false; }
      /* Typing into a select means choosing an option (by value, then by
         visible text) — never appending text to a value that is derived
         from the chosen option. A bare activate just focuses it. */
      if (typeof el.focus === "function") el.focus(true);
      if (text !== null && text !== undefined && text !== "") {
        return __selectByValueOrText(el, text, trusted);
      }
      return true;
    }
    if (text !== null && text !== undefined && text !== "") {
      return __dispatchTypeSequence(el, text, delays, stealth, trusted);
    }
    /* pre-focus removed: the cascade handles focus at the W3C position */
    var clickOk = false;
    clickOk = __nativeClickEl(el, trusted);
    if (!clickOk) {
      /* The native cascade returns false ONLY from the disabled-control
         refusal (spec: no click, no listeners, no navigation). The old
         fallback re-armed the click the guard just refused — a disabled
         button inside a disabled fieldset fired its onclick anyway. */
      global.__lastActionError = "control_disabled";
      return false;
      clickOk = true;
    }
    if (!clickOk) { global.__lastActionError = "click_refused"; return false; }
    var kind = (el.getAttribute("type") || "").toLowerCase();
    if (kind === "checkbox" || kind === "radio") {
      el.setAttribute("aria-checked", el.checked ? "true" : "false");
    }
    return true;
  };

  /* ---- Named key press (Enter/Tab/arrows/...) ---- */
  var __KEY_DEFS = {
    enter: { key: "Enter", code: "Enter", keyCode: 13 },
    tab: { key: "Tab", code: "Tab", keyCode: 9 },
    escape: { key: "Escape", code: "Escape", keyCode: 27 },
    backspace: { key: "Backspace", code: "Backspace", keyCode: 8 },
    delete: { key: "Delete", code: "Delete", keyCode: 46 },
    space: { key: " ", code: "Space", keyCode: 32 },
    arrowup: { key: "ArrowUp", code: "ArrowUp", keyCode: 38 },
    arrowdown: { key: "ArrowDown", code: "ArrowDown", keyCode: 40 },
    arrowleft: { key: "ArrowLeft", code: "ArrowLeft", keyCode: 37 },
    arrowright: { key: "ArrowRight", code: "ArrowRight", keyCode: 39 },
    home: { key: "Home", code: "Home", keyCode: 36 },
    end: { key: "End", code: "End", keyCode: 35 },
    pageup: { key: "PageUp", code: "PageUp", keyCode: 33 },
    pagedown: { key: "PageDown", code: "PageDown", keyCode: 34 }
  };

  function __keyEvent(type, def, extra) {
    var tNow = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : Date.now();
    var init = {
      key: def.key, code: def.code, keyCode: def.keyCode, which: def.keyCode,
      bubbles: true, cancelable: true, isTrusted: true, __trusted: __HOST_TOKEN, timeStamp: tNow
    };
    if (extra) { for (var k in extra) init[k] = extra[k]; }
    return (typeof global.KeyboardEvent === "function")
      ? new global.KeyboardEvent(type, init)
      : new global.Event(type, init);
  }

  function __formOf(el) {
    var f = el;
    while (f && f.nodeName !== "form") f = f.parentNode;
    return (f && f.nodeName === "form") ? f : null;
  }

  function __focusables() {
    if (!global.document || !global.document.querySelectorAll) return [];
    var els = global.document.querySelectorAll(
      "input, select, textarea, button, a[href], [tabindex], [contenteditable]"
    );
    var out = [];
    for (var i = 0; i < els.length; i++) {
      var el = els[i];
      if (__controlDisabled(el)) continue;
      var ti = el.getAttribute("tabindex");
      if (ti && Number(ti) < 0) continue;
      out.push(el);
    }
    return out;
  }

  /* C5: the missing desktop interaction vocabulary — dblclick,
     contextmenu, hover — as host-lane actions (trusted mints through the
     frozen dispatcher only, per T12-D1). */
  function __hlResolveTarget(selectorOrPath) {
    if (Array.isArray(selectorOrPath)) return global.__byPath(selectorOrPath);
    if (global.document.getElementById(selectorOrPath)) return global.document.getElementById(selectorOrPath);
    return global.document.querySelector(selectorOrPath);
  }
  function __hlEventPoint(el) {
    var rect = (typeof el.getBoundingClientRect === "function") ? el.getBoundingClientRect() : { left: 10, top: 10, width: 20, height: 20 };
    var cx = Math.round(rect.left + rect.width * 0.5);
    var cy = Math.round(rect.top + rect.height * 0.5);
    var t = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : 100.0;
    return { cx: cx, cy: cy, t: t };
  }
  function __hlCascadeEvent(el, kind, type, init, bub) {
    var Ctor = (kind === "pointer" && typeof global.PointerEvent === "function")
      ? global.PointerEvent
      : ((kind === "mouse" && typeof global.MouseEvent === "function") ? global.MouseEvent : global.Event);
    el.dispatchEvent(new Ctor(type, init));
  }
  function __hlDblClickFn(selectorOrPath, stealth) {
    /* Spec (UI Events): a double click is TWO full click sequences with
       detail 1 then 2, and a `dblclick` after the second click. Trusted
       coordinates and physiological dwell on both presses. */
    var el = __hlResolveTarget(selectorOrPath);
    if (!el) { global.__lastActionError = "element_not_found"; return false; }
    if (__controlDisabled(el)) { global.__lastActionError = "control_disabled"; return false; }
    if (stealth !== undefined) global.__stealthMode = !!stealth;
    var pt = __hlEventPoint(el);
    function mkInit(extra, detail) {
      var o = { clientX: pt.cx, clientY: pt.cy, pageX: pt.cx, pageY: pt.cy,
                screenX: pt.cx + 50, screenY: pt.cy + 100, bubbles: true,
                cancelable: true, __trusted: __HOST_TOKEN, timeStamp: pt.t,
                detail: detail || 1 };
      for (var k in extra) o[k] = extra[k];
      return o;
    }
    for (var round = 1; round <= 2; round++) {
      var detail = round; /* 1 then 2 */
      __hlCascadeEvent(el, "pointer", "pointerover", mkInit({ pointerId: 1 }));
      __hlCascadeEvent(el, "mouse", "mouseover", mkInit({}));
      __hlCascadeEvent(el, "pointer", "pointermove", mkInit({ pointerId: 1 }));
      pt.t += 40 + Math.round(Math.random() * 15);
      __hlCascadeEvent(el, "pointer", "pointerdown", mkInit({ pointerId: 1, button: 0, buttons: 1, pressure: 0.5 }));
      __hlCascadeEvent(el, "mouse", "mousedown", mkInit({ button: 0, buttons: 1, detail: detail }));
      if (typeof el.focus === "function" && (el.nodeName === "input" || el.nodeName === "textarea" || el.nodeName === "select" || el.nodeName === "button" || el.nodeName === "a" || el.hasAttribute("tabindex"))) {
        el.focus(true);
      }
      pt.t += 45 + Math.round(Math.random() * 20);
      __hlCascadeEvent(el, "pointer", "pointerup", mkInit({ pointerId: 1, button: 0, buttons: 0, pressure: 0 }));
      __hlCascadeEvent(el, "mouse", "mouseup", mkInit({ button: 0, buttons: 0, detail: detail }));
      __hlCascadeEvent(el, "mouse", "click", mkInit({ button: 0, buttons: 0, detail: detail }));
      if (round === 2) {
        __hlCascadeEvent(el, "mouse", "dblclick", mkInit({ button: 0, buttons: 0, detail: 2 }));
      }
      __hlCascadeEvent(el, "pointer", "pointerout", mkInit({ pointerId: 1 }));
      __hlCascadeEvent(el, "mouse", "mouseout", mkInit({}));
    }
    return true;
  }
  function __hlHoverFn(selectorOrPath, stealth) {
    /* Hover = the pointer prelude WITHOUT any press: over/enter/move land
       on the element; no leave tail (the pointer stays). This is the
       hover-with-intent the drag prelude lacked (it hovered at (0,0)). */
    var el = __hlResolveTarget(selectorOrPath);
    if (!el) { global.__lastActionError = "element_not_found"; return false; }
    if (stealth !== undefined) global.__stealthMode = !!stealth;
    var pt = __hlEventPoint(el);
    function mkInit(extra, bub) {
      var o = { clientX: pt.cx, clientY: pt.cy, pageX: pt.cx, pageY: pt.cy,
                screenX: pt.cx + 50, screenY: pt.cy + 100, bubbles: bub !== false,
                cancelable: true, __trusted: __HOST_TOKEN, timeStamp: pt.t };
      for (var k in extra) o[k] = extra[k];
      return o;
    }
    __hlCascadeEvent(el, "pointer", "pointerover", mkInit({ pointerId: 1 }));
    __hlCascadeEvent(el, "mouse", "mouseover", mkInit({}));
    __hlCascadeEvent(el, "pointer", "pointerenter", mkInit({ pointerId: 1 }, false));
    __hlCascadeEvent(el, "mouse", "mouseenter", mkInit({}, false));
    pt.t += 30 + Math.round(Math.random() * 20);
    __hlCascadeEvent(el, "pointer", "pointermove", mkInit({ pointerId: 1 }));
    __hlCascadeEvent(el, "mouse", "mousemove", mkInit({}));
    return true;
  }
  function __hlContextMenuFn(selectorOrPath, stealth) {
    /* Right-click: pointerdown/mousedown with button 2, then the
       contextmenu event (spec order; no click for secondary buttons). */
    var el = __hlResolveTarget(selectorOrPath);
    if (!el) { global.__lastActionError = "element_not_found"; return false; }
    if (stealth !== undefined) global.__stealthMode = !!stealth;
    var pt = __hlEventPoint(el);
    function mkInit(extra) {
      var o = { clientX: pt.cx, clientY: pt.cy, pageX: pt.cx, pageY: pt.cy,
                screenX: pt.cx + 50, screenY: pt.cy + 100, bubbles: true,
                cancelable: true, __trusted: __HOST_TOKEN, timeStamp: pt.t };
      for (var k in extra) o[k] = extra[k];
      return o;
    }
    __hlCascadeEvent(el, "pointer", "pointerover", mkInit({ pointerId: 1 }));
    __hlCascadeEvent(el, "mouse", "mouseover", mkInit({}));
    __hlCascadeEvent(el, "pointer", "pointerdown", mkInit({ pointerId: 1, button: 2, buttons: 2, pressure: 0.5 }));
    __hlCascadeEvent(el, "mouse", "mousedown", mkInit({ button: 2, buttons: 2 }));
    pt.t += 40 + Math.round(Math.random() * 20);
    __hlCascadeEvent(el, "pointer", "pointerup", mkInit({ pointerId: 1, button: 2, buttons: 0, pressure: 0 }));
    __hlCascadeEvent(el, "mouse", "mouseup", mkInit({ button: 2, buttons: 0 }));
    __hlCascadeEvent(el, "mouse", "contextmenu", mkInit({ button: 2, buttons: 0 }));
    return true;
  }

  /* T12-D1: the key-press lane is closure-private (host lane only). The
     old public global let page scripts mint trusted keydown/keypress and
     drive implicit submission on demand. */
  function __pressKeyFn(selectorOrPath, keyName, stealth) {
    var el;
    if (Array.isArray(selectorOrPath)) el = global.__byPath(selectorOrPath);
    else if (global.document.getElementById(selectorOrPath)) el = global.document.getElementById(selectorOrPath);
    else el = global.document.querySelector(selectorOrPath);
    if (!el) return false;
    /* Disabled form controls are not focusable and receive no key events. */
    var pkTag = el.nodeName.toLowerCase();
    if (__controlDisabled(el) && (pkTag === "input" || pkTag === "textarea" || pkTag === "select" || pkTag === "button")) {
      return false;
    }
    if (typeof el.focus === "function" && el.nodeName.toLowerCase() !== "body") el.focus();
    var lower = String(keyName || "").toLowerCase();
    var def = __KEY_DEFS[lower];
    if (!def) return false;

    var kd = __keyEvent("keydown", def);
    var prevented = !el.dispatchEvent(kd);

    /* keypress fires for keys that produce text (Enter, Space) in real engines */
    if (lower === "enter" || lower === "space") {
      el.dispatchEvent(__keyEvent("keypress", def, lower === "space" ? { charCode: 32 } : null));
    }

    if (!prevented && !kd.defaultPrevented) {
      var tag = el.nodeName.toLowerCase();
      if (lower === "enter") {
        if (tag === "input") {
          /* Implicit submission: Enter in a single-line input submits its form. */
          var form = __formOf(el);
          if (form) {
            var subEv = (typeof global.Event === "function")
              ? new global.Event("submit", { bubbles: true, cancelable: true, isTrusted: true, __trusted: __HOST_TOKEN })
              : { type: "submit", target: form, bubbles: true, cancelable: true, isTrusted: true };
            form.dispatchEvent(subEv);
            if (!subEv.defaultPrevented && typeof form.submit === "function") {
              try { form.submit(); } catch (e) {}
            }
          }
        } else if (el.isContentEditable || tag === "textarea") {
          /* L7: the newline lands at the caret, not blindly at the end. */
          __insertAtCaret(el, "\n");
          var nlEv = new global.Event("input", { bubbles: true, cancelable: false, isTrusted: true, __trusted: __HOST_TOKEN });
          nlEv.data = "\n";
          nlEv.inputType = "insertLineBreak";
          el.dispatchEvent(nlEv);
        }
      } else if (lower === "tab") {
        var list = __focusables();
        var idx = list.indexOf(el);
        if (idx !== -1 && list.length > 1) {
          var next = list[(idx + 1) % list.length];
          if (typeof next.focus === "function") next.focus(true);
        }
      } else if ((lower === "arrowup" || lower === "arrowdown") && tag === "select") {
        var opts = (typeof el.getElementsByTagName === "function")
          ? el.getElementsByTagName("option")
          : [];
        if (opts.length) {
          var cur = el.selectedIndex;
          var dir = lower === "arrowdown" ? 1 : -1;
          var ni = cur + dir;
          if (ni >= 0 && ni < opts.length) {
            el.__selectDeselected = false;
            __selectSetChoice(el, ni);
            el.dispatchEvent(new global.Event("input", { bubbles: true, isTrusted: true, __trusted: __HOST_TOKEN }));
            el.dispatchEvent(new global.Event("change", { bubbles: true, isTrusted: true, __trusted: __HOST_TOKEN }));
          }
        }
      } else if (lower === "backspace") {
        /* L7: delete at the caret (or the active selection first), matching
           the real keyboard contract. */
        __deleteBackwardAtCaret(el);
        var bsEv = new global.Event("input", { bubbles: true, cancelable: false, isTrusted: true, __trusted: __HOST_TOKEN });
        bsEv.inputType = "deleteContentBackward";
        el.dispatchEvent(bsEv);
      } else if (lower === "space") {
        if (tag === "button" || tag === "a") {
          __nativeClickEl(el);
          __insertAtCaret(el, " ");
          var spEv = new global.Event("input", { bubbles: true, cancelable: false, isTrusted: true, __trusted: __HOST_TOKEN });
          spEv.data = " ";
          spEv.inputType = "insertText";
          el.dispatchEvent(spEv);
        }
      } else if (lower === "escape") {
        /* Spec: pressing Escape on an open dialog fires a cancelable
           'cancel' event. If not prevented, it closes the dialog. */
        var dlg = null;
        var escNode = el;
        while (escNode) {
          if (escNode.nodeName === "dialog" && escNode.hasAttribute && escNode.hasAttribute("open")) {
            dlg = escNode;
            break;
          }
          escNode = escNode.parentNode;
        }
        if (!dlg) {
          var allDlgs = (global.document && typeof global.document.getElementsByTagName === "function")
            ? global.document.getElementsByTagName("dialog")
            : [];
          for (var di = allDlgs.length - 1; di >= 0; di--) {
            if (allDlgs[di].hasAttribute && allDlgs[di].hasAttribute("open")) {
              dlg = allDlgs[di];
              break;
            }
          }
        }
        if (dlg) {
          var cancelEv = new global.Event("cancel", { bubbles: false, cancelable: true });
          dlg.dispatchEvent(cancelEv);
          if (!cancelEv.defaultPrevented && typeof dlg.close === "function") {
            dlg.close();
          }
        }
        var escDoc = global.document;
        if (escDoc && escDoc.__openAutoPopovers && escDoc.__openAutoPopovers.length > 0) {
          var topPop = escDoc.__openAutoPopovers[escDoc.__openAutoPopovers.length - 1];
          if (topPop && topPop.__popoverOpen && typeof topPop.hidePopover === "function") {
            try { topPop.hidePopover(); } catch (e) {}
          }
        }
      }
    }

    el.dispatchEvent(__keyEvent("keyup", def));
    return true;
  };

  /* E2: the text-selection drag lane. A real browser distinguishes dragging
     a draggable ELEMENT (DnD lane) from dragging across SELECTABLE TEXT
     (mousedown on text, extend, mouseup → a real selection + events). This
     engine has no hit-testing, so the lane is addressed by the plain text
     container and the character offsets the drag spans — a distinct lane
     from __dragSelector/__dragPath, modeling the same observable contract:
     mousedown → selection extends → 'selectstart'/'select'/selectionchange
     fire → mouseup. No click fires (a selection drag is not a click). */
  /* T12-D1: host-lane only (was a public global). */
  function __selectTextFn(selector, start, end) {
    var el = null;
    if (typeof selector === "string") {
      el = global.document.getElementById(selector) || global.document.querySelector(selector);
    } else if (selector && selector.nodeType) {
      el = selector;
    }
    if (!el) { global.__lastActionError = "element_not_found"; return JSON.stringify({ ok: false, error: "element_not_found" }); }
    var isField = __isTextEditable(el);
    var isEditable = !!el.isContentEditable;
    if (!isField && !isEditable) {
      global.__lastActionError = "not_selectable_text";
      return JSON.stringify({ ok: false, error: "not_selectable_text" });
    }
    if (typeof el.focus === "function") el.focus();
    var len = isField ? String(el.value || "").length : String(el.textContent || "").length;
    var s = parseInt(start, 10) || 0;
    var e = (end === undefined || end === null) ? len : parseInt(end, 10);
    if (s < 0) s = 0;
    if (e > len) e = len;
    if (s > e) { var swap = s; s = e; e = swap; }

    var rect = (typeof el.getBoundingClientRect === "function") ? el.getBoundingClientRect() : { left: 10, top: 10, width: 20, height: 20 };
    var cx = Math.round(rect.left + rect.width / 2), cy = Math.round(rect.top + rect.height / 2);
    var t = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : 100.0;
    var downInit = { clientX: cx, clientY: cy, pageX: cx, pageY: cy, button: 0, buttons: 1, bubbles: true, cancelable: true, isTrusted: true, __trusted: __HOST_TOKEN, timeStamp: t };
    var upX = cx + Math.max(1, Math.round((e - s) * 6));
    var upInit = { clientX: upX, clientY: cy, pageX: upX, pageY: cy, button: 0, buttons: 0, bubbles: true, cancelable: true, isTrusted: true, __trusted: __HOST_TOKEN, timeStamp: t + 1 };
    if (typeof global.PointerEvent === "function") el.dispatchEvent(new global.PointerEvent("pointerdown", downInit));
    el.dispatchEvent((typeof global.MouseEvent === "function") ? new global.MouseEvent("mousedown", downInit) : new global.Event("mousedown", downInit));
    /* selectstart: spec — a new selection is beginning on this document. */
    try {
      el.dispatchEvent(new global.Event("selectstart", { bubbles: true, cancelable: true, isTrusted: true, __trusted: __HOST_TOKEN, timeStamp: t }));
    } catch (e2) {}
    /* The selection the drag produced (L7 selection model). */
    var selected = "";
    try {
      if (isField) {
        el.setSelectionRange(s, e);
        selected = String(el.value || "").substring(s, e);
      } else {
        var sel = global.getSelection();
        sel.removeAllRanges();
        var r = new global.Range();
        r.setStart(el, s);
        r.setEnd(el, e);
        sel.addRange(r);
        el._caretOffset = e;
        __notifySelectionChange();
        selected = String(el.textContent || "").substring(s, e);
      }
    } catch (e3) {
      global.__lastActionError = "selection_failed";
      return JSON.stringify({ ok: false, error: "selection_failed" });
    }
    /* input/textarea fire 'select' when text is selected. */
    if (isField) {
      el.dispatchEvent(new global.Event("select", { bubbles: true, cancelable: false, isTrusted: true, __trusted: __HOST_TOKEN, timeStamp: t }));
    }
    if (typeof global.PointerEvent === "function") el.dispatchEvent(new global.PointerEvent("pointerup", upInit));
    el.dispatchEvent((typeof global.MouseEvent === "function") ? new global.MouseEvent("mouseup", upInit) : new global.Event("mouseup", upInit));
    global.__lastActionError = null;
    return JSON.stringify({ ok: true, selected: selected, start: s, end: e });
  };

  function __executeDrag(el, dx, dy, steps, trajectory, stealth) {
    if (!el) return false;
    dx = Number(dx) || 0;
    dy = Number(dy) || 0;
    var isStealth = (stealth !== undefined) ? !!stealth : (Array.isArray(trajectory) || !!global.__stealthMode);
    var traj = Array.isArray(trajectory) && trajectory.length ? trajectory : null;
    var startX = 0;
    var startY = 0;
    if (traj && traj[0]) {
      startX = (traj[0].x !== undefined) ? (traj[0].x - (traj[0].movementX || 0)) : 0;
      startY = (traj[0].y !== undefined) ? (traj[0].y - (traj[0].movementY || 0)) : 0;
    }

    var t = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : 100.0;
    var hoverInit = { clientX: startX, clientY: startY, pageX: startX, pageY: startY, screenX: startX + 50, screenY: startY + 100, bubbles: true, cancelable: true, isTrusted: true, __trusted: __HOST_TOKEN, timeStamp: t };
    if (typeof global.PointerEvent === "function") el.dispatchEvent(new global.PointerEvent("pointerover", hoverInit));
    if (typeof global.MouseEvent === "function") el.dispatchEvent(new global.MouseEvent("mouseover", hoverInit));
    if (typeof global.PointerEvent === "function") el.dispatchEvent(new global.PointerEvent("pointerenter", hoverInit));
    if (typeof global.MouseEvent === "function") el.dispatchEvent(new global.MouseEvent("mouseenter", hoverInit));

    if (isStealth) {
      var preDelay = 25 + Math.round(Math.random() * 20);
      if (typeof global.__advanceClock === "function") global.__advanceClock(preDelay);
      t = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : t + preDelay;
    }

    var downInit = { clientX: startX, clientY: startY, pageX: startX, pageY: startY, screenX: startX + 50, screenY: startY + 100, button: 0, buttons: 1, pressure: 0.5, pointerId: 1, bubbles: true, cancelable: true, isTrusted: true, __trusted: __HOST_TOKEN, timeStamp: t };
    if (typeof global.PointerEvent === "function") el.dispatchEvent(new global.PointerEvent("pointerdown", downInit));
    var mdEv = (typeof global.MouseEvent === "function") ? new global.MouseEvent("mousedown", downInit) : new global.Event("mousedown", downInit);
    el.dispatchEvent(mdEv);

    /* Native HTML5 drag & drop: ONLY a draggable=true source initiates it
       (spec: a real browser fires no DnD for a non-draggable element, even
       one with dragstart listeners — those pages drive via mouse events; the
       old dragstart-listener heuristic produced phantom drag sequences).
       The sequence carries a real DataTransfer — dragstart (cancelable:
       preventDefault aborts; the source declares effectAllowed), drag per
       step, dragenter/dragover/drop negotiated on the element under the
       translated source box, dragend on the source. Pages with only mouse
       listeners keep the plain pointer lane. */
    var nativeDrag = false;
    var dragDT = null;
    var wantsNativeDrag = (el.getAttribute("draggable") || "").toLowerCase() === "true";
    if (wantsNativeDrag && typeof global.DragEvent === "function" && typeof global.DataTransfer === "function") {
      dragDT = new global.DataTransfer();
      dragDT.__phase = "dragstart";
      var dsInit = { bubbles: true, cancelable: true, isTrusted: true, __trusted: __HOST_TOKEN, clientX: startX, clientY: startY, button: 0, buttons: 1, dataTransfer: dragDT, timeStamp: t };
      var dsEv = new global.DragEvent("dragstart", dsInit);
      el.dispatchEvent(dsEv);
      dragDT.__phase = null;
      nativeDrag = !dsEv.defaultPrevented;
    }
    /* Innermost laid-out box containing a document-space point. */
    function __dragHitTest(px, py) {
      var doc = global.document;
      if (!doc) return null;
      var root = doc.body || doc.documentElement;
      if (!root || typeof root.getBoundingClientRect !== "function") return null;
      root.getBoundingClientRect(); // ensure layout
      var best = null, bestArea = Infinity;
      (function walk(n) {
        if (!n || n.nodeType !== 1) return;
        var b = __SNAP_wmapGet.call(__BOX, n);
        if (b && b.width > 0 && b.height > 0 && px >= b.x && px <= b.x + b.width && py >= b.y && py <= b.y + b.height) {
          var area = b.width * b.height;
          if (area <= bestArea) { best = n; bestArea = area; }
        }
        (n.childNodes || []).forEach(function (c) { if (c.nodeType === 1) walk(c); });
      })(root);
      return best;
    }
    var dragDropTarget = null;
    if (nativeDrag) {
      var srcBox = (typeof el.getBoundingClientRect === "function") ? el.getBoundingClientRect() : { x: 0, y: 0, width: 0, height: 0 };
      dragDropTarget = __dragHitTest(srcBox.x + dx, srcBox.y + dy);
      /* No element under the translated source box: a real browser drops
         NOTHING (dragend only) — the old `|| el` fallback "dropped" on the
         source's own position and reported a drop that never happened. */
    }

    if (isStealth) {
      var hesitation = 35 + Math.round(Math.random() * 25);
      if (typeof global.__advanceClock === "function") global.__advanceClock(hesitation);
    }

    if (!traj) {
      traj = [];
      if (isStealth) {
        var n = Math.max(3, Math.min(50, Number(steps) || 16));
        var prevX = startX, prevY = startY;
        for (var i = 1; i <= n; i++) {
          var prog = i / n;
          var ease = 3 * prog * prog - 2 * prog * prog * prog;
          var curX = (i === n) ? (startX + dx) : Math.round(startX + dx * ease);
          var jitter = (i === n) ? 0 : (Math.random() - 0.5) * 1.5;
          var curY = (i === n) ? (startY + dy) : Math.round(startY + dy * ease + jitter);
          var stepDt = 10 + Math.round(Math.random() * 6);
          traj.push({ x: curX, y: curY, movementX: curX - prevX, movementY: curY - prevY, dt: stepDt });
          prevX = curX;
          prevY = curY;
        }
      } else {
        var fastSteps = Math.max(2, Math.min(6, Number(steps) || 3));
        var pX = startX, pY = startY;
        for (var fi = 1; fi <= fastSteps; fi++) {
          var fProg = fi / fastSteps;
          var fX = (fi === fastSteps) ? (startX + dx) : Math.round(startX + dx * fProg);
          var fY = (fi === fastSteps) ? (startY + dy) : Math.round(startY + dy * fProg);
          traj.push({ x: fX, y: fY, movementX: fX - pX, movementY: fY - pY, dt: 0 });
          pX = fX;
          pY = fY;
        }
      }
    }

    var lastX = startX;
    var lastY = startY;
    for (var s = 0; s < traj.length; s++) {
      var step = traj[s];
      var stepX = (step.x !== undefined) ? step.x : (startX + (step[0] || 0));
      var stepY = (step.y !== undefined) ? step.y : (startY + (step[1] || 0));
      var mvX = (step.movementX !== undefined) ? step.movementX : (stepX - lastX);
      var mvY = (step.movementY !== undefined) ? step.movementY : (stepY - lastY);

      if (isStealth && step.dt) {
        if (typeof global.__advanceClock === "function") global.__advanceClock(step.dt);
      }
      t = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : t + (step.dt || 0);

      var moveInit = {
        clientX: stepX,
        clientY: stepY,
        pageX: stepX,
        pageY: stepY,
        screenX: stepX + 50,
        screenY: stepY + 100,
        movementX: mvX,
        movementY: mvY,
        button: 0,
        buttons: 1,
        pressure: 0.5,
        pointerId: 1,
        bubbles: true,
        cancelable: true,
        isTrusted: true,
        __trusted: __HOST_TOKEN,
        timeStamp: t,
      };
      var moveTarget = _activePointerCaptures[1] || el;
      if (typeof global.PointerEvent === "function") moveTarget.dispatchEvent(new global.PointerEvent("pointermove", moveInit));
      var mmEv = (typeof global.MouseEvent === "function") ? new global.MouseEvent("mousemove", moveInit) : new global.Event("mousemove", moveInit);
      moveTarget.dispatchEvent(mmEv);
      lastX = stepX;
      lastY = stepY;
      if (nativeDrag && typeof global.DragEvent === "function") {
        try {
          el.dispatchEvent(new global.DragEvent("drag", { bubbles: true, cancelable: true, isTrusted: true, __trusted: __HOST_TOKEN, clientX: stepX, clientY: stepY, button: 0, buttons: 1, dataTransfer: dragDT, timeStamp: t }));
        } catch (e) {}
      }
    }

    if (isStealth) {
      var postHesitation = 15 + Math.round(Math.random() * 15);
      if (typeof global.__advanceClock === "function") global.__advanceClock(postHesitation);
      t = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : t + postHesitation;
    }

    var upInit = {
      clientX: startX + dx,
      clientY: startY + dy,
      pageX: startX + dx,
      pageY: startY + dy,
      screenX: startX + dx + 50,
      screenY: startY + dy + 100,
      button: 0,
      buttons: 0,
      pressure: 0,
      pointerId: 1,
      bubbles: true,
      cancelable: true,
      isTrusted: true,
      __trusted: __HOST_TOKEN,
      timeStamp: t,
    };
    var upTarget = _activePointerCaptures[1] || el;
    if (typeof global.PointerEvent === "function") upTarget.dispatchEvent(new global.PointerEvent("pointerup", upInit));
    var muEv = (typeof global.MouseEvent === "function") ? new global.MouseEvent("mouseup", upInit) : new global.Event("mouseup", upInit);
    upTarget.dispatchEvent(muEv);
    if (_activePointerCaptures[1]) {
      _activePointerCaptures[1].releasePointerCapture(1);
    }
    if (nativeDrag && typeof global.DragEvent === "function") {
      var endInit = { bubbles: true, cancelable: true, isTrusted: true, __trusted: __HOST_TOKEN, clientX: startX + dx, clientY: startY + dy, button: 0, buttons: 0, dataTransfer: dragDT, timeStamp: t };
      /* Spec: drop is delivered ONLY if the target cancels dragover
         (preventDefault signals acceptance) AND the negotiated drag
         operation is not "none". The operation is negotiated per the
         processing model: before dragenter and dragover the user agent
         initializes dropEffect to the default for the source's declared
         effectAllowed; the listener may override it (validated: sets
         outside effectAllowed's allowed set are ignored); a canceled
         dragover sets the operation to the resulting dropEffect. */
      var dropAccepted = false;
      var finalEffect = "none";
      if (dragDropTarget) {
        try {
          dragDT.__phase = "negotiate";
          dragDT.__dropEffect = __defaultDropEffect(dragDT.__effectAllowed);
          var entEv = new global.DragEvent("dragenter", endInit);
          dragDropTarget.dispatchEvent(entEv);
          dragDT.__dropEffect = __defaultDropEffect(dragDT.__effectAllowed);
          var ovEv = new global.DragEvent("dragover", endInit);
          dragDropTarget.dispatchEvent(ovEv);
          if (ovEv.defaultPrevented) {
            var eff = dragDT.__dropEffect;
            if (!__effectPermits(dragDT.__effectAllowed, eff)) {
              eff = __defaultDropEffect(dragDT.__effectAllowed);
            }
            if (eff !== "none") {
              dropAccepted = true;
              finalEffect = eff;
              dragDT.__dropEffect = eff;
              dragDT.__phase = "drop";
              dragDropTarget.dispatchEvent(new global.DragEvent("drop", endInit));
            } else {
              dragDropTarget.dispatchEvent(new global.DragEvent("dragleave", endInit));
            }
          } else {
            dragDropTarget.dispatchEvent(new global.DragEvent("dragleave", endInit));
          }
        } catch (e) {}
      }
      /* dragend always fires on the source (spec), accepted or not, carrying
         the negotiated operation in dropEffect: the source learns what
         happened ("move" means it should remove the original item, etc.). */
      dragDT.__phase = "dragend";
      dragDT.__dropEffect = finalEffect;
      try {
        el.dispatchEvent(new global.DragEvent("dragend", endInit));
      } catch (e) {}
      dragDT.__phase = null;
    }
    return true;
  }

  var __hlDragSelector = function (selector, dx, dy, steps, trajectory, stealth, nth) {
    var el = null;
    nth = Math.max(1, parseInt(nth, 10) || 1);
    if (nth <= 1) {
      if (global.document.getElementById(selector)) el = global.document.getElementById(selector);
      else el = global.document.querySelector(selector);
    } else {
      /* Identical siblings share one selector; the surface disambiguates by
         document-order occurrence. The Nth match is the addressed handle. */
      var dm = global.document.querySelectorAll(selector);
      el = dm && dm.length >= nth ? dm[nth - 1] : null;
    }
    if (!el) return false;
    return __executeDrag(el, dx, dy, steps, trajectory, stealth);
  };
  var __hlDragPath = function (path, dx, dy, steps, trajectory, stealth) {
    var el = global.__byPath(path);
    if (!el) return false;
    return __executeDrag(el, dx, dy, steps, trajectory, stealth);
  };
var __hlSubmitPath = function (path) {
    var el = global.__byPath(path);
    if (!el) return false;
    var form = el.nodeName === "form" ? el : null;
    var n = el;
    while (!form && n) { if (n.nodeName === "form") form = n; n = n.parentNode; }
    var ev = new global.Event("submit", { bubbles: true, cancelable: true });
    el.dispatchEvent(ev);
    if (ev.defaultPrevented) return "prevented";
    var submitter = (el.nodeName === "button" || el.nodeName === "input") ? el : null;
    if (form && typeof form.submit === "function") {
      /* el is the agent-clicked control (a submit button): it is the
         submitter and contributes its own name/value pair. */
      try { form.submit(submitter); } catch (e) {}
    }
    var fm = form ? (form.getAttribute("method") || "GET").toUpperCase() : "";
    if (submitter && typeof submitter.getAttribute === "function" && submitter.getAttribute("formmethod")) {
      fm = submitter.getAttribute("formmethod").toUpperCase();
    }
    if (fm === "DIALOG") return "dialog";
    return "submitted";
  };
  /* T12-D1: host-lane only (was a public global — pages could submit any
     form by index without a click). */
  function __submitFormByIndexFn(index) {
    var forms = (global.document || { getElementsByTagName: function () { return []; } })
      .getElementsByTagName("form");
    var form = forms[index];
    if (!form) return "missing";
    var ev = new global.Event("submit", { bubbles: true, cancelable: true });
    form.dispatchEvent(ev);
    if (ev.defaultPrevented) return "prevented";
    if (typeof form.submit === "function") { try { form.submit(); } catch (e) {} }
    var fm = (form.getAttribute("method") || "GET").toUpperCase();
    if (fm === "DIALOG") return "dialog";
    return "submitted";
  };
  /* T12-D1: host-lane only (was a public global — pages could mint trusted
     input/change pairs and forge field values without the action gates). */
  function __setFormFieldsFn(index, fieldsJson) {
    var doc = global.document;
    if (!doc) return false;
    var forms = doc.getElementsByTagName("form");
    var form = forms[index];
    if (!form) return false;
    var fields = {};
    try { fields = JSON.parse(String(fieldsJson || "{}")); } catch (e) { fields = {}; }
    var els = form.querySelectorAll("input, textarea, select");
    els.forEach(function (el) {
      var name = el.getAttribute("name") || el.getAttribute("id") || "";
      if (!name || !(name in fields)) return;
      var tag = el.nodeName;
      var typ = (el.getAttribute("type") || "").toLowerCase();
      var val = fields[name];
      if (typ === "checkbox" || typ === "radio") {
        var want = val === true || val === "true" || val === "1" || val === el.getAttribute("value");
        el.checked = !!want;
      } else {
        el.value = String(val);
      }
      el.dispatchEvent(new global.Event("input", { bubbles: true, isTrusted: true, __trusted: __HOST_TOKEN }));
      el.dispatchEvent(new global.Event("change", { bubbles: true, isTrusted: true, __trusted: __HOST_TOKEN }));
    });
    return true;
  };

  Object.defineProperty(Element.prototype, "files", {
    get: function () {
      if (this.nodeName === "input" && (this.getAttribute("type") || "").toLowerCase() === "file") {
        if (!this._files) this._files = new global.FileList([]);
        return this._files;
      }
      return undefined;
    },
    set: function (val) {
      if (this.nodeName === "input" && (this.getAttribute("type") || "").toLowerCase() === "file") {
        if (val && typeof val.item === "function" && "length" in val) {
          this._files = val;
        } else if (Array.isArray(val)) {
          this._files = new global.FileList(val);
        } else {
          this._files = new global.FileList(val ? [val] : []);
        }
        if (this._files.length > 0 && this._files[0]) {
          this.value = "C:\\fakepath\\" + this._files[0].name;
          this.setAttribute("value", this.value);
        } else {
          this.value = "";
          this.removeAttribute("value");
        }
      }
    },
    configurable: true
  });

  /* T12-D1: host-lane only (was a public global — pages could set el.files
     and mint trusted input/change events). */
  function __uploadFilesFn(selectorOrPath, filesList) {
    var el = null;
    if (Array.isArray(selectorOrPath)) {
      el = global.__byPath(selectorOrPath);
    } else {
      if (global.document.getElementById(selectorOrPath)) el = global.document.getElementById(selectorOrPath);
      else el = global.document.querySelector(selectorOrPath);
    }
    if (!el) return false;
    var fileObjs = [];
    var list = Array.isArray(filesList) ? filesList : (filesList ? [filesList] : []);
    for (var i = 0; i < list.length; i++) {
      var item = list[i];
      if (typeof item === "string") {
        item = { name: item, content: "" };
      }
      var name = item.name || ("file_" + i);
      var b64in = item.contentB64 || item.content_b64;
      var isBinary = false;
      var content;
      if (b64in) {
        /* Base64 of raw bytes: decode to a one-char-per-byte Latin-1 string so
           binary payloads (video, images, any bytes) stay byte-exact. */
        content = global.atob(String(b64in));
        isBinary = true;
      } else {
        content = item.content != null ? item.content : "";
      }
      var mime = item.type || "application/octet-stream";
      var lastMod = Number(item.lastModified) || Date.now();
      var fObj = new global.File([content], name, { type: mime, lastModified: lastMod });
      if (isBinary) {
        fObj._binary = true;
        fObj.size = fObj._content.length;
      }
      fileObjs.push(fObj);
    }
    el.files = new global.FileList(fileObjs);
    if (typeof el.focus === "function") el.focus(true);
    var tNow = (global.performance && typeof global.performance.now === "function") ? global.performance.now() : Date.now();
    el.dispatchEvent(new global.Event("input", { bubbles: true, cancelable: false, isTrusted: true, __trusted: __HOST_TOKEN, timeStamp: tNow }));
    el.dispatchEvent(new global.Event("change", { bubbles: true, cancelable: false, isTrusted: true, __trusted: __HOST_TOKEN, timeStamp: tNow + 1 }));
    return true;
  };

  /* ---- Agent-Native Layer & Topological Occlusion Inspector ---- */
  function __nodeSelector(el) {
    if (!el || el.nodeType !== 1) return "";
    var tag = (el.nodeName || "div").toLowerCase();
    var id = el.getAttribute && el.getAttribute("id");
    if (id) return tag + "#" + id;
    var cls = (el.getAttribute && el.getAttribute("class")) || "";
    var tokens = cls.trim().split(/\s+/).filter(Boolean).slice(0, 2);
    if (tokens.length) return tag + "." + tokens.join(".");
    var name = el.getAttribute && el.getAttribute("name");
    if (name) return tag + "[name=\"" + name + "\"]";
    return tag;
  }

  function __nodeLabel(el) {
    if (!el || el.nodeType !== 1) return "";
    var aria = (el.getAttribute && (el.getAttribute("aria-label") || el.getAttribute("title") || el.getAttribute("placeholder") || el.getAttribute("alt"))) || "";
    if (aria) return String(aria).trim().slice(0, 80);
    var txt = String(el.textContent || "").replace(/\s+/g, " ").trim();
    if (txt) return txt.slice(0, 80);
    return (el.getAttribute && (el.getAttribute("value") || el.getAttribute("name") || el.getAttribute("id"))) || "";
  }

  global.__inspectLayers = function () {
    var doc = global.document;
    if (!doc) return JSON.stringify({ strata: {}, occlusions: [], honeypots: [], scrollers: [] });
    __ensureLayout(doc);
    var vw = Number(global.innerWidth) || 1280;
    var vh = Number(global.innerHeight) || 720;
    var viewportArea = Math.max(1, vw * vh);
    var strata = {
      L0_FLOW: [],
      L1_CHROME: [],
      L2_SCROLLER: [],
      L3_OVERLAY: [],
      L4_HIDDEN: [],
      /* R4: the paint stack's promoted elements and their ::backdrop
         pseudo-boxes. Reported FIRST-CLASS: an agent reasoning about
         occlusion must see what is above everything else. */
      TOP_LAYER: [],
      BACKDROPS: []
    };
    var overlays = [];
    var interactiveControls = [];
    var honeypots = [];
    var scrollers = [];
    var orderSeq = 0;

    function isInteractive(el) {
      var tag = (el.nodeName || "").toLowerCase();
      if (tag === "a" || tag === "button" || tag === "input" || tag === "select" || tag === "textarea" || tag === "summary") return true;
      var role = (el.getAttribute && (el.getAttribute("role") || "")).toLowerCase();
      if (role === "button" || role === "link" || role === "checkbox" || role === "menuitem" || role === "tab" || role === "switch" || role === "combobox") return true;
      if (el.getAttribute && (el.getAttribute("onclick") != null || el.getAttribute("contenteditable") != null)) return true;
      return false;
    }

    /* R4: report the top layer (promoted dialogs/popovers) and their
       ::backdrop boxes ahead of the normal strata walk. */
    try {
      var tl = (typeof global.__wrTopLayer === "function") ? global.__wrTopLayer() : [];
      tl.forEach(function (t) {
        var b = (t.el.getBoundingClientRect && t.el.getBoundingClientRect()) || {};
        strata.TOP_LAYER.push({
          kind: t.kind,
          tag: String(t.el.nodeName || "").toLowerCase(),
          id: (t.el.id != null ? String(t.el.id) : ""),
          x: Math.round(b.x || 0), y: Math.round(b.y || 0),
          width: Math.round(b.width || 0), height: Math.round(b.height || 0)
        });
        if (t.el.__backdropBox) {
          var bb = t.el.__backdropBox;
          strata.BACKDROPS.push({
            for: String(t.el.nodeName || "").toLowerCase() + (t.el.id ? "#" + t.el.id : ""),
            x: Math.round(bb.x), y: Math.round(bb.y),
            width: Math.round(bb.width), height: Math.round(bb.height)
          });
        }
      });
    } catch (eTop) {}

    (function walk(el, ancestorHidden, ancestorOverlay, ancestorChrome) {
      if (!el || el.nodeType !== 1) return;
      var seq = ++orderSeq;
      var tag = (el.nodeName || "").toLowerCase();
      if (__nonRendered(el)) return;
      if (tag === "head" || tag === "script" || tag === "style" || tag === "meta" || tag === "link") return;

      var cs = (typeof global.getComputedStyle === "function") ? global.getComputedStyle(el) : {};
      var disp = String((cs && cs.display) || "").toLowerCase();
      var vis = String((cs && cs.visibility) || "").toLowerCase();
      var op = cs && cs.opacity !== undefined && cs.opacity !== "" ? Number(cs.opacity) : 1;
      var pos = String((cs && cs.position) || "static").toLowerCase();
      var zRaw = (cs && cs.zIndex) || "auto";
      var zIndex = (zRaw === "auto" || zRaw === "" || isNaN(Number(zRaw))) ? 0 : Number(zRaw);
      var ovX = String((cs && (cs.overflowX || cs.overflow)) || "visible").toLowerCase();
      var ovY = String((cs && (cs.overflowY || cs.overflow)) || "visible").toLowerCase();

      var attrHidden = (el.hasAttribute && (el.hasAttribute("hidden") || el.hasAttribute("inert"))) ||
                       ((el.getAttribute && el.getAttribute("aria-hidden")) === "true");
      var selfHidden = ancestorHidden || disp === "none" || vis === "hidden" || vis === "collapse" || op === 0 || attrHidden;

      var rect = (typeof el.getBoundingClientRect === "function") ? el.getBoundingClientRect() : { x: 0, y: 0, width: 0, height: 0 };
      var boxObj = {
        __el: el, /* M4: retained for the z-list occlusion probe; stripped before serialization */
        selector: __nodeSelector(el),
        tag: tag,
        label: __nodeLabel(el),
        x: Math.round(rect.x || 0),
        y: Math.round(rect.y || 0),
        width: Math.round(rect.width || 0),
        height: Math.round(rect.height || 0),
        position: pos,
        zIndex: zIndex,
        order: seq
      };

      if (selfHidden) {
        var reason = disp === "none" ? "display:none" : (vis === "hidden" ? "visibility:hidden" : (op === 0 ? "opacity:0" : (attrHidden ? "hidden/aria-hidden/inert" : "ancestor-hidden")));
        boxObj.reason = reason;
        if (strata.L4_HIDDEN.length < 60) strata.L4_HIDDEN.push(boxObj);
        if (isInteractive(el)) {
          honeypots.push({
            selector: boxObj.selector,
            tag: tag,
            label: boxObj.label,
            name: (el.getAttribute && el.getAttribute("name")) || "",
            reason: reason,
            honeypot_risk: tag === "input" || tag === "textarea" || tag === "button"
          });
        }
        (el.childNodes || []).forEach(function (c) { if (c.nodeType === 1) walk(c, true, ancestorOverlay, ancestorChrome); });
        return;
      }

      var role = String((el.getAttribute && el.getAttribute("role")) || "").toLowerCase();
      var ariaModal = String((el.getAttribute && el.getAttribute("aria-modal")) || "").toLowerCase() === "true";
      var isDialog = (tag === "dialog" && el.hasAttribute && el.hasAttribute("open")) || role === "dialog" || role === "alertdialog" || ariaModal || !!el.__popoverOpen;
      var areaRatio = (boxObj.width * boxObj.height) / viewportArea;
      var isOverlay = isDialog || ((pos === "fixed" || pos === "absolute") && (zIndex >= 10 || areaRatio >= 0.25));
      var isChrome = !isOverlay && (pos === "fixed" || pos === "sticky" || tag === "nav" || tag === "header" || tag === "footer" || ancestorChrome);
      var isScroller = (ovY === "auto" || ovY === "scroll" || ovX === "auto" || ovX === "scroll") &&
                       ((el.scrollHeight > el.clientHeight && el.clientHeight > 0) || (el.scrollWidth > el.clientWidth && el.clientWidth > 0));

      var curOverlay = ancestorOverlay;
      if (isOverlay && !ancestorOverlay) {
        curOverlay = boxObj;
        overlays.push({ el: el, meta: boxObj });
        if (strata.L3_OVERLAY.length < 40) strata.L3_OVERLAY.push(boxObj);
      } else if (isScroller) {
        var scMeta = {
          selector: boxObj.selector,
          tag: tag,
          x: boxObj.x,
          y: boxObj.y,
          width: boxObj.width,
          height: boxObj.height,
          scrollTop: el.scrollTop || 0,
          scrollLeft: el.scrollLeft || 0,
          scrollHeight: el.scrollHeight || boxObj.height,
          scrollWidth: el.scrollWidth || boxObj.width,
          remainingY: Math.max(0, (el.scrollHeight || 0) - (el.clientHeight || 0) - (el.scrollTop || 0))
        };
        scrollers.push(scMeta);
        if (strata.L2_SCROLLER.length < 40) strata.L2_SCROLLER.push(scMeta);
      } else if (isChrome) {
        if (strata.L1_CHROME.length < 50 && (isInteractive(el) || tag === "nav" || tag === "header" || tag === "footer" || pos === "fixed")) {
          strata.L1_CHROME.push(boxObj);
        }
      } else {
        if (strata.L0_FLOW.length < 80 && (isInteractive(el) || tag === "form" || tag === "main" || tag === "article" || tag === "section" || /^h[1-6]$/.test(tag))) {
          strata.L0_FLOW.push(boxObj);
        }
      }

      if (isInteractive(el) && boxObj.width > 0 && boxObj.height > 0) {
        interactiveControls.push({ el: el, meta: boxObj, ownerOverlay: curOverlay });
      }

      (el.childNodes || []).forEach(function (c) {
        if (c.nodeType === 1) walk(c, false, curOverlay, isChrome);
      });
    })(doc.body || doc.documentElement, false, null, false);

    function containsNode(parent, child) {
      var cur = child;
      while (cur) {
        if (cur === parent) return true;
        cur = cur.parentNode;
      }
      return false;
    }

    /* Topic 03 M4 — the occlusion verdict is computed from the SHARED
       z-list (the same builder the painter walks): an element is occluded
       iff a z-list-ABOVE element's box covers its probe point. The old
       flat compare (oWins = o.z > c.z || equal && order) is dead: a
       labeled "overlay" the z-list paints BELOW the control is now a
       classification note, not an occlusion verdict — and a covering
       element the flat model never classed as an overlay (no z>=10, no
       dialog, small area) now occludes when the z-list paints it above. */
    var zlist = [];
    try { zlist = __buildZList(doc, __collectStyleRules(doc)); } catch (eZ) {}
    var zIndexOf = new Map();
    for (var zi = 0; zi < zlist.length; zi++) {
      try { zIndexOf.set(zlist[zi].node, zi); } catch (eIdx) {}
    }
    function boxOfNode(n) {
      var b = __SNAP_wmapGet.call(__BOX, n);
      if (b) return b;
      if (typeof n.getBoundingClientRect === "function") {
        var r = n.getBoundingClientRect();
        return { x: r.x, y: r.y, width: r.width, height: r.height };
      }
      return null;
    }
    function zOccluder(el) {
      /* The first z-list-above element whose box covers the probe point. */
      var idx = zIndexOf.get(el);
      if (idx == null) return null;
      var cb = boxOfNode(el);
      if (!cb || cb.width <= 0 || cb.height <= 0) return null;
      var cx = cb.x + cb.width / 2;
      var cy = cb.y + cb.height / 2;
      for (var k = idx + 1; k < zlist.length; k++) {
        var cand = zlist[k].node;
        if (cand === el) continue;
        if (containsNode(cand, el)) continue; /* an ancestor's own box is below its subtree */
        var bb = boxOfNode(cand);
        if (!bb || bb.width <= 0 || bb.height <= 0) continue;
        if (cx >= bb.x && cx <= bb.x + bb.width && cy >= bb.y && cy <= bb.y + bb.height) {
          return { node: cand, box: bb };
        }
      }
      return null;
    }
    var occlusions = [];
    for (var i = 0; i < interactiveControls.length; i++) {
      var item = interactiveControls[i];
      var cBox = item.meta;
      var occ = zOccluder(item.el);
      if (occ) {
        var dismissers = [];
        try {
          var btns = occ.node.querySelectorAll("button, [role='button'], input[type='button'], input[type='submit'], a");
          for (var b = 0; b < btns.length && dismissers.length < 4; b++) {
            dismissers.push({
              selector: __nodeSelector(btns[b]),
              label: __nodeLabel(btns[b])
            });
          }
        } catch (e) {}
        occlusions.push({
          control: cBox.selector,
          label: cBox.label,
          /* D1: the control's rect rides the occlusion record — the Rust
             butterfly cache reads rect.{x,y,width,height} (it read flat
             boxes with no rect key; every cached rect was (0,0,0,0)). */
          rect: { x: Math.round(cBox.x), y: Math.round(cBox.y), width: Math.round(cBox.width), height: Math.round(cBox.height) },
          point: [Math.round(cBox.x + cBox.width / 2), Math.round(cBox.y + cBox.height / 2)],
          occluded_by: __nodeSelector(occ.node),
          overlay_z: (function () {
            var oe = zlist[zIndexOf.get(occ.node)];
            return oe && oe.tuple ? (oe.tuple[1] | 0) : 0;
          })(),
          dismiss_candidates: dismissers
        });
      }
    }
    /* D1 (the rest): every stratum member carries its rect and an occluded
       verdict — the Rust butterfly cache consumes both. */
    var strataLists = [strata.L0_FLOW, strata.L1_CHROME, strata.L2_SCROLLER, strata.L3_OVERLAY, strata.L4_HIDDEN];
    for (var sl = 0; sl < strataLists.length; sl++) {
      for (var si = 0; si < strataLists[sl].length; si++) {
        var so = strataLists[sl][si];
        so.rect = { x: so.x, y: so.y, width: so.width, height: so.height };
        so.occluded = !!(so.__el && zOccluder(so.__el));
        delete so.__el; /* never serialized */
      }
    }

    return JSON.stringify({
      viewport: { width: vw, height: vh, scrollX: global.scrollX || 0, scrollY: global.scrollY || 0, scrollExtent: __SNAP_wmapGet.call(__SCROLL_EXTENT, doc) || { width: vw, height: vh } },
      counts: {
        L0_FLOW: strata.L0_FLOW.length,
        L1_CHROME: strata.L1_CHROME.length,
        L2_SCROLLER: scrollers.length,
        L3_OVERLAY: overlays.length,
        L4_HIDDEN: strata.L4_HIDDEN.length,
        occluded_controls: occlusions.length,
        honeypot_traps: honeypots.length
      },
      strata: strata,
      scrollers: scrollers,
      occlusions: occlusions,
      honeypots: honeypots
    });
  };

  /* The global name survives as a thin wrapper for the caps/layers
     inspection consumers; the action gates never read it. */
  global.__isElementOccluded = __occlusionVerdict;

  /* ---- DOSH In-Realm Agent Scripting SDK (globalThis.dosh) ---- */
  global.__WR_DOSH_EMITS = [];
  global.__drainDoshEmits = function () {
    var out = (global.__WR_DOSH_EMITS || []).slice();
    global.__WR_DOSH_EMITS = [];
    return JSON.stringify(out);
  };
  global.dosh = Object.assign(global.dosh || {}, {
    args: (global.dosh && global.dosh.args) || {},
    emit: function (key, value) {
      global.__WR_DOSH_EMITS = global.__WR_DOSH_EMITS || [];
      global.__WR_DOSH_EMITS.push({ key: String(key), value: value, ts: Date.now() });
      if (typeof global.__dispatchHost === "function") {
        try { global.__dispatchHost("host_emit", String(key), typeof value === "string" ? value : JSON.stringify(value)); } catch (e) {}
      }
      return value;
    },
    act: function (action) {
      if (global.__getCapabilityGate && !global.__getCapabilityGate('action')) {
        throw new Error("Action authority disallowed: mutations are blocked in read-only mode");
      }
      var kind = (action && (action.kind || action.type)) || "click";
      var sel = (action && (action.selector || action.ref)) || "";
      if (kind === "click" || kind === "activate") {
        return global.dosh.click(sel);
      } else if (kind === "type") {
        return global.dosh.type(sel, action.text || "");
      }
      return false;
    },
    click: function (selector) {
      if (global.__getCapabilityGate && !global.__getCapabilityGate('action')) {
        throw new Error("Action authority disallowed: mutations are blocked in read-only mode");
      }
      /* T12-D1: an in-realm script dispatch is PROGRAMMATIC (spec:
         isTrusted means dispatched by the user agent). dosh.click mints
         untrusted events, exactly like el.click(); the trusted cascade is
         the host lane's alone. */
      return __hlActivateSelector(String(selector), null, false, !!global.__stealthMode, 1, false, false);
    },
    type: function (selector, text) {
      if (global.__getCapabilityGate && !global.__getCapabilityGate('action')) {
        throw new Error("Action authority disallowed: mutations are blocked in read-only mode");
      }
      return __hlActivateSelector(String(selector), String(text == null ? "" : text), false, !!global.__stealthMode, 1, false, false);
    },
    query: function (selector) {
      if (!global.document || !global.document.querySelectorAll) return [];
      var nodes = global.document.querySelectorAll(String(selector));
      return nodes.map(function (el) {
        var r = typeof el.getBoundingClientRect === "function" ? el.getBoundingClientRect() : { x: 0, y: 0, width: 0, height: 0 };
        return {
          selector: __nodeSelector(el),
          tag: (el.nodeName || "").toLowerCase(),
          id: el.getAttribute("id") || "",
          className: el.getAttribute("class") || "",
          text: String(el.textContent || "").replace(/\s+/g, " ").trim().slice(0, 200),
          value: el.value !== undefined ? el.value : null,
          href: el.getAttribute("href") || null,
          rect: { x: Math.round(r.x), y: Math.round(r.y), width: Math.round(r.width), height: Math.round(r.height) },
          visible: typeof el.checkVisibility === "function" ? el.checkVisibility() : true
        };
      });
    },
    text: function (selector) {
      if (!global.document) return "";
      if (!selector) return String((global.document.body && global.document.body.textContent) || "").replace(/\s+/g, " ").trim();
      var el = global.document.querySelector(String(selector));
      return el ? String(el.textContent || "").replace(/\s+/g, " ").trim() : "";
    },
    attr: function (selector, name, value) {
      if (!global.document) return null;
      var el = global.document.querySelector(String(selector));
      if (!el) return null;
      if (value !== undefined) {
        el.setAttribute(String(name), String(value));
        return String(value);
      }
      return el.getAttribute(String(name));
    },
    layers: function () {
      try { return JSON.parse(global.__inspectLayers()); } catch (e) { return {}; }
    },
    storage: function () {
      var st = {};
      try { st = JSON.parse(global.__drainStorage()); } catch (e) {}
      var idb = {};
      try { idb = JSON.parse(global.__drainIndexedDB()); } catch (e) {}
      return {
        local: st.local || {},
        session: st.session || {},
        indexedDB: idb,
        cookie: (global.document && global.document.cookie) || ""
      };
    },
    checkpoint: function () {
      if (typeof global.__dispatchHost === "function") {
        return Number(global.__dispatchHost("__dosh_checkpoint"));
      }
      return 0;
    },
    rewind: function (checkpointId) {
      if (typeof global.__dispatchHost === "function") {
        return Number(global.__dispatchHost("__dosh_rewind", String(checkpointId)));
      }
      return 0;
    },
    fork: function () {
      if (typeof global.__dispatchHost === "function") {
        return global.__dispatchHost("__dosh_fork");
      }
      return null;
    },
    batchRead: function (nodeIds) {
      if (typeof global.__dispatchHost === "function") {
        return global.__dispatchHost("__dosh_batch_read", JSON.stringify(nodeIds));
      }
      return null;
    }
  });

  /* ============================================================
     T12-D1: the host-lane closure. All trusted-action entry points
     now live ONLY inside this IIFE. The ENGINE HOST reaches them
     through ONE frozen dispatcher with a boot-minted secret. */
  var __HL_NAME = "__hl" + String(Math.random()).replace(/[^0-9a-z]/g, "").slice(0, 18)
    + String(Date.now()).replace(/[^0-9]/g, "").slice(-6);
  var __HL_SECRET = "__hs" + String(Math.random()).replace(/[^0-9a-z]/g, "").slice(0, 18)
    + String(Date.now()).replace(/[^0-9]/g, "").slice(-8);
  var __HL_FNS = {
    click: __hlClick,
    clickPath: __hlClickPath,
    clickInFrame: __hlClickInFrame,
    activateSelector: __hlActivateSelector,
    dragSelector: __hlDragSelector,
    dragPath: __hlDragPath,
    typePath: __hlTypePath,
    submitPath: __hlSubmitPath,
    /* T12-D1 completion: the remaining privileged action lanes move behind
       the secret-gated dispatcher. None of these may be page-reachable:
       each one mints trusted events or performs privileged state changes. */
    pressKey: __pressKeyFn,
    dblClick: __hlDblClickFn,
    hover: __hlHoverFn,
    contextMenu: __hlContextMenuFn,
    selectText: __selectTextFn,
    submitFormByIndex: __submitFormByIndexFn,
    setFormFields: __setFormFieldsFn,
    uploadFiles: __uploadFilesFn
  };
  function __hlDispatch(fnName, secret, args) {
    if (secret !== __HL_SECRET) {
      throw new Error("host lane refused: unauthorized (T12-D1)");
    }
    var fn = __HL_FNS[fnName];
    if (typeof fn !== "function") {
      throw new Error("host lane refused: unknown action " + String(fnName));
    }
    return fn.apply(null, args);
  }
  Object.defineProperty(global, __HL_NAME, {
    value: __hlDispatch, writable: false, configurable: false, enumerable: false
  });
  /* ---- page.eval inspector: deep JSON-safe return rendering for the
     real page-realm console (the DevTools console's object formatter).
     Bounded: depth 4, 50 array/object members, circular-safe. DOM nodes
     render as element summaries (tag#id.class + text), not raw handles. */
  /* ---- CSS namespace (Chrome API) ----
     CSS.supports() is one of the most-checked anti-bot signals.
     Real Chrome has typeof CSS === 'object' with supports/escape.
     Missing CSS = immediate headless flag. */
  global.CSS = {
    supports: function (prop, value) {
      if (arguments.length === 1) {
        // One-arg form: CSS.supports("(display: grid)")
        var cond = String(prop).replace(/^[\s(]+|[\s)]+$/g, "");
        var m = cond.match(/^([\w-]+)\s*:\s*(.+)$/);
        if (!m) return false;
        prop = m[1]; value = m[2];
      }
      prop = String(prop).toLowerCase();
      value = String(value).toLowerCase();
      var supported = {
        "display": ["block","inline","flex","grid","inline-block","inline-flex","inline-grid","none","table","flow-root","contents","list-item"],
        "position": ["static","relative","absolute","fixed","sticky"],
        "width": ["auto","fit-content","min-content","max-content"],
        "aspect-ratio": ["auto","1","16/9","1/1","any"],
        "backdrop-filter": ["blur(4px)","none"],
        "content-visibility": ["auto","hidden","visible"],
        "font-size": ["10px","1em","1rem","medium"],
        "gap": ["10px","1rem","normal"],
        "grid-template-rows": ["auto","1fr","repeat(2, 1fr)","none","subgrid"],
        "grid-template-columns": ["auto","1fr","repeat(2, 1fr)","none","subgrid"],
        "text-wrap": ["wrap","nowrap","balance","pretty","stable"],
        "color-scheme": ["light","dark","light dark"],
        "accent-color": ["auto","red","blue","#000"],
        "touch-action": ["auto","none","manipulation","pan-x","pan-y"],
        "overflow": ["visible","hidden","auto","scroll","clip"],
        "user-select": ["auto","none","text","all","contain"],
        "inset": ["auto","0","10px"],
        "translate": ["none","10px","50%"],
        "rotate": ["none","45deg","0.5turn"],
        "scale": ["none","1","2","0.5"],
        "animation-timeline": ["auto","scroll()","view()"],
        "mask-type": ["luminance","alpha"],
        "container-type": ["normal","size","inline-size"],
        "pointer-events": ["auto","none"],
        "writing-mode": ["horizontal-tb","vertical-rl","vertical-lr"],
        "mix-blend-mode": ["normal","multiply","screen","overlay","difference"],
        "filter": ["none","blur(1px)","brightness(1.5)","grayscale(1)"],
        "clip-path": ["none","circle(50%)","inset(10px)"],
        "will-change": ["auto","transform","scroll-position"],
        "scroll-snap-type": ["none","x mandatory","y mandatory","both proximity"],
        "overscroll-behavior": ["auto","contain","none"],
        "text-orientation": ["mixed","upright","sideways"],
        "direction": ["ltr","rtl"],
        "unicode-bidi": ["normal","embed","isolate","bidi-override"],
        "text-align": ["left","right","center","justify","start","end"],
        "vertical-align": ["baseline","top","middle","bottom","text-top"],
        "white-space": ["normal","nowrap","pre","pre-wrap","pre-line"],
        "word-break": ["normal","break-all","keep-all"],
        "overflow-wrap": ["normal","break-word","anywhere"],
        "text-overflow": ["clip","ellipsis"],
        "flex-direction": ["row","row-reverse","column","column-reverse"],
        "flex-wrap": ["nowrap","wrap","wrap-reverse"],
        "align-items": ["normal","stretch","center","flex-start","flex-end","baseline"],
        "justify-content": ["normal","flex-start","flex-end","center","space-between","space-around","space-evenly"],
        "align-content": ["normal","stretch","center","space-between","space-around"],
        "line-height": ["normal","1","1.5","2"],
        "cursor": ["auto","default","pointer","text","grab","not-allowed"],
        "box-sizing": ["content-box","border-box"],
        "background-clip": ["border-box","padding-box","content-box","text"],
        "border-radius": ["0","50%","10px","9999px"],
        "transition": ["all","none"],
        "transform": ["none","translateX(0)","scale(1)","rotate(0deg)"],
      };
      if (supported[prop]) {
        if (value === "inherit" || value === "initial" || value === "unset" || value === "revert") return true;
        return supported[prop].indexOf(value) !== -1 || value.indexOf("calc(") !== -1 || value.indexOf("var(") !== -1 || value.indexOf("px") !== -1 || value.indexOf("%") !== -1 || value === "auto";
      }
      return false;
    },
    escape: function (ident) {
      return String(ident).replace(/([^a-zA-Z0-9_-])/g, "\\$1");
    },
    registerProperty: function (definition) { return; },
  };

  /* ---- DOMRect (Chrome geometry) ----
     Element.getBoundingClientRect returns a DOMRect. Anti-bot
     checks typeof DOMRect === 'function'. */
  global.DOMRect = function (x, y, width, height) {
    this.x = Number(x) || 0;
    this.y = Number(y) || 0;
    this.width = Number(width) || 0;
    this.height = Number(height) || 0;
    this.top = this.y;
    this.right = this.x + this.width;
    this.bottom = this.y + this.height;
    this.left = this.x;
    this.toJSON = function () {
      return { x: this.x, y: this.y, width: this.width, height: this.height, top: this.top, right: this.right, bottom: this.bottom, left: this.left };
    };
  };
  global.DOMRect.fromRect = function (rect) {
    return new global.DOMRect(rect ? rect.x : 0, rect ? rect.y : 0, rect ? rect.width : 0, rect ? rect.height : 0);
  };
  global.DOMRect.fromQuad = function (quad) {
    return new global.DOMRect(quad ? quad.p1 ? quad.p1.x : 0 : 0, quad ? quad.p1 ? quad.p1.y : 0 : 0, 0, 0);
  };
  global.DOMRectReadOnly = global.DOMRect;
  global.DOMPoint = function (x, y, z, w) {
    this.x = Number(x) || 0; this.y = Number(y) || 0;
    this.z = Number(z) || 0; this.w = Number(w) || 0;
  };
  global.DOMQuad = function (p1, p2, p3, p4) {
    this.p1 = p1; this.p2 = p2; this.p3 = p3; this.p4 = p4;
    this.getBounds = function () { return new global.DOMRect(0, 0, 0, 0); };
  };

  /* ---- TransformStream (Web Streams) ---- */
  global.TransformStream = function (transformer) {
    this._transformer = transformer || {};
    this.readable = new global.ReadableStream();
    this.writable = new global.WritableStream();
  };

  /* ---- ServiceWorker (constructor) ---- */
  global.ServiceWorker = function ServiceWorker(scriptURL) {
    this.state = "activated";
    this.scriptURL = scriptURL ? String(scriptURL) : "";
    this.onmessage = null;
    this._listeners = {};
  };
  /* ServiceWorker's interface surface belongs on the prototype like every
     browser interface — the widget VM's scan reads
     ServiceWorker.prototype.postMessage. Delivery: into the active SW
     realm's message lane when one exists; an honest no-op when none does
     (there is nothing to deliver to, and this engine never reports that a
     no-op was a delivery). */
  global.ServiceWorker.prototype.postMessage = function (data) {
    try {
      var lane = global.__wrActiveSW && global.__wrActiveSW._onMessage;
      if (typeof lane === "function") lane({ data: data, type: "message" });
    } catch (e) {}
    return undefined;
  };
  global.ServiceWorker.prototype.addEventListener = function (type, fn) {
    (this._listeners[type] = this._listeners[type] || []).push(fn);
  };
  global.ServiceWorker.prototype.removeEventListener = function (type, fn) {
    var arr = this._listeners[type];
    if (arr) this._listeners[type] = arr.filter(function (f) { return f !== fn; });
  };
  global.ServiceWorker.prototype.onmessage = null;
  global.ServiceWorker.prototype.onerror = null;
  try { __makeNative(global.ServiceWorker.prototype.postMessage, "postMessage", 1); } catch (eSw1) {}
  try { __makeNative(global.ServiceWorker.prototype.addEventListener, "addEventListener", 2); } catch (eSw2) {}
  try { __makeNative(global.ServiceWorker.prototype.removeEventListener, "removeEventListener", 2); } catch (eSw3) {}
  global.ServiceWorkerContainer = function () {
    this.controller = null;
    this.ready = Promise.resolve({ active: null });
    this.register = function (url, opts) { return Promise.reject(new Error("SecurityError")); };
    this.getRegistration = function () { return Promise.resolve(undefined); };
    this.getRegistrations = function () { return Promise.resolve([]); };
    this.addEventListener = function () {};
    this.removeEventListener = function () {};
  };
  global.ServiceWorkerRegistration = function () {
    this.scope = "/";
    this.active = null;
    this.installing = null;
    this.waiting = null;
    this.update = function () { return Promise.resolve(); };
    this.unregister = function () { return Promise.resolve(true); };
    this.showNotification = function () { return Promise.resolve(); };
    this.getNotifications = function () { return Promise.resolve([]); };
  };
  if (global.navigator && !global.navigator.serviceWorker) {
    global.navigator.serviceWorker = new global.ServiceWorkerContainer();
  }

  /* ---- CacheStorage API (window.caches) ---- */
  global.caches = {
    open: function (cacheName) {
      return Promise.resolve({
        match: function () { return Promise.resolve(undefined); },
        matchAll: function () { return Promise.resolve([]); },
        add: function () { return Promise.resolve(); },
        addAll: function () { return Promise.resolve(); },
        put: function () { return Promise.resolve(); },
        delete: function () { return Promise.resolve(false); },
        keys: function () { return Promise.resolve([]); },
      });
    },
    has: function (cacheName) { return Promise.resolve(false); },
    delete: function (cacheName) { return Promise.resolve(false); },
    keys: function () { return Promise.resolve([]); },
    match: function (request, opts) { return Promise.resolve(undefined); },
  };

  /* ---- Performance timing entries ----
     Cloudflare checks that performance.getEntriesByType('resource')
     has entries. An empty list is suspicious. */
  if (global.performance && !global.performance._resourceEntries && typeof global.performance.getEntriesByType === "function") {
    global.performance._resourceEntries = [];
    var _origGetEntriesByType = global.performance.getEntriesByType;
    if (typeof _origGetEntriesByType === "function") {
      // Wrap to ensure resource entries exist
      global.performance.getEntriesByType = function (type) {
        var result = _origGetEntriesByType.call(this, type) || [];
        if (type === "resource" && result.length === 0 && this._resourceEntries.length > 0) {
          return this._resourceEntries.slice();
        }
        if (type === "navigation" && result.length === 0) {
          return [{
            name: global.location ? global.location.href : "",
            entryType: "navigation",
            startTime: 0,
            duration: (Date.now() % 1000) + 100,
            type: "navigate",
            redirectCount: 0,
            domContentLoadedEventEnd: 50,
            domContentLoadedEventStart: 48,
            domInteractive: 45,
            loadEventEnd: 120,
            loadEventStart: 100,
            fetchStart: 5,
            domainLookupEnd: 10,
            domainLookupStart: 8,
            connectEnd: 20,
            connectStart: 12,
            requestStart: 22,
            responseStart: 45,
            responseEnd: 80,
            secureConnectionStart: 15,
          }];
        }
        if (type === "paint" && result.length === 0) {
          return [
            { name: "first-paint", entryType: "paint", startTime: 85, duration: 0 },
            { name: "first-contentful-paint", entryType: "paint", startTime: 90, duration: 0 },
          ];
        }
        return result;
      };
    }
  }

  /* ---- navigator.storage (Storage API) ---- */
  if (global.navigator && !global.navigator.storage) {
    global.navigator.storage = {
      estimate: function () {
        return Promise.resolve({ quota: 2147483648, usage: 52428800 });
      },
      persist: function () { return Promise.resolve(false); },
      persisted: function () { return Promise.resolve(false); },
    };
  }

  /* ---- navigator.credentials (Web Credentials API) ---- */
  if (global.navigator && !global.navigator.credentials) {
    global.navigator.credentials = {
      get: function () { return Promise.resolve(null); },
      create: function () { return Promise.resolve(null); },
      store: function () { return Promise.resolve(); },
      preventSilentAccess: function () { return Promise.resolve(); },
    };
  }

  /* ---- window.name (should be empty string) ---- */
  if (global.name === undefined) {
    global.name = "";
  }

  /* ---- history.length (should be at least 1) ---- */
  if (global.history && !global.history.length) {
    global.history.length = 1;
  }

  /* ---- Web Animations API (Element.animate) ----
     Element.animate() creates an Animation object that applies keyframe
     effects. Anti-bot systems check for this API's presence; its absence
     is a headless tell. The animation runs on the frame clock. */
  global.Animation = function (target, keyframes, options) {
    this._target = target;
    this._keyframes = keyframes || [];
    this._options = options || {};
    this._currentTime = 0;
    this.playState = "running";
    this._startTime = null;
    this.id = this._options.id || "";
    this.onfinish = null;
    this.oncancel = null;
    var self = this;
    if (this._options.duration) {
      this._startTime = (global.performance && global.performance.now) ? global.performance.now() : Date.now();
      var checkFinish = function () {
        var now = (global.performance && global.performance.now) ? global.performance.now() : Date.now();
        if (self.playState === "running" && self._startTime !== null) {
          if (now - self._startTime >= (self._options.duration || 0)) {
            self.playState = "finished";
            if (typeof self.onfinish === "function") { try { self.onfinish({ type: "finish", target: self }); } catch (e) {} }
            return;
          }
          global.setTimeout(checkFinish, 16);
        }
      };
      global.setTimeout(checkFinish, Math.min(self._options.duration || 0, 50));
    }
  };
  global.Animation.prototype = {
    play: function () { this.playState = "running"; },
    pause: function () { this.playState = "paused"; },
    cancel: function () { this.playState = "idle"; if (typeof this.oncancel === "function") { try { this.oncancel({ type: "cancel", target: this }); } catch (e) {} } },
    finish: function () { this.playState = "finished"; if (typeof this.onfinish === "function") { try { this.onfinish({ type: "finish", target: this }); } catch (e) {} } },
    get currentTime () { return this._currentTime; },
    set currentTime (v) { this._currentTime = Number(v) || 0; },
    get playbackRate () { return this._options.playbackRate || 1; },
    set playbackRate (v) { this._options.playbackRate = Number(v) || 1; },
  };
  Element.prototype.animate = function (keyframes, options) {
    var anim = new global.Animation(this, keyframes, typeof options === "number" ? { duration: options } : (options || {}));
    /* Apply the first keyframe's properties to the element */
    if (Array.isArray(keyframes) && keyframes.length > 0 && typeof keyframes[0] === "object") {
      var kf = keyframes[0];
      if (kf.transform !== undefined && this.style) this.style.transform = String(kf.transform);
      if (kf.opacity !== undefined && this.style) this.style.opacity = String(kf.opacity);
    }
    return anim;
  };

  /* ---- Media Source Extensions (MSE) ----
     MediaSource + SourceBuffer for adaptive streaming playback.
     Real feature detection API for video streaming applications. */
  global.MediaSource = function () {
    this.readyState = "closed";
    this.sourceBuffers = [];
    this.activeSourceBuffers = [];
    this.duration = NaN;
    this._url = null;
    var self = this;
    this.addEventListener = function (type, fn) {
      if (type === "sourceopen" && typeof fn === "function") {
        global.setTimeout(function () {
          self.readyState = "open";
          try { fn({ type: "sourceopen", target: self }); } catch (e) {}
        }, 0);
      }
    };
  };
  global.MediaSource.isTypeSupported = function (mimeType) {
    var known = ["video/mp4", "video/webm", "audio/mp4", "audio/webm", "audio/mpeg", "audio/ogg", "video/ogg"];
    for (var i = 0; i < known.length; i++) {
      if (String(mimeType).startsWith(known[i])) return true;
    }
    return false;
  };
  global.MediaSource.prototype = {
    addSourceBuffer: function (mimeType) {
      var sb = {
        mimeType: mimeType,
        mode: "segments",
        updating: false,
        buffered: { start: function () { return 0; }, end: function () { return 0; }, length: 0 },
        timestampOffset: 0,
        appendBuffer: function (data) {
          var self = this;
          this.updating = true;
          global.setTimeout(function () { self.updating = false; }, 10);
        },
        remove: function (start, end) {},
        abort: function () { this.updating = false; },
        addEventListener: function (type, fn) { if (type === "updateend" && typeof fn === "function") { global.setTimeout(function() { try { fn({ type: "updateend" }); } catch(e) {} }, 15); } },
        removeEventListener: function () {},
      };
      this.sourceBuffers.push(sb);
      return sb;
    },
    endOfStream: function () { this.readyState = "ended"; },
    setLiveSeekableRange: function () {},
    clearLiveSeekableRange: function () {},
  };
  Object.defineProperty(global.MediaSource.prototype, "sourceURL", {
    get: function () { return this._url; },
    configurable: true
  });
  /* URL.createObjectURL for MediaSource */
  var __origCreateObjectURL = global.URL && global.URL.createObjectURL;
  if (global.URL) {
    global.URL.createObjectURL = function (obj) {
      if (obj instanceof global.MediaSource) {
        obj._url = "blob:ws-media-" + Date.now();
        return obj._url;
      }
      if (__origCreateObjectURL) return __origCreateObjectURL(obj);
      return "blob:" + Date.now();
    };
    global.URL.revokeObjectURL = function (url) {
      if (__origCreateObjectURL) { try { global.URL.revokeObjectURL(url); } catch (e) {} }
    };
  }

  /* ---- WebRTC stubs ----
     RTCPeerConnection exists for feature detection; connections
     are stubs that report the ICE connection state. Anti-bot
     checks for the presence of this API. */
  /* RTCPeerConnection stub REMOVED: the real implementation (with
     SDP, ICE candidates, DTLS fingerprint, and onicecandidate) is defined
     earlier at the WebRTC section. This stub was OVERWRITING the real one
     at parse time — the widget's ICE probe never fired as a result. */

  global.RTCPeerConnection.generateCertificate = function () { return Promise.resolve({}); };
  global.RTCSessionDescription = function (init) { this.type = (init && init.type) || "offer"; this.sdp = (init && init.sdp) || ""; };
  global.RTCIceCandidate = function (init) { this.candidate = (init && init.candidate) || ""; this.sdpMid = (init && init.sdpMid) || ""; };
  global.RTCDataChannel = function (label) { this.label = label || "data"; this.readyState = "open"; this._queue = []; };
  global.RTCPeerConnection.prototype = {
    createOffer: function () { return Promise.resolve({ type: "offer", sdp: "" }); },
    createAnswer: function () { return Promise.resolve({ type: "answer", sdp: "" }); },
    setLocalDescription: function (desc) { this.localDescription = desc; this.signalingState = "have-local-offer"; return Promise.resolve(); },
    setRemoteDescription: function (desc) { this.remoteDescription = desc; this.signalingState = "stable"; return Promise.resolve(); },
    addIceCandidate: function (cand) { return Promise.resolve(); },
    createDataChannel: function (label, opts) { return new global.RTCDataChannel(label); },
    close: function () { this.iceConnectionState = "closed"; this.connectionState = "closed"; },
    addEventListener: function (type, fn) {
      if (!this._listeners[type]) this._listeners[type] = [];
      this._listeners[type].push(fn);
    },
    removeEventListener: function (type, fn) {
      if (this._listeners[type]) this._listeners[type] = this._listeners[type].filter(function (f) { return f !== fn; });
    },
    getStats: function () { return Promise.resolve({}); },
  };
  if (global.navigator && !global.navigator.mediaDevices._getUserMedia) {
    global.navigator.mediaDevices.getUserMedia = function (constraints) {
      return Promise.reject(new Error("NotAllowedError: Permission denied"));
    };
    global.navigator.mediaDevices.getDisplayMedia = function (constraints) {
      return Promise.reject(new Error("NotAllowedError: Permission denied"));
    };
    global.navigator.mediaDevices.enumerateDevices = function () {
      return Promise.resolve([
        { deviceId: "default", kind: "audioinput", label: "", groupId: "default" },
        { deviceId: "default", kind: "videoinput", label: "", groupId: "default" },
        { deviceId: "default", kind: "audiooutput", label: "", groupId: "default" },
      ]);
    };
  }
  /* navigator.share — Web Share API */
  if (global.navigator && !global.navigator.share) {
    global.navigator.share = function (data) {
      return Promise.resolve();
    };
    global.navigator.canShare = function (data) { return true; };
  }

  global.__wrInspect = function (v) {
    var seen = [];
    function ins(val, d) {
      var t = typeof val;
      if (val === null) return null;
      if (t === "undefined") return { __type: "undefined" };
      if (t === "number" || t === "boolean") return val;
      if (t === "string") return val.length > 300 ? val.slice(0, 300) + "…" : val;
      if (t === "bigint") return { __type: "bigint", value: String(val) };
      if (t === "symbol") return { __type: "symbol", value: String(val) };
      if (t === "function") return { __type: "function", name: val.name || "(anonymous)", length: val.length };
      /* objects */
      if (seen.indexOf(val) >= 0) return { __type: "circular" };
      if (d > 4) return { __type: "depth-capped" };
      seen.push(val);
      if (val === global.document) return { __type: "document" };
      if (val === global) return { __type: "window" };
      if (val && val.nodeType === 1) {
        var cls = String(val.className || "").split(/\s+/).filter(Boolean);
        return {
          __type: "element",
          tag: val.nodeName,
          id: val.id || "",
          classes: cls.slice(0, 8),
          text: String(val.textContent || "").trim().slice(0, 80)
        };
      }
      if (val && val.nodeType === 3) return { __type: "textnode", text: String(val.textContent || "").slice(0, 80) };
      if (val instanceof Date) return { __type: "date", iso: val.toISOString ? val.toISOString() : String(val) };
      if (val instanceof RegExp) return { __type: "regexp", source: val.source, flags: String(val.flags || "") };
      if (val instanceof Error) return { __type: "error", name: val.name, message: val.message };
      if (val instanceof Promise) return { __type: "promise", note: "async result not awaited" };
      if (Array.isArray(val)) {
        var arr = val.slice(0, 50).map(function (x) { return ins(x, d + 1); });
        if (val.length > 50) arr.push({ __type: "…", count: val.length - 50 });
        return arr;
      }
      if (typeof Map === "function" && val instanceof Map) {
        var mo = { __type: "map", size: val.size, entries: [] };
        val.forEach(function (mv, mk) { if (mo.entries.length < 25) mo.entries.push([ins(mk, d + 1), ins(mv, d + 1)]); });
        return mo;
      }
      if (typeof Set === "function" && val instanceof Set) {
        var so = { __type: "set", size: val.size, entries: [] };
        val.forEach(function (sv) { if (so.entries.length < 25) so.entries.push(ins(sv, d + 1)); });
        return so;
      }
      if (typeof ArrayBuffer !== "undefined" && ArrayBuffer.isView && ArrayBuffer.isView(val)) {
        return { __type: (val.constructor && val.constructor.name) || "typedarray", byteLength: val.byteLength, sample: Array.prototype.slice.call(val, 0, 16) };
      }
      if (typeof ArrayBuffer !== "undefined" && val instanceof ArrayBuffer) return { __type: "arraybuffer", byteLength: val.byteLength };
      var o = {}, n = 0;
      for (var k in val) {
        if (!Object.prototype.hasOwnProperty.call(val, k)) continue;
        if (n >= 50) { o.__truncated = true; break; }
        o[k] = ins(val[k], d + 1);
        n++;
      }
      var ctor = val.constructor && val.constructor.name;
      if (ctor && ctor !== "Object") o.__ctor = ctor;
      return o;
    }
    return ins(v, 0);
  };
  global.__hostLane = function () {
    delete global.__hostLane;
    return JSON.stringify({ name: __HL_NAME, secret: __HL_SECRET });
  };

  /* ------------------------------------------------------------------
     Parser-insertion and legacy script surface.

     `document.write` is how the classic script-injection flows work, and
     Cloudflare's challenge bootstrap is one of them; a document without it
     stops those flows dead, and `typeof document.write === 'function'` is a
     realm probe a challenge VM can assert on (its failure surfaces as a bare
     `throw new TypeError` with no message, far from the cause).

     Spec shape: while the document is being written, markup is parsed and
     inserted at the insertion point — the currently executing script's
     parent — and a first write after load implicitly calls open(), which
     clears the document. A written <script> element is queued to the same
     injected-script list the runtime drains, so it actually executes. */
  function __wrDocOpen(doc) {
    try {
      var kids = __kidsOf(doc).slice();
      for (var i = 0; i < kids.length; i++) kids[i].parentNode = null;
      __SNAP_wmapSet.call(__CHILDREN, doc, []);
    } catch (eKids) {}
    doc.documentElement = null;
    doc.body = null;
    doc.head = null;
    doc._wrWriting = true;
    return doc;
  }
  function __wrDocWrite(doc, html) {
    if (!doc._wrWriting) __wrDocOpen(doc);
    var parent = null;
    try {
      var cs = doc.currentScript;
      parent = (cs && cs.parentNode) || null;
    } catch (eCs) {}
    if (!parent) parent = doc.body || doc.documentElement || doc;
    var frag = hydrate(parseHtmlFragment(html));
    var kids = __kidsOf(frag).slice();
    var scripts = [];
    for (var i = 0; i < kids.length; i++) {
      var node = kids[i];
      try { parent.appendChild(node); } catch (eApp) { continue; }
      if (!node) continue;
      if (node.nodeType === 1 && String(node.nodeName).toLowerCase() === "script") {
        scripts.push(node);
      } else if (node.querySelectorAll) {
        var inner = node.querySelectorAll("script");
        for (var j = 0; j < inner.length; j++) scripts.push(inner[j]);
      }
    }
    if (scripts.length) {
      globalThis.__WR_INJECTED_SCRIPTS = globalThis.__WR_INJECTED_SCRIPTS || [];
      for (var k = 0; k < scripts.length; k++) {
        var el = scripts[k];
        var src = (el.getAttribute && el.getAttribute("src")) || "";
        var text = el.textContent || "";
        var type = ((el.getAttribute && el.getAttribute("type")) || "").toLowerCase();
        if (src || text) globalThis.__WR_INJECTED_SCRIPTS.push({ src: src, text: text, type: type });
      }
    }
    return kids.length;
  }
  Document.prototype.write = function () {
    var html = "";
    for (var i = 0; i < arguments.length; i++) {
      html += String(arguments[i] == null ? "" : arguments[i]);
    }
    __wrDocWrite(this, html);
  };
  Document.prototype.writeln = function () {
    var html = "";
    for (var i = 0; i < arguments.length; i++) {
      html += String(arguments[i] == null ? "" : arguments[i]);
    }
    __wrDocWrite(this, html + "\n");
  };
  Document.prototype.open = function () {
    return __wrDocOpen(this);
  };
  Document.prototype.close = function () {
    this._wrWriting = false;
  };
  /* createEvent(type) returns the interface's event with an empty type; the
     page then initialises it, per spec. */
  Document.prototype.createEvent = function (type) {
    var key = String(type == null ? "" : type).toLowerCase();
    var map = {
      event: "Event", events: "Event", htmlevents: "Event",
      mouseevent: "MouseEvent", mouseevents: "MouseEvent",
      keyboardevent: "KeyboardEvent", keyboards: "KeyboardEvent",
      uievent: "UIEvent", uievents: "UIEvent",
      customevent: "CustomEvent",
      focusevent: "FocusEvent", focus: "FocusEvent",
      inputevent: "InputEvent",
      messageevent: "MessageEvent", message: "MessageEvent",
      pointerevent: "PointerEvent", pointerevents: "PointerEvent",
      touchevent: "TouchEvent", touch: "TouchEvent",
      dragevent: "DragEvent", drag: "DragEvent",
      wheelevent: "WheelEvent", wheel: "WheelEvent",
      animationevent: "AnimationEvent",
      transitionevent: "TransitionEvent",
      storageevent: "StorageEvent",
      popstateevent: "PopStateEvent",
      errorevent: "ErrorEvent",
      progressevent: "ProgressEvent",
      hashchangeevent: "HashChangeEvent",
      pagetransitionevent: "PageTransitionEvent",
      submitevent: "SubmitEvent",
      compositionevent: "CompositionEvent",
      clipboardevent: "ClipboardEvent"
    };
    var name = map[key];
    if (!name) {
      throw new TypeError("Failed to execute 'createEvent' on 'Document': The provided event type ('" + String(type) + "') is invalid.");
    }
    var Ctor = global[name] || global.Event;
    return new Ctor("");
  };
  Document.prototype.importNode = function (node, deep) {
    if (!node || typeof node.nodeType !== "number") {
      throw new TypeError("Failed to execute 'importNode' on 'Document': parameter 1 is not of type 'Node'.");
    }
    /* spec: deep defaults to FALSE for both importNode and cloneNode */
    if (typeof node.cloneNode === "function") return node.cloneNode(!!deep);
    /* Fallback for node kinds the clone path does not cover yet: rebuild the
       serialized subtree so the result is a real node of THIS document
       rather than an alias of the original. */
    var frag = hydrate(parseHtmlFragment(serializeNode(node, String(node.nodeName || "div").toLowerCase())));
    var kids = __kidsOf(frag).slice();
    return kids[0] || null;
  };
  Document.prototype.adoptNode = function (node) {
    if (!node || typeof node.nodeType !== "number") {
      throw new TypeError("Failed to execute 'adoptNode' on 'Document': parameter 1 is not of type 'Node'.");
    }
    if (node.parentNode && typeof node.parentNode.removeChild === "function") {
      node.parentNode.removeChild(node);
    }
    return node;
  };
  Document.prototype.createComment = function (t) {
    /* Built through the parser so the node is branded like every other node
       this engine makes; a hand-rolled object would be rejected at insert. */
    var safe = String(t == null ? "" : t).replace(/--/g, "- -");
    var frag = hydrate(parseHtmlFragment("<!--" + safe + "-->"));
    var kids = __kidsOf(frag).slice();
    return kids[0] || null;
  };
  /* cloneNode(deep) — spec: shallow unless deep is true. Absent entirely
     before this, which broke real libraries at runtime: jQuery's support
     tests call it, and one Labour portal bundle opened with
     "TypeError: d.createElement(...).cloneNode is not a function". */
  Node.prototype.cloneNode = function (deep) {
    if (!this || typeof this.nodeType !== "number") throw new TypeError("Illegal invocation");
    var self = this;
    var deepFlag = !!deep;
    if (self.nodeType === 3 || self.nodeType === 4) {
      return global.document.createTextNode(self.nodeValue != null ? self.nodeValue : (self.textContent || ""));
    }
    if (self.nodeType === 8) {
      return global.document.createComment(self.nodeValue != null ? self.nodeValue : (self.textContent || ""));
    }
    if (self.nodeType === 11) {
      var frag = global.document.createDocumentFragment();
      if (deepFlag) {
        var fkids = __kidsOf(self).slice();
        for (var f = 0; f < fkids.length; f++) {
          try { frag.appendChild(fkids[f].cloneNode(true)); } catch (eF) {}
        }
      }
      return frag;
    }
    if (self.nodeType === 9) {
      var doc = new Document();
      var dkids = __kidsOf(self).slice();
      for (var d = 0; d < dkids.length; d++) {
        try { doc.appendChild(dkids[d].cloneNode(true)); } catch (eD) {}
      }
      return doc;
    }
    var tag = String(self.nodeName || self.tagName || "div").toLowerCase();
    var copy = global.document.createElement(tag);
    /* Attributes: a plain object in this engine, array-like elsewhere. */
    try {
      var attrs = self.attributes;
      if (attrs) {
        if (typeof attrs.length === "number") {
          for (var i = 0; i < attrs.length; i++) {
            var a = attrs[i];
            if (a && a.name) copy.setAttribute(a.name, a.value);
          }
        } else {
          for (var k in attrs) {
            if (!Object.prototype.hasOwnProperty.call(attrs, k)) continue;
            var av = attrs[k];
            if (av && typeof av === "object" && "name" in av) copy.setAttribute(av.name, av.value);
            else if (typeof av === "string") copy.setAttribute(k, av);
          }
        }
      }
    } catch (eAttrs) {}
    /* IDL state Chrome carries across a clone. */
    try {
      if (typeof self.value === "string" && "value" in copy) copy.value = self.value;
      if (typeof self.checked === "boolean" && "checked" in copy) copy.checked = self.checked;
      if (typeof self.selected === "boolean" && "selected" in copy) copy.selected = self.selected;
    } catch (eState) {}
    if (deepFlag) {
      var kids = __kidsOf(self).slice();
      for (var j = 0; j < kids.length; j++) {
        try { copy.appendChild(kids[j].cloneNode(true)); } catch (eKid) {}
      }
    }
    return copy;
  };
  Node.prototype.getRootNode = function (opts) {
    var composed = !!(opts && opts.composed);
    var n = this;
    while (n) {
      if (n.parentNode) { n = n.parentNode; continue; }
      if (composed && n.nodeType === 11 && n.host) { n = n.host; continue; }
      return n;
    }
    return this;
  };
  /* Window methods a browser always exposes. stop() aborts in-flight loads
     (nothing here is cancellable, so it is an honest no-op), and
     moveTo/resizeTo are ignored for a non-popup window — but they are
     callable, which is what pages feature-detect. */
  global.stop = function () { return undefined; };
  global.moveTo = function () { return undefined; };
  global.resizeTo = function () { return undefined; };
  global.reportError = function (err) {
    try {
      var ev = typeof global.ErrorEvent === "function"
        ? new global.ErrorEvent("error", { message: String((err && err.message) || err), error: err, cancelable: true })
        : new global.Event("error", { cancelable: true });
      global.dispatchEvent(ev);
      if (!ev.defaultPrevented) {
        globalThis.__WR_EVENT_ERRORS = globalThis.__WR_EVENT_ERRORS || [];
        if (globalThis.__WR_EVENT_ERRORS.length < 50) {
          globalThis.__WR_EVENT_ERRORS.push("reportError: " + String((err && err.message) || err).slice(0, 300));
        }
      }
    } catch (e) {}
    return undefined;
  };
  /* Chrome keeps webkit-prefixed animation-frame aliases on the same
     function; pages feature-detect them. */
  try {
    if (typeof global.requestAnimationFrame === "function" && !global.webkitRequestAnimationFrame) {
      global.webkitRequestAnimationFrame = global.requestAnimationFrame;
      global.webkitCancelAnimationFrame = global.cancelAnimationFrame;
      global.webkitCancelRequestAnimationFrame = global.cancelAnimationFrame;
    }
  } catch (eWk) {}

})(this);
