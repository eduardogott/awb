// Which dialogs are open; rendered once in App.svelte so anything
// (panels, the command palette) can open them.
import type { Rule } from "./types";

class Overlays {
  /** Regex workbench, optionally editing rule `index` of the active set. */
  tester = $state<{ rule: Rule | null; index?: number } | null>(null);
  library = $state<"sets" | "snippets" | null>(null);
  settings = $state(false);
  palette = $state(false);
}

export const overlays = new Overlays();
