// Petits composants d'interface : notifications, boîtes de dialogue, menus.

export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attrs: Record<string, string> = {},
  ...children: (Node | string | null | undefined)[]
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === "class") el.className = v;
    else el.setAttribute(k, v);
  }
  for (const c of children) if (c != null) el.append(c);
  return el;
}

export function toast(message: string, kind: "info" | "error" | "success" = "info", ms = 3500): void {
  let host = document.getElementById("toasts");
  if (!host) {
    host = h("div", { id: "toasts" });
    document.body.append(host);
  }
  const el = h("div", { class: `toast ${kind}`, role: "status" }, message);
  host.append(el);
  requestAnimationFrame(() => el.classList.add("show"));
  setTimeout(() => {
    el.classList.remove("show");
    setTimeout(() => el.remove(), 300);
  }, ms);
}

/** Boîte de confirmation. Résout `true` si l'utilisateur confirme. */
export function confirmDialog(title: string, body: string, confirmLabel = "Confirmer", danger = true): Promise<boolean> {
  return new Promise((resolve) => {
    const ok = h("button", { class: danger ? "btn danger" : "btn primary" }, confirmLabel);
    const cancel = h("button", { class: "btn" }, "Annuler");
    const box = h("div", { class: "dialog", role: "dialog", "aria-modal": "true" }, h("h2", {}, title), h("p", {}, body), h("div", { class: "dialog-actions" }, cancel, ok));
    const overlay = h("div", { class: "overlay" }, box);
    const prevFocus = document.activeElement as HTMLElement | null;
    const close = (v: boolean) => {
      overlay.remove();
      document.removeEventListener("keydown", onKey, true);
      prevFocus?.focus();
      resolve(v);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        close(false);
      } else if (e.key === "Enter") {
        e.preventDefault();
        e.stopPropagation();
        close(true);
      }
    };
    ok.onclick = () => close(true);
    cancel.onclick = () => close(false);
    overlay.onmousedown = (e) => {
      if (e.target === overlay) close(false);
    };
    document.addEventListener("keydown", onKey, true);
    document.body.append(overlay);
    ok.focus();
  });
}

/** Panneau d'information fermable (erreurs de configuration, etc.). */
export function infoDialog(title: string, content: Node, actions: { label: string; run: () => void }[] = []): void {
  const close = h("button", { class: "btn primary" }, "Fermer");
  const extra = actions.map((a) => {
    const b = h("button", { class: "btn" }, a.label);
    b.onclick = () => {
      a.run();
      done();
    };
    return b;
  });
  const box = h("div", { class: "dialog wide", role: "dialog", "aria-modal": "true" }, h("h2", {}, title), content, h("div", { class: "dialog-actions" }, ...extra, close));
  const overlay = h("div", { class: "overlay" }, box);
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      done();
    }
  };
  const done = () => {
    overlay.remove();
    document.removeEventListener("keydown", onKey, true);
  };
  close.onclick = done;
  overlay.onmousedown = (e) => {
    if (e.target === overlay) done();
  };
  document.addEventListener("keydown", onKey, true);
  document.body.append(overlay);
  close.focus();
}

/** Menu contextuel ancré sous un élément, ou au point cliqué. */
export function popupMenu(anchor: HTMLElement | { x: number; y: number }, items: { label: string; hint?: string; run: () => void }[]): void {
  document.querySelector(".menu")?.remove();
  const menu = h("div", { class: "menu", role: "menu" });
  const buttons = items.map((it) => {
    const b = h("button", { class: "menu-item", role: "menuitem" }, h("span", {}, it.label), it.hint ? h("span", { class: "hint" }, it.hint) : null);
    b.onclick = () => {
      cleanup();
      it.run();
    };
    menu.append(b);
    return b;
  });
  const at = anchor instanceof HTMLElement ? { x: anchor.getBoundingClientRect().left, y: anchor.getBoundingClientRect().bottom + 6 } : anchor;
  menu.style.left = `${Math.min(at.x, window.innerWidth - 280)}px`;
  menu.style.top = `${Math.min(at.y, window.innerHeight - 44 * items.length - 20)}px`;
  const onDown = (e: MouseEvent) => {
    if (!menu.contains(e.target as Node)) cleanup();
  };
  const onKey = (e: KeyboardEvent) => {
    const i = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "Escape") cleanup();
    else if (e.key === "ArrowDown") buttons[(i + 1) % buttons.length]?.focus();
    else if (e.key === "ArrowUp") buttons[(i - 1 + buttons.length) % buttons.length]?.focus();
    else return;
    e.preventDefault();
    e.stopPropagation();
  };
  const cleanup = () => {
    menu.remove();
    document.removeEventListener("mousedown", onDown, true);
    document.removeEventListener("keydown", onKey, true);
    document.dispatchEvent(new CustomEvent("aether:overlay-closed"));
  };
  document.addEventListener("mousedown", onDown, true);
  document.addEventListener("keydown", onKey, true);
  document.body.append(menu);
  buttons[0]?.focus();
}

/**
 * Boîte avec un formulaire (champs fournis par l'appelant). Entrée valide,
 * Échap annule. Résout `true` si l'utilisateur valide.
 */
export function formDialog(title: string, content: Node, confirmLabel = "Valider", onOpen?: () => void): Promise<boolean> {
  return new Promise((resolve) => {
    const ok = h("button", { class: "btn primary" }, confirmLabel);
    const cancel = h("button", { class: "btn" }, "Annuler");
    const box = h("div", { class: "dialog wide", role: "dialog", "aria-modal": "true" }, h("h2", {}, title), content, h("div", { class: "dialog-actions" }, cancel, ok));
    const overlay = h("div", { class: "overlay" }, box);
    const prevFocus = document.activeElement as HTMLElement | null;
    const close = (v: boolean) => {
      overlay.remove();
      document.removeEventListener("keydown", onKey, true);
      prevFocus?.focus();
      resolve(v);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        close(false);
      } else if (e.key === "Enter" && (e.target as HTMLElement)?.tagName !== "BUTTON") {
        e.preventDefault();
        e.stopPropagation();
        close(true);
      }
    };
    ok.onclick = () => close(true);
    cancel.onclick = () => close(false);
    overlay.onmousedown = (e) => {
      if (e.target === overlay) close(false);
    };
    document.addEventListener("keydown", onKey, true);
    document.body.append(overlay);
    if (onOpen) onOpen();
    else ok.focus();
  });
}
