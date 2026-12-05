// Right-click handling. The browser's own menu is turned off everywhere. Only
// elements registered with attachContextMenu() open a menu of fluxCare's own;
// right-clicking anything else does nothing.

const registry = new WeakMap();
let openMenu = null;

/** Menu entries for an element, or `null` when there is nothing to offer. */
export function menuItemsFor(element, root = element?.ownerDocument) {
  for (let node = element; node && node !== root; node = node.parentElement) {
    const getItems = registry.get(node);
    if (getItems) return { owner: node, items: getItems() };
  }
  return null;
}

/**
 * Makes right-click (and the Menu key) on `element` open a menu.
 * `getItems()` returns [{ label, onSelect, disabled?, danger? }] and is called
 * each time, so entries always match the current state.
 */
export function attachContextMenu(element, getItems) {
  registry.set(element, getItems);
}

export function closeContextMenu() {
  if (!openMenu) return;
  openMenu.menu.remove();
  document.removeEventListener("pointerdown", openMenu.onOutside, true);
  document.removeEventListener("keydown", openMenu.onKey, true);
  window.removeEventListener("blur", closeContextMenu);
  window.removeEventListener("resize", closeContextMenu);
  window.removeEventListener("scroll", closeContextMenu, true);
  openMenu.restoreFocus?.focus?.();
  openMenu = null;
}

const MENU_CLASS =
  "fixed z-50 min-w-48 py-1 bg-page border border-default rounded-md text-cell";
const ITEM_CLASS =
  "flex w-full items-center px-3 min-h-8 text-left text-heading cursor-pointer hover:bg-nav-hover focus:bg-nav-hover disabled:opacity-55 disabled:cursor-not-allowed";

function build(items) {
  const menu = document.createElement("div");
  menu.className = MENU_CLASS;
  menu.setAttribute("role", "menu");
  for (const item of items) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = ITEM_CLASS;
    button.setAttribute("role", "menuitem");
    button.textContent = item.label;
    button.disabled = Boolean(item.disabled);
    button.addEventListener("click", () => {
      closeContextMenu();
      item.onSelect?.();
    });
    menu.append(button);
  }
  return menu;
}

/** Shows a menu at a point. Exposed for tests and keyboard use. */
export function showContextMenu(items, x, y) {
  closeContextMenu();
  if (items.length === 0) return;
  const restoreFocus = document.activeElement;
  const menu = build(items);
  menu.style.visibility = "hidden";
  document.body.append(menu);
  const { width, height } = menu.getBoundingClientRect();
  menu.style.left = `${Math.max(4, Math.min(x, window.innerWidth - width - 4))}px`;
  menu.style.top = `${Math.max(4, Math.min(y, window.innerHeight - height - 4))}px`;
  menu.style.visibility = "";

  const buttons = () => [...menu.querySelectorAll("button:not(:disabled)")];
  const onOutside = (event) => {
    if (!menu.contains(event.target)) closeContextMenu();
  };
  const onKey = (event) => {
    if (event.key === "Escape") {
      event.preventDefault();
      closeContextMenu();
      return;
    }
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (step === 0) return;
    event.preventDefault();
    const list = buttons();
    if (list.length === 0) return;
    const at = list.indexOf(document.activeElement);
    list[(at + step + list.length) % list.length].focus();
  };
  document.addEventListener("pointerdown", onOutside, true);
  document.addEventListener("keydown", onKey, true);
  window.addEventListener("blur", closeContextMenu);
  window.addEventListener("resize", closeContextMenu);
  window.addEventListener("scroll", closeContextMenu, true);
  openMenu = { menu, onOutside, onKey, restoreFocus };
  buttons()[0]?.focus();
}

/** Turns off the browser's menu everywhere and opens ours on registered items. */
export function installContextMenuGuard(doc = document) {
  doc.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    const hit = menuItemsFor(event.target, doc);
    if (!hit || hit.items.length === 0) {
      closeContextMenu();
      return;
    }
    // The Menu key reports no pointer position; use the element's corner.
    let { clientX: x, clientY: y } = event;
    if (x === 0 && y === 0) {
      const box = hit.owner.getBoundingClientRect();
      x = box.left + 16;
      y = box.top + box.height / 2;
    }
    showContextMenu(hit.items, x, y);
  });
}
