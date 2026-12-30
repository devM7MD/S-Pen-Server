/* ==========================================================================
   S-Pen-Server — app.js
   Theme toggle (system → light → dark), mobile nav, setup scrollspy.
   No dependencies, no build step.
   ========================================================================== */

(function () {
  "use strict";

  var STORAGE_KEY = "spenserver-theme";

  /* ---------- Theme ---------- */

  var root = document.documentElement;
  var themeBtn = document.getElementById("theme-toggle");
  var media = window.matchMedia("(prefers-color-scheme: dark)");

  function storedMode() {
    try {
      var v = localStorage.getItem(STORAGE_KEY);
      return v === "light" || v === "dark" || v === "system" ? v : "system";
    } catch (e) {
      return "system";
    }
  }

  function resolvedTheme(mode) {
    if (mode === "system") {
      return media.matches ? "dark" : "light";
    }
    return mode;
  }

  function applyTheme(mode) {
    root.setAttribute("data-theme", resolvedTheme(mode));
    if (themeBtn) {
      themeBtn.setAttribute("data-mode", mode);
      var label =
        mode === "system"
          ? "Theme: system (" + resolvedTheme(mode) + ") — switch to light"
          : mode === "light"
            ? "Theme: light — switch to dark"
            : "Theme: dark — switch to system";
      themeBtn.setAttribute("aria-label", label);
      themeBtn.setAttribute("title", label);
    }
  }

  // Initial state (inline <head> script already set data-theme pre-paint;
  // this syncs the button icon).
  applyTheme(storedMode());

  if (themeBtn) {
    themeBtn.addEventListener("click", function () {
      var next =
        storedMode() === "system" ? "light" : storedMode() === "light" ? "dark" : "system";
      try {
        localStorage.setItem(STORAGE_KEY, next);
      } catch (e) {
        /* private mode — theme still applies for this session */
      }
      applyTheme(next);
    });
  }

  // Follow OS changes while in "system" mode.
  function onMediaChange() {
    if (storedMode() === "system") {
      applyTheme("system");
    }
  }
  if (media.addEventListener) {
    media.addEventListener("change", onMediaChange);
  } else if (media.addListener) {
    media.addListener(onMediaChange);
  }

  /* ---------- Mobile nav ---------- */

  var menuBtn = document.getElementById("menu-toggle");
  var mobileMenu = document.getElementById("mobile-menu");

  function closeMenu() {
    if (!menuBtn || !mobileMenu) return;
    menuBtn.setAttribute("aria-expanded", "false");
    mobileMenu.classList.remove("open");
  }

  function openMenu() {
    if (!menuBtn || !mobileMenu) return;
    menuBtn.setAttribute("aria-expanded", "true");
    mobileMenu.classList.add("open");
  }

  if (menuBtn && mobileMenu) {
    menuBtn.addEventListener("click", function () {
      if (menuBtn.getAttribute("aria-expanded") === "true") {
        closeMenu();
      } else {
        openMenu();
      }
    });

    mobileMenu.addEventListener("click", function (e) {
      if (e.target.closest("a")) closeMenu();
    });

    document.addEventListener("keydown", function (e) {
      if (e.key === "Escape" && menuBtn.getAttribute("aria-expanded") === "true") {
        closeMenu();
        menuBtn.focus();
      }
    });

    document.addEventListener("click", function (e) {
      if (
        menuBtn.getAttribute("aria-expanded") === "true" &&
        !mobileMenu.contains(e.target) &&
        !menuBtn.contains(e.target)
      ) {
        closeMenu();
      }
    });
  }

  /* ---------- Setup scrollspy ---------- */

  var chips = Array.prototype.slice.call(document.querySelectorAll("[data-spy-chip]"));
  var panels = chips
    .map(function (chip) {
      var id = chip.getAttribute("href");
      return id && id.charAt(0) === "#" ? document.querySelector(id) : null;
    })
    .filter(Boolean);

  if (chips.length && panels.length && "IntersectionObserver" in window) {
    var current = null;

    var setActive = function (panel) {
      if (current === panel) return;
      current = panel;
      chips.forEach(function (chip) {
        var on = panel && chip.getAttribute("href") === "#" + panel.id;
        chip.classList.toggle("active", !!on);
        if (on) {
          chip.setAttribute("aria-current", "true");
        } else {
          chip.removeAttribute("aria-current");
        }
      });
    };

    var visible = new Map();

    var observer = new IntersectionObserver(
      function (entries) {
        entries.forEach(function (entry) {
          if (entry.isIntersecting) {
            visible.set(entry.target, entry.boundingClientRect.top);
          } else {
            visible.delete(entry.target);
          }
        });
        if (visible.size) {
          // Pick the topmost visible panel.
          var topmost = null;
          visible.forEach(function (top, panel) {
            if (topmost === null || top < topmost.top) {
              topmost = { panel: panel, top: top };
            }
          });
          if (topmost) setActive(topmost.panel);
        }
      },
      {
        rootMargin: "-40% 0px -50% 0px",
        threshold: 0,
      }
    );

    panels.forEach(function (panel) {
      observer.observe(panel);
    });
  }
})();