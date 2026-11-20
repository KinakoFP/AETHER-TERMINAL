// Identifiants des actions implémentées par l'interface. Le test
// `actions.test.ts` vérifie que cette liste correspond exactement à
// `shared/actions.json` (la liste que valide la configuration Rust), et le
// typage de `app.ts` impose un gestionnaire pour chacune : aucune action
// déclarée ne peut rester sans effet.

export const ACTION_IDS = [
  "tab.new",
  "tab.close",
  "tab.next",
  "tab.prev",
  "tab.move.left",
  "tab.move.right",
  "pane.split.horizontal",
  "pane.split.vertical",
  "pane.close",
  "pane.focus.next",
  "pane.focus.prev",
  "pane.swap.next",
  "palette.toggle",
  "search.toggle",
  "clipboard.copy",
  "clipboard.paste",
  "font.increase",
  "font.decrease",
  "font.reset",
  "terminal.clear",
  "config.open",
  "config.reload",
  "window.toggle-fullscreen",
  "profile.menu",
  "theme.menu",
  "studio.open",
  "config.errors",
] as const;

export type ActionId = (typeof ACTION_IDS)[number];
