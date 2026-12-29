// Sample notes for the preview; loaded before mock.js reads them.
window.__notes = (empty) => {
  const min = 60e3, hour = 60 * min;
  const note = (id, ago, title, summary, body, duration_ms, segments = []) => ({
    note: { id, title, body, summary, created_at: Date.now() - ago, updated_at: Date.now() - ago, duration_ms },
    segments: segments.map(([speaker, s, text], i) => ({ id: id * 100 + i, note_id: id, speaker, start_ms: s * 1000, end_ms: s * 1000 + 4000, text })),
  });
  const notes = empty ? [] : [
    note(6, 25 * min, "Site launch call", `We settled the launch date for the new site and who does what before then.
## Key points
- The home page tested well. People still miss the **price** on phones.
- Persian pages load the font twice, which costs half a second.
## Decisions
- Launch on **Thursday at 10**, and keep Friday free for fixes.
- The blog moves later, after the launch.
## Next steps
- [x] Sara: send the final photos, today
- [ ] Me: move the price above the fold, by Tuesday
- [ ] Omid: fix the font, by Wednesday`, "Ask about the old links before we switch.", 31 * min + 12e3, [
      ["me", 2, "Okay, I think everyone's here. Shall we start with the date?"],
      ["others", 9, "Yes. We can be ready on Thursday if the photos arrive today."],
      ["others", 16, "I'd rather not launch on a Friday."],
      ["me", 21, "Thursday at ten, then. Let's keep Friday free for whatever breaks."],
      ["others", 30, "فونت صفحه‌های فارسی دو بار لود می‌شه، من تا چهارشنبه درستش می‌کنم."],
      ["me", 38, "عالیه. قیمت رو هم من می‌برم بالای صفحه."],
    ]),
    note(5, 26 * hour, "جلسه‌ی هفتگی تیم", "## تصمیم‌ها\n- نسخه‌ی جدید شنبه منتشر می‌شود.\n- تست روی گوشی‌های قدیمی اضافه شد.", "", 18 * min, [["others", 1, "سلام، صدا خوبه؟"]]),
    note(4, 50 * hour, "Ideas for the podcast", "", "Three short episodes instead of one long one. Start with the story, then the numbers.", 0),
    note(3, 75 * hour, "Interview with Mina", "She has run the studio for six years and wants fewer, longer projects.", "", 47 * min, [["me", 0, "Thanks for making the time."]]),
    note(2, 170 * hour, "Rent and moving costs", "", "Deposit back by the 5th. Ask about the parking spot.", 0),
  ];
  const card = ({ note: n, segments }) => ({
    id: n.id, title: n.title, created_at: n.created_at, duration_ms: n.duration_ms, has_summary: !!n.summary,
    preview: (n.summary || n.body || segments[0]?.text || "").replace(/^#+ |^- (\[.\] )?|\*\*/gm, "").replaceAll("\n", " "),
  });
  const find = (id) => notes.find((n) => n.note.id === id);
  const connections = { clients: [{ client: "claude", installed: true, connected: true }, { client: "chat_gpt", installed: true, connected: false }], claude_code_command: "claude mcp add ...", json: "{}" };
  const recording = new URLSearchParams(location.search).has("recording") ? { note_id: 6, zero_at: Date.now() - 12 * min - 7e3, finishing: false, microphone: true, system_audio: true } : null;
  return {
    list_notes: ({ query }) => notes.filter((n) => JSON.stringify(n).toLowerCase().includes(query.toLowerCase())).map(card),
    open_note: ({ id }) => find(id),
    create_note: () => { notes.unshift(note(9, 0, "", "", "", 0)); return notes[0].note; },
    update_note: ({ id, patch }) => { const n = find(id).note; for (const k in patch) if (patch[k] !== null) n[k] = patch[k]; return n; },
    delete_note: ({ id }) => { notes.splice(notes.indexOf(find(id)), 1); return null; },
    discard_blank_note: () => false,
    note_markdown: () => "",
    get_note_recording: () => recording,
    get_note_connections: () => connections,
    set_note_connection: ({ client, connected }) => { connections.clients.find((c) => c.client === client).connected = connected; return connections; },
  };
};
