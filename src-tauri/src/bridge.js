// Gives the page the same `window.lagon` API that Electron's preload.js provides, on top of
// Tauri's IPC, so renderer/ is shared by both versions unchanged. Injected before the page runs.
(() => {
  const tauri = () => window.__TAURI__;
  const invoke = (cmd, args) => tauri().core.invoke(cmd, args);
  const listening = [];
  const on = (name) => (fn) => {
    const p = tauri().event.listen(name, (e) => fn(e.payload));
    listening.push(p);
    return p;
  };

  window.lagon = {
    onState: on('media:state'),
    onLyrics: on('media:lyrics'),
    onHover: on('island:hover'),
    onAudio: on('sys:audio'),
    onStats: on('sys:stats'),
    onFps: on('sys:fps'),
    onHud: on('sys:hud'),
    onLook: on('face:look'),
    onAway: on('face:away'),
    onSettings: on('settings:changed'),
    onPaused: on('island:paused'),
    command: (cmd) => invoke('media_command', { cmd }),
    sys: (cmd) => invoke('sys_command', { cmd }),
    setSizes: (sizes) => invoke('set_sizes', { sizes }),
    getUsage: () => invoke('get_usage'),
    getSettings: () => invoke('get_settings'),
    setSetting: (key, value) => invoke('set_setting', { key, value }),
    keyboard: (on) => invoke('keyboard', { on: !!on }),
    setOpenState: (open) => invoke('set_open', { open: !!open }),
    setFaceActive: (on) => invoke('face_active', { on: !!on }),
    relaunch: () => invoke('relaunch'),
    getDisplays: () => invoke('get_displays'),
    getWindowsTheme: () => invoke('windows_theme'),
    onWindowsTheme: on('theme:windows'),
    twitchStatus: () => invoke('twitch_status'),
    twitchConnect: () => invoke('twitch_connect'),
    twitchDisconnect: () => invoke('twitch_disconnect'),
    onTwitchStatus: on('twitch:status'),
    onTwitchStats: on('twitch:stats'),
    valorantState: () => invoke('valorant_state'),
    valorantSetKey: (key) => invoke('valorant_set_key', { key }),
    valorantClearKey: () => invoke('valorant_clear_key'),
    valorantDashboard: () => invoke('valorant_open_dashboard'),
    gagesMatch: () => invoke('gages_match'),
    onValorant: on('valorant:state'),
    discordState: () => invoke('discord_state'),
    discordConnect: () => invoke('discord_connect'),
    discordDisconnect: () => invoke('discord_disconnect'),
    discordToggle: (deafen) => invoke('discord_toggle_cmd', { deafen: !!deafen }),
    discordReauthorize: () => invoke('discord_reauthorize'),
    onDiscordVoiceSet: on('discord:voiceset'),
    hotkeysState: () => invoke('hotkeys_state'),
    hotkeysPause: (on) => invoke('hotkeys_pause', { on: !!on }),
    onHotkeys: on('hotkeys:state'),
    onDiscord: on('discord:state'),
    onDiscordDm: on('discord:dm'),
    onDiscordVoice: on('discord:voice'),
    onDiscordAvatar: on('discord:avatar'),
    obsState: () => invoke('obs_state'),
    obsSetPassword: (password) => invoke('obs_set_password', { password }),
    obsClearPassword: () => invoke('obs_clear_password'),
    obsScene: (name) => invoke('obs_scene', { name }),
    obsToggleMic: () => invoke('obs_toggle_mic'),
    onObs: on('obs:state'),
    onObsAlert: on('obs:alert'),
    updateState: () => invoke('update_state'),
    updateCheck: () => invoke('update_check'),
    updateInstall: () => invoke('update_install'),
    onUpdate: on('update:state'),
    onUpdateAvailable: on('update:available'),
    notesGet: () => invoke('notes_get'),
    notesSave: (notes) => invoke('notes_save', { notes }),
    noteQuickEnd: (restore) => invoke('note_quick_end', { restore: !!restore }),
    onQuickNote: on('notes:quick'),
    clipKeys: () => invoke('clip_keys'),
    clipTest: () => invoke('clip_test'),
    onClip: on('clip:sent'),
    onClipSaved: on('clip:saved'),
    onClipFailed: on('clip:failed'),
    clipLast: () => invoke('clip_last'),
    clipOpen: (what) => invoke('clip_open', { what }),
    resState: () => invoke('res_state'),
    resToggle: () => invoke('res_toggle'),
    onRes: on('res:state'),
  };

  // Once the page has registered its listeners, ask for the current state (track, volume…),
  // like Electron's did-finish-load did.
  window.addEventListener('DOMContentLoaded', () => {
    Promise.all(listening).then(() => invoke('page_ready'));
  });
})();
