/**
 * Unsaved interface state shared across the shell (docs/12 §1 "UI state"): the status line's text and which
 * overlays are open. Anything a person would want to link to lives in the URL instead.
 */
import { create } from 'zustand';

interface UiState {
  status: string;
  commandOpen: boolean;
  helpOpen: boolean;
  announce(text: string): void;
  setCommandOpen(open: boolean): void;
  setHelpOpen(open: boolean): void;
}

export const useUi = create<UiState>((set) => ({
  status: '',
  commandOpen: false,
  helpOpen: false,
  announce: (status) => set({ status }),
  setCommandOpen: (commandOpen) => set({ commandOpen }),
  setHelpOpen: (helpOpen) => set({ helpOpen }),
}));

/** Puts a sentence in the single status line (a polite live region). */
export const announce = (text: string) => useUi.getState().announce(text);
