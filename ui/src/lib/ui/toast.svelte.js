// Toast store. toast(msg, {icon (lucide component), action, onAction, ms}) -> id. Max 3 visible (oldest dropped).
import { Check } from '@lucide/svelte';

let list = $state.raw([]);
let seq = 0;

export const toasts = { get list() { return list; } };
export function dismiss(id) { list = list.filter(t => t.id !== id); }
export function toast(msg, { icon = Check, action, onAction, ms = 2600 } = {}) {
  const id = ++seq;
  list = [...list, { id, msg, icon, action, onAction }].slice(-3);
  setTimeout(() => dismiss(id), ms);
  return id;
}
