/*
 * Reusable task-list component for build lessons.
 *
 *   <ol class="tasks" data-key="0011-stage-a">
 *     <li class="task" data-id="hard-wire-undo">
 *       <h3 class="task-title">Hard-wire undo</h3>
 *       ...anything...
 *     </li>
 *   </ol>
 *
 * Puts a checkbox in front of each task title and a running count after the list. Ticks are
 * kept in localStorage under the list's data-key and each task's data-id, so progress survives
 * closing the file across sessions. If storage is unavailable (a private window, blocked site
 * data) the boxes still work for the visit; nothing depends on them.
 *
 * Numbering is a CSS counter on .page, so several lists on one page number continuously.
 */
(function () {
  function read(key) {
    try {
      return window.localStorage.getItem(key) === "1";
    } catch (e) {
      return false;
    }
  }

  function write(key, on) {
    try {
      if (on) window.localStorage.setItem(key, "1");
      else window.localStorage.removeItem(key);
    } catch (e) {
      /* Progress is a convenience; losing it is fine. */
    }
  }

  function setup(list) {
    var tasks = Array.prototype.slice.call(list.querySelectorAll(".task"));
    if (!tasks.length) return;
    var prefix = "teach:" + (list.dataset.key || window.location.pathname) + ":";

    var count = document.createElement("p");
    count.className = "tasks-count";
    list.parentNode.insertBefore(count, list.nextSibling);

    function render() {
      var done = tasks.filter(function (t) {
        return t.classList.contains("done");
      }).length;
      count.textContent = "Done: " + done + " of " + tasks.length;
      count.classList.toggle("all", done === tasks.length);
    }

    tasks.forEach(function (task, index) {
      var title = task.querySelector(".task-title");
      if (!title) return;
      var key = prefix + (task.dataset.id || String(index + 1));

      var box = document.createElement("input");
      box.type = "checkbox";
      box.className = "task-box";
      box.setAttribute("aria-label", "Done: " + title.textContent.trim());
      box.checked = read(key);
      task.classList.toggle("done", box.checked);

      box.addEventListener("change", function () {
        task.classList.toggle("done", box.checked);
        write(key, box.checked);
        render();
      });

      title.insertBefore(box, title.firstChild);
    });

    render();
  }

  function init() {
    document.querySelectorAll(".tasks").forEach(setup);
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
