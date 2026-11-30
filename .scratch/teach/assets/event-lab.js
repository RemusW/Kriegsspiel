/*
 * Event lab: raw events in, interpreted facts out.
 *
 *   <div class="event-lab wide" data-slop="4"></div>
 *
 * Builds a focusable pad with two logs beside it. The left log records every event the pad
 * receives, as it arrives (consecutive pointer moves and key repeats are merged into one line
 * with a count). The right log records only facts, the things an interpreter concludes:
 *
 *   - a left press is a click, or a drag once it has moved further than the slop from where it
 *     started, or is cancelled if the press is lost. The pad captures the pointer, so a drag
 *     may leave it. The slop is adjustable, and drawn as a ring around the press point.
 *   - a key's first keydown starts a hold; repeats are logged but ignored; its keyup, or the pad
 *     losing focus, ends the hold. Modifier keys are not holds.
 *   - Shift is read from each event's flags and reported as its meaning, "extend", at the press
 *     and at the release.
 *
 * It mirrors ToolInput, KeyInput and Keymap closely enough to experiment with, and is not
 * their code. Keys only reach the pad while it has focus, which clicking it gives.
 */
(function () {
  var MAX_LINES = 14;
  var MODIFIER_KEYS = { Shift: true, Control: true, Alt: true, Meta: true };
  var SVG = "http://www.w3.org/2000/svg";

  function make(tag, className, text) {
    var node = document.createElement(tag);
    if (className) node.className = className;
    if (text != null) node.textContent = text;
    return node;
  }

  function chords(e) {
    var held = [];
    if (e.shiftKey) held.push("Shift");
    if (e.ctrlKey) held.push("Ctrl");
    if (e.altKey) held.push("Alt");
    if (e.metaKey) held.push("Cmd");
    return held.length ? " [" + held.join("+") + "]" : "";
  }

  function meaning(e) {
    return e.shiftKey ? "extend" : "nothing";
  }

  function seconds(since) {
    return ((performance.now() - since) / 1000).toFixed(2) + " s";
  }

  /** A newest-first list of lines. Lines given the same merge key in a row become one line. */
  function Log(list) {
    this.list = list;
    this.lines = [];
    this.render();
  }

  Log.prototype.add = function (mergeKey, text) {
    var last = this.lines[0];
    if (mergeKey && last && last.mergeKey === mergeKey) {
      last.count += 1;
    } else {
      this.lines.unshift({ mergeKey: mergeKey, text: text, count: 1 });
      if (this.lines.length > MAX_LINES) this.lines.pop();
    }
    this.render();
  };

  Log.prototype.clear = function () {
    this.lines = [];
    this.render();
  };

  Log.prototype.render = function () {
    var list = this.list;
    list.textContent = "";
    if (!this.lines.length) {
      list.appendChild(make("li", "lab-empty", "nothing yet"));
      return;
    }
    this.lines.forEach(function (line) {
      list.appendChild(make("li", null, line.text + (line.count > 1 ? "  ×" + line.count : "")));
    });
  };

  function setup(root) {
    var slop = parseFloat(root.dataset.slop || "4");

    var bar = make("div", "lab-bar");
    var slopLabel = make("label", "lab-slop");
    var range = make("input");
    range.type = "range";
    range.min = "0";
    range.max = "24";
    range.step = "1";
    range.value = String(slop);
    var slopValue = make("span", null, slop + " px");
    slopLabel.appendChild(document.createTextNode("click slop "));
    slopLabel.appendChild(range);
    slopLabel.appendChild(slopValue);
    var status = make("span", "lab-status", "idle");
    var clear = make("button", "lab-clear", "clear");
    clear.type = "button";
    bar.appendChild(slopLabel);
    bar.appendChild(status);
    bar.appendChild(clear);

    var pad = make("div", "lab-pad");
    pad.tabIndex = 0;
    pad.setAttribute("aria-label", "Event lab. Click to focus, then click, drag or hold keys.");
    pad.appendChild(make("p", "lab-hint", "Click here first, to give it focus. Then click, drag, or hold a key."));
    var overlay = document.createElementNS(SVG, "svg");
    overlay.setAttribute("class", "lab-overlay");
    var ring = document.createElementNS(SVG, "circle");
    ring.setAttribute("class", "lab-ring");
    var line = document.createElementNS(SVG, "line");
    line.setAttribute("class", "lab-line");
    overlay.appendChild(ring);
    overlay.appendChild(line);
    pad.appendChild(overlay);

    var columns = make("div", "lab-cols");
    var left = make("div");
    var right = make("div");
    left.appendChild(make("h4", null, "Events, as they arrive"));
    right.appendChild(make("h4", null, "Facts, after interpretation"));
    var eventList = make("ol", "lab-log");
    var factList = make("ol", "lab-log lab-facts");
    left.appendChild(eventList);
    right.appendChild(factList);
    columns.appendChild(left);
    columns.appendChild(right);

    root.appendChild(bar);
    root.appendChild(pad);
    root.appendChild(columns);

    var events = new Log(eventList);
    var facts = new Log(factList);

    /** The press in progress: one at a time, like ToolInput's slot. */
    var press = null;
    /** Keys being held, by code, with when each started. */
    var held = {};
    var frame = 0;

    function local(e) {
      var box = pad.getBoundingClientRect();
      return { x: e.clientX - box.left, y: e.clientY - box.top };
    }

    function draw(point) {
      if (!press) {
        overlay.style.display = "none";
        root.classList.remove("dragging");
        return;
      }
      overlay.style.display = "block";
      ring.setAttribute("cx", press.x);
      ring.setAttribute("cy", press.y);
      ring.setAttribute("r", Math.max(slop, 0.5));
      line.setAttribute("x1", press.x);
      line.setAttribute("y1", press.y);
      line.setAttribute("x2", point ? point.x : press.x);
      line.setAttribute("y2", point ? point.y : press.y);
      root.classList.toggle("dragging", press.dragging);
    }

    // The status line is pulled every frame while anything is in progress.
    function tick() {
      frame = 0;
      var parts = [];
      if (press) parts.push(press.dragging ? "dragging" : "pressed");
      Object.keys(held).forEach(function (code) {
        parts.push(code + " held " + seconds(held[code]));
      });
      status.textContent = parts.length ? parts.join(" · ") : "idle";
      if (parts.length) frame = requestAnimationFrame(tick);
    }

    function wake() {
      if (!frame) frame = requestAnimationFrame(tick);
    }

    range.addEventListener("input", function () {
      slop = parseFloat(range.value);
      slopValue.textContent = slop + " px";
    });
    clear.addEventListener("click", function () {
      events.clear();
      facts.clear();
    });

    pad.addEventListener("pointerdown", function (e) {
      events.add(null, "pointerdown, button " + e.button + chords(e));
      if (e.button !== 0 || press) return;
      var point = local(e);
      press = { id: e.pointerId, x: point.x, y: point.y, dragging: false, meaning: meaning(e) };
      try {
        pad.setPointerCapture(e.pointerId);
      } catch (error) {
        // The pointer is no longer active, so there is nothing to keep receiving.
      }
      draw(point);
      wake();
    });

    pad.addEventListener("pointermove", function (e) {
      events.add("move", "pointermove");
      if (!press || e.pointerId !== press.id) return;
      var point = local(e);
      if (!press.dragging && Math.hypot(point.x - press.x, point.y - press.y) > slop) {
        press.dragging = true;
        facts.add(null, "drag began: moved past " + slop + " px");
      }
      draw(point);
    });

    pad.addEventListener("pointerup", function (e) {
      events.add(null, "pointerup, button " + e.button + chords(e));
      if (!press || e.pointerId !== press.id || e.button !== 0) return;
      var ended = press;
      press = null; // emptied before anything else, as in ToolInput
      draw(null);
      if (ended.dragging) {
        facts.add(null, "drag ended. Shift meant " + ended.meaning + " at the press, " + meaning(e) + " at the release");
      } else {
        facts.add(null, "click. Shift meant " + meaning(e));
      }
    });

    function lost(name) {
      return function (e) {
        events.add(null, name);
        if (!press || e.pointerId !== press.id) return;
        press = null;
        draw(null);
        facts.add(null, "press lost: cancelled");
      };
    }
    pad.addEventListener("pointercancel", lost("pointercancel"));
    pad.addEventListener("lostpointercapture", lost("lostpointercapture"));

    pad.addEventListener("keydown", function (e) {
      var code = e.code || e.key;
      events.add(e.repeat ? "repeat " + code : null, "keydown " + code + (e.repeat ? " (repeat)" : "") + chords(e));
      if (e.key === " ") e.preventDefault(); // Space would scroll the page
      if (MODIFIER_KEYS[e.key] || e.repeat || held[code]) return;
      held[code] = performance.now();
      facts.add(null, code + " hold began");
      wake();
    });

    pad.addEventListener("keyup", function (e) {
      var code = e.code || e.key;
      events.add(null, "keyup " + code + chords(e));
      if (!held[code]) return;
      facts.add(null, code + " held for " + seconds(held[code]));
      delete held[code];
    });

    pad.addEventListener("focus", function () {
      root.classList.add("focused");
    });

    pad.addEventListener("blur", function () {
      root.classList.remove("focused");
      events.add(null, "blur: focus left the pad");
      Object.keys(held).forEach(function (code) {
        facts.add(null, code + " hold ended by blur after " + seconds(held[code]));
        delete held[code];
      });
    });
  }

  function init() {
    document.querySelectorAll(".event-lab").forEach(setup);
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
