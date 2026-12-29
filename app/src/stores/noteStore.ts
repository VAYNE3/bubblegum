import { create } from "zustand";
import {
  commands,
  events,
  type Note,
  type NoteCard,
  type NotePatch,
  type NoteRecording,
  type OpenNote,
} from "@/bindings";

const PAGE = 60;

interface NoteStore {
  /** `null` until the first look. */
  cards: NoteCard[] | null;
  more: boolean;
  query: string;
  open: OpenNote | null;
  recording: NoteRecording | null;
  /** The note a summary is being written for. */
  summarizing: number | null;
  /** Follows the backend for as long as the app runs. */
  initialize: () => Promise<void>;
  refresh: () => Promise<void>;
  loadMore: () => void;
  search: (query: string) => void;
  show: (id: number | null) => Promise<void>;
  create: () => Promise<Note | null>;
  patch: (id: number, patch: Partial<NotePatch>) => Promise<void>;
  remove: (id: number) => Promise<void>;
  /** Each returns what went wrong, if anything. */
  record: (id?: number) => Promise<string | null>;
  summarize: (id: number) => Promise<string | null>;
}

let initialized = false;
let limit = PAGE;
/** Only the latest answer counts. */
let asked = 0;

export const useNoteStore = create<NoteStore>()((set, get) => ({
  cards: null,
  more: false,
  query: "",
  open: null,
  recording: null,
  summarizing: null,

  initialize: async () => {
    if (initialized) return;
    initialized = true;
    let changed = false;
    await events.noteEvent.listen(({ payload }) => {
      const { open, refresh } = get();
      switch (payload.kind) {
        case "recording": {
          changed = true;
          const before = get().recording;
          set({ recording: payload.state });
          // Started from the shortcut or the tray.
          if (payload.state && !before) {
            void get().show(payload.state.note_id);
            void refresh();
          }
          break;
        }
        case "segment_added":
          if (open?.note.id === payload.segment.note_id) {
            set({
              open: {
                ...open,
                segments: [...open.segments, payload.segment].sort(
                  (a, b) => a.start_ms - b.start_ms,
                ),
              },
            });
          }
          break;
        case "segment_removed":
          if (open?.note.id === payload.note_id) {
            set({
              open: {
                ...open,
                segments: open.segments.filter((s) => s.id !== payload.id),
              },
            });
          }
          break;
        case "changed":
          void refresh();
          if (open?.note.id === payload.id) void get().show(payload.id);
          break;
      }
    });
    const recording = await commands.getNoteRecording();
    if (!changed) set({ recording });
  },

  refresh: async () => {
    const turn = ++asked;
    const result = await commands.listNotes(get().query, limit);
    if (turn !== asked) return;
    const cards = result.status === "ok" ? result.data : [];
    set({ cards, more: cards.length === limit });
  },

  loadMore: () => {
    limit += PAGE;
    void get().refresh();
  },

  search: (query) => {
    limit = PAGE;
    set({ query });
    void get().refresh();
  },

  show: async (id) => {
    const before = get().open?.note.id;
    if (id === null) set({ open: null });
    else {
      const result = await commands.openNote(id);
      set({ open: result.status === "ok" ? result.data : null });
    }
    // A note opened and left without a word isn't worth keeping.
    if (before !== undefined && before !== id) {
      const gone = await commands.discardBlankNote(before);
      if (gone.status === "ok" && gone.data) await get().refresh();
    }
  },

  create: async () => {
    const made = await commands.createNote();
    if (made.status === "error") return null;
    await get().show(made.data.id);
    void get().refresh();
    return made.data;
  },

  patch: async (id, patch) => {
    const result = await commands.updateNote(id, {
      title: null,
      body: null,
      summary: null,
      ...patch,
    });
    const { open } = get();
    if (result.status === "ok" && open?.note.id === id) {
      set({ open: { ...open, note: result.data } });
    }
    void get().refresh();
  },

  remove: async (id) => {
    if (get().open?.note.id === id) set({ open: null });
    await commands.deleteNote(id);
    await get().refresh();
  },

  record: async (id) => {
    const note = id ?? (await get().create())?.id;
    if (note === undefined) return "";
    const result = await commands.startNoteRecording(note);
    if (result.status === "error") return result.error;
    if (!get().recording) set({ recording: result.data });
    return null;
  },

  summarize: async (id) => {
    set({ summarizing: id });
    const result = await commands.summarizeNote(id);
    set({ summarizing: null });
    if (result.status === "error") return result.error;
    const { open } = get();
    if (open?.note.id === id) set({ open: { ...open, note: result.data } });
    void get().refresh();
    return null;
  },
}));
