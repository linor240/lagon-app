// Lagon helper: now playing (music), system volume, per-app volume, PC stats, screen time.
// Prints one JSON object per line on stdout, reads commands from stdin:
//   master <0..1> | mute <0|1> | app <key> <0..1> | appmute <key> <0|1>
//   stats <0|1>   | pinghost <host> | idle <minutes> | faceidle <seconds>
//   audio <0|1>   | fg <0|1>   (turn the sound watcher / foreground watcher on or off)
//   media <0|1>   | mtoggle | mnext | mprev | mseek <ms>   (now playing)
//   mprio <0|1>   (1: a music player — Spotify, Deezer… — wins over a browser's sound)
//   hud <caps|lang|battery|net|bright|bt> <0|1>   (closed-island pop-ups)
//   fullscreen <0|1>   (report when an app in front covers the main screen)
//   fsmonitor <primary|\\.\DISPLAYn>   (which screen counts for fullscreen: the one Lagon is on)
//   pause <0|1>   (fullscreen game: only the fullscreen check and a slow foreground check keep running)
//   icon <exe path>   -> {"t":"icon","exe":...,"data":"data:image/png;base64,..."} ('' if none)
//   fps <0|1>   (frames per second of the app in front, from Windows' own DXGI events: ETW, never the game)
//   fpscheck    -> {"t":"fpsaccess","ok":bool}   (may this account read those events?)
//   fpsgrant    -> asks Windows (UAC) to add this account to "Performance Log Users", once
//   LagonHelper.exe grantfps <user SID>   (the elevated side of fpsgrant)
//   voice <0|1>   (offline "Lagoune clip moi ca" voice command, Windows' speech recognizer; keeps running while paused)
//                 also the voice assistant: "Lagoune t'es la" then a command (the app decides what is allowed)
//   mplay | mpause   (music: play / pause, for the voice assistant) | vol <up|down>   (system volume +-10 %)
//   chime <wake|ok|bye|no>   (the assistant's little sounds, made here, played with winmm)
// Built with the C# compiler that ships with Windows (.NET Framework 4).
using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Net.NetworkInformation;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Text;
using System.Threading;
using Windows.Foundation;
using Windows.Media.Control;
using Windows.Storage.Streams;
using Windows.Devices.Enumeration;

namespace Lagon
{
    // ---------------- Core Audio COM interfaces ----------------
    [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumeratorCo { }

    [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IMMDeviceEnumerator
    {
        void EnumAudioEndpoints(int dataFlow, int stateMask, out IntPtr devices);
        void GetDefaultAudioEndpoint(int dataFlow, int role, out IMMDevice endpoint);
    }

    [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IMMDevice
    {
        void Activate(ref Guid iid, int clsCtx, IntPtr activationParams, [MarshalAs(UnmanagedType.IUnknown)] out object iface);
        void OpenPropertyStore(int access, out IntPtr store);
        void GetId([MarshalAs(UnmanagedType.LPWStr)] out string id);
        void GetState(out int state);
    }

    [ComImport, Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioEndpointVolume
    {
        void RegisterControlChangeNotify(IntPtr notify);
        void UnregisterControlChangeNotify(IntPtr notify);
        void GetChannelCount(out uint count);
        void SetMasterVolumeLevel(float db, ref Guid ctx);
        void SetMasterVolumeLevelScalar(float level, ref Guid ctx);
        void GetMasterVolumeLevel(out float db);
        void GetMasterVolumeLevelScalar(out float level);
        void SetChannelVolumeLevel(uint ch, float db, ref Guid ctx);
        void SetChannelVolumeLevelScalar(uint ch, float level, ref Guid ctx);
        void GetChannelVolumeLevel(uint ch, out float db);
        void GetChannelVolumeLevelScalar(uint ch, out float level);
        void SetMute([MarshalAs(UnmanagedType.Bool)] bool mute, ref Guid ctx);
        void GetMute([MarshalAs(UnmanagedType.Bool)] out bool mute);
    }

    [ComImport, Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioSessionManager2
    {
        void GetAudioSessionControl(IntPtr sessionGuid, int flags, out IntPtr control);
        void GetSimpleAudioVolume(IntPtr sessionGuid, int flags, out IntPtr volume);
        void GetSessionEnumerator(out IAudioSessionEnumerator sessions);
    }

    [ComImport, Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioSessionEnumerator
    {
        void GetCount(out int count);
        void GetSession(int index, out IAudioSessionControl2 session);
    }

    [ComImport, Guid("bfb7ff88-7239-4fc9-8fa2-07c950be9c6d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioSessionControl2
    {
        void GetState(out int state);
        void GetDisplayName([MarshalAs(UnmanagedType.LPWStr)] out string name);
        void SetDisplayName([MarshalAs(UnmanagedType.LPWStr)] string name, ref Guid ctx);
        void GetIconPath([MarshalAs(UnmanagedType.LPWStr)] out string path);
        void SetIconPath([MarshalAs(UnmanagedType.LPWStr)] string path, ref Guid ctx);
        void GetGroupingParam(out Guid param);
        void SetGroupingParam(ref Guid param, ref Guid ctx);
        void RegisterAudioSessionNotification(IntPtr notify);
        void UnregisterAudioSessionNotification(IntPtr notify);
        void GetSessionIdentifier([MarshalAs(UnmanagedType.LPWStr)] out string id);
        void GetSessionInstanceIdentifier([MarshalAs(UnmanagedType.LPWStr)] out string id);
        void GetProcessId(out uint pid);
        [PreserveSig] int IsSystemSoundsSession();
        void SetDuckingPreference([MarshalAs(UnmanagedType.Bool)] bool optOut);
    }

    [ComImport, Guid("87CE5498-68D6-44E5-9215-6DA47EF883D8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface ISimpleAudioVolume
    {
        void SetMasterVolume(float level, ref Guid ctx);
        void GetMasterVolume(out float level);
        void SetMute([MarshalAs(UnmanagedType.Bool)] bool mute, ref Guid ctx);
        void GetMute([MarshalAs(UnmanagedType.Bool)] out bool mute);
    }

    class AppGroup
    {
        public string Key, Name, Exe;
        public bool Active;
        public List<ISimpleAudioVolume> Volumes = new List<ISimpleAudioVolume>();
    }

    static class Native
    {
        [DllImport("kernel32.dll", SetLastError = true)] public static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
        [DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr h);

        // foreground window + idle time (screen time)
        [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
        [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
        public delegate bool EnumProc(IntPtr hwnd, IntPtr lParam);
        [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr parent, EnumProc cb, IntPtr lParam);
        [StructLayout(LayoutKind.Sequential)] public struct LASTINPUTINFO { public uint cbSize, dwTime; }
        [DllImport("user32.dll")] public static extern bool GetLastInputInfo(ref LASTINPUTINFO info);
        [DllImport("kernel32.dll")] public static extern uint GetTickCount();
        [DllImport("user32.dll")] public static extern short GetKeyState(int key);
        [DllImport("user32.dll")] public static extern IntPtr GetKeyboardLayout(uint threadId);
        [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct MONITORINFO { public int cbSize; public RECT rcMonitor, rcWork; public uint dwFlags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string szDevice; }
        [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
        [DllImport("user32.dll")] public static extern IntPtr MonitorFromWindow(IntPtr hwnd, uint flags);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool GetMonitorInfo(IntPtr monitor, ref MONITORINFO info);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hwnd, StringBuilder name, int max);
        [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr hwnd, int index);
        [DllImport("shell32.dll")] public static extern int SHQueryUserNotificationState(out int state);
        [StructLayout(LayoutKind.Sequential)] public struct SYSTEM_POWER_STATUS { public byte ACLineStatus, BatteryFlag, BatteryLifePercent, SystemStatusFlag; public int BatteryLifeTime, BatteryFullLifeTime; }
        [DllImport("kernel32.dll")] public static extern bool GetSystemPowerStatus(out SYSTEM_POWER_STATUS status);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] public static extern bool QueryFullProcessImageName(IntPtr h, int flags, StringBuilder name, ref int size);

        [StructLayout(LayoutKind.Sequential)]
        public struct MEMORYSTATUSEX
        {
            public uint dwLength, dwMemoryLoad;
            public ulong ullTotalPhys, ullAvailPhys, ullTotalPageFile, ullAvailPageFile, ullTotalVirtual, ullAvailVirtual, ullAvailExtendedVirtual;
        }
        [DllImport("kernel32.dll")] public static extern bool GlobalMemoryStatusEx(ref MEMORYSTATUSEX m);

        // PDH (English counter names work on any Windows language)
        [StructLayout(LayoutKind.Explicit)]
        public struct PDH_VALUE { [FieldOffset(0)] public uint Status; [FieldOffset(8)] public double Value; }
        [DllImport("pdh.dll", CharSet = CharSet.Unicode)] public static extern uint PdhOpenQuery(string src, IntPtr user, out IntPtr query);
        [DllImport("pdh.dll", CharSet = CharSet.Unicode)] public static extern uint PdhAddEnglishCounter(IntPtr query, string path, IntPtr user, out IntPtr counter);
        [DllImport("pdh.dll")] public static extern uint PdhCollectQueryData(IntPtr query);
        [DllImport("pdh.dll")] public static extern uint PdhGetFormattedCounterValue(IntPtr counter, uint format, IntPtr type, out PDH_VALUE value);

        // NVIDIA management library (ships with the driver)
        [StructLayout(LayoutKind.Sequential)] public struct NvUtil { public uint Gpu, Memory; }
        [StructLayout(LayoutKind.Sequential)] public struct NvMem { public ulong Total, Free, Used; }
        [DllImport("nvml.dll")] public static extern int nvmlInit_v2();
        [DllImport("nvml.dll")] public static extern int nvmlDeviceGetHandleByIndex_v2(uint index, out IntPtr device);
        [DllImport("nvml.dll")] public static extern int nvmlDeviceGetTemperature(IntPtr device, int sensor, out uint temp);
        [DllImport("nvml.dll")] public static extern int nvmlDeviceGetUtilizationRates(IntPtr device, out NvUtil util);
        [DllImport("nvml.dll")] public static extern int nvmlDeviceGetMemoryInfo(IntPtr device, out NvMem mem);
    }

    static class Program
    {
        static Guid Ctx = Guid.NewGuid();   // tags our own volume changes
        static IAudioEndpointVolume endpoint;
        static IAudioSessionManager2 sessions;
        static Dictionary<string, AppGroup> groups = new Dictionary<string, AppGroup>();
        static Dictionary<uint, string[]> procCache = new Dictionary<uint, string[]>();
        static BlockingCollection<string> commands = new BlockingCollection<string>();
        static string lastAudio = "";
        static volatile bool statsOn = false;
        static volatile bool audioOn = true;   // sound widget ("audio 0|1")
        static volatile bool fgOn = true;      // screen time / little face ("fg 0|1")
        static volatile bool mediaOn = true;   // music widget ("media 0|1")
        internal static volatile bool paused = false;   // "pause 0|1"
        static long nextDevice = 0;
        static volatile string pingHost = "1.1.1.1";
        static volatile int pingMs = -1;

        static int Main(string[] args)
        {
            if (args.Length == 2 && args[0] == "grantfps") return Fps.Grant(args[1]); // elevated by fpsgrant
            Console.OutputEncoding = new UTF8Encoding(false);
            AppDomain.CurrentDomain.ProcessExit += (o, e) => Fps.StopSession();
            var stdin = new Thread(() =>
            {
                var r = new StreamReader(Console.OpenStandardInput(), Encoding.UTF8);
                string line;
                while ((line = r.ReadLine()) != null) commands.Add(line.Trim());
                Fps.StopSession();
                Environment.Exit(0); // parent went away
            }) { IsBackground = true };
            stdin.Start();
            new Thread(PingLoop) { IsBackground = true }.Start();
            new Thread(Fps.Loop) { IsBackground = true }.Start();

            var sw = Stopwatch.StartNew();
            long nextSessions = 0, nextStats = 0;
            while (true)
            {
                long now = sw.ElapsedMilliseconds;
                bool force = false;
                try
                {
                    string cmd;
                    bool refresh = false;
                    while (commands.TryTake(out cmd)) refresh |= Handle(cmd);

                    if (audioOn && !paused)
                    {
                        if (now >= nextDevice || endpoint == null) { OpenDevice(); nextDevice = now + 2000; force = true; }
                        if (refresh || now >= nextSessions) { ReadSessions(); nextSessions = now + 1000; }
                        EmitAudio(force);
                    }
                    else if (endpoint != null)
                    {
                        // sound widget turned off: let go of the audio device
                        endpoint = null; sessions = null; groups = new Dictionary<string, AppGroup>(); lastAudio = "";
                    }
                }
                catch (Exception e) { endpoint = null; sessions = null; Emit("{\"t\":\"error\",\"m\":" + Str(e.Message) + "}"); }

                if (!paused && statsOn && now >= nextStats) { EmitStats(); nextStats = now + 1000; }
                if (fgOn && now >= nextForeground) { try { CheckForeground(); } catch { } nextForeground = now + (paused ? 5000 : 1000); }
                if (mediaOn && !paused && now >= nextMedia)
                {
                    try { CheckMedia(); }
                    catch (Exception e) { mediaMgr = null; Emit("{\"t\":\"error\",\"m\":" + Str("media: " + e.Message) + "}"); }
                    nextMedia = now + 400;
                }
                else if (!mediaOn && mediaMgr != null) { mediaMgr = null; mediaKey = null; lastMedia = ""; }
                if (!paused) { try { CheckHuds(now); } catch { } }
                if (fsOn && now >= nextFs) { nextFs = now + 500; try { CheckFullscreen(); } catch { } }
                try { Voice.Check(now); } catch { }
                // nothing fast to watch: wake up less often
                Thread.Sleep(paused ? 250 : audioOn ? 80 : mediaOn ? 100 : 250);
            }
        }

        // ---------------- audio ----------------
        static void OpenDevice()
        {
            var en = (IMMDeviceEnumerator)new MMDeviceEnumeratorCo();
            IMMDevice dev;
            en.GetDefaultAudioEndpoint(0 /*render*/, 1 /*multimedia*/, out dev);
            object o;
            var iidVol = typeof(IAudioEndpointVolume).GUID;
            dev.Activate(ref iidVol, 23 /*CLSCTX_ALL*/, IntPtr.Zero, out o);
            endpoint = (IAudioEndpointVolume)o;
            var iidMgr = typeof(IAudioSessionManager2).GUID;
            dev.Activate(ref iidMgr, 23, IntPtr.Zero, out o);
            sessions = (IAudioSessionManager2)o;
        }

        static void ReadSessions()
        {
            var fresh = new Dictionary<string, AppGroup>();
            if (sessions == null) { groups = fresh; return; }
            IAudioSessionEnumerator e;
            sessions.GetSessionEnumerator(out e);
            int n; e.GetCount(out n);
            for (int i = 0; i < n; i++)
            {
                IAudioSessionControl2 s;
                e.GetSession(i, out s);
                if (s.IsSystemSoundsSession() == 0) continue;
                int state; s.GetState(out state);
                if (state == 2) continue; // expired
                uint pid; s.GetProcessId(out pid);
                if (pid == 0) continue;
                var info = ProcInfo(pid);
                if (info == null) continue;
                AppGroup g;
                if (!fresh.TryGetValue(info[0], out g)) { g = new AppGroup { Key = info[0], Exe = info[1], Name = info[2] }; fresh[info[0]] = g; }
                g.Active |= state == 1;
                g.Volumes.Add((ISimpleAudioVolume)s);
            }
            groups = fresh;
        }

        // [key, exe path, display name] for a process id, cached
        // ---------------- now playing (Windows media session) ----------------
        // Same data the old PowerShell bridge gave: {"t":"media","active","app","title","artist","album",
        // "playing","positionMs","durationMs","updatedAtMs","art"?}. Artwork only when the track changes.
        static GlobalSystemMediaTransportControlsSessionManager mediaMgr;
        static string mediaKey = null, mediaArt = null, lastMedia = "";
        static bool sendArt = false;
        static long nextMedia = 0;
        static volatile bool musicFirst = true;

        // Browsers (and their tabs: YouTube, Twitch…) as Windows names them in media sessions.
        static readonly string[] Browsers = { "chrome", "msedge", "firefox", "opera", "brave", "vivaldi", "arc", "browser", "thebrowsercompany", "zen", "waterfox", "librewolf", "yandex", "308046b0af4a39cb" /* Firefox */ };

        static bool IsBrowser(string aumid)
        {
            string a = (aumid ?? "").ToLowerInvariant();
            foreach (var b in Browsers) if (a.Contains(b)) return true;
            return false;
        }

        // The session Lagon shows and controls. With music first: a music player (any app that isn't a
        // browser) wins over the browser, the one playing before a paused one; else Windows' choice.
        static GlobalSystemMediaTransportControlsSession PickSession()
        {
            var current = mediaMgr.GetCurrentSession();
            if (!musicFirst) return current;
            GlobalSystemMediaTransportControlsSession paused = null;
            try
            {
                foreach (var s in mediaMgr.GetSessions())
                {
                    if (IsBrowser(s.SourceAppUserModelId)) continue;
                    if (s.GetPlaybackInfo().PlaybackStatus == GlobalSystemMediaTransportControlsSessionPlaybackStatus.Playing) return s;
                    if (paused == null || (current != null && s.SourceAppUserModelId == current.SourceAppUserModelId)) paused = s;
                }
            }
            catch { }
            return paused ?? current;
        }

        // waits for a WinRT async call (the AsTask() helper needs SDK files that aren't installed)
        static T Await<T>(IAsyncOperation<T> op)
        {
            var done = new ManualResetEvent(false);
            op.Completed = (o, st) => done.Set();
            if (!done.WaitOne(5000)) throw new TimeoutException("media call timed out");
            return op.GetResults();
        }

        static void CheckMedia()
        {
            if (mediaMgr == null) mediaMgr = Await(GlobalSystemMediaTransportControlsSessionManager.RequestAsync());
            var s = PickSession();
            string body;
            long updated = 0;
            if (s == null)
            {
                mediaKey = null;
                body = "\"active\":false";
            }
            else
            {
                var props = Await(s.TryGetMediaPropertiesAsync());
                var info = s.GetPlaybackInfo();
                var tl = s.GetTimelineProperties();
                string title = props != null && props.Title != null ? props.Title : "";
                string artist = props == null ? "" : !string.IsNullOrEmpty(props.Artist) ? props.Artist : (props.AlbumArtist ?? "");
                string album = props != null && props.AlbumTitle != null ? props.AlbumTitle : "";
                string key = s.SourceAppUserModelId + "|" + title + "|" + artist;
                if (key != mediaKey) { mediaKey = key; mediaArt = ReadArt(props); sendArt = true; }
                bool playing = info.PlaybackStatus == GlobalSystemMediaTransportControlsSessionPlaybackStatus.Playing;
                updated = tl.LastUpdatedTime.ToUnixTimeMilliseconds();
                body = "\"active\":" + (title.Length > 0 ? "true" : "false") +
                       ",\"app\":" + Str(s.SourceAppUserModelId) + ",\"title\":" + Str(title) +
                       ",\"artist\":" + Str(artist) + ",\"album\":" + Str(album) +
                       ",\"playing\":" + (playing ? "true" : "false") +
                       ",\"positionMs\":" + (long)tl.Position.TotalMilliseconds +
                       ",\"durationMs\":" + (long)(tl.EndTime - tl.StartTime).TotalMilliseconds +
                       ",\"hasArt\":" + (mediaArt != null ? "true" : "false");
            }
            // compare without the timestamp, which some players bump on every poll
            if (body == lastMedia) return;
            lastMedia = body;
            string json = "{\"t\":\"media\"," + body + ",\"updatedAtMs\":" + updated;
            if (sendArt && mediaKey != null) { json += ",\"art\":" + Str(mediaArt); sendArt = false; }
            Emit(json + "}");
        }

        static string ReadArt(GlobalSystemMediaTransportControlsSessionMediaProperties props)
        {
            try
            {
                return props == null ? null : ReadImage(props.Thumbnail);
            }
            catch { return null; }
        }

        static void MediaCommand(string what, long ms)
        {
            // the voice assistant may ask while the music widget is off: get the manager on demand
            if (mediaMgr == null && (what == "play" || what == "pause" || what == "next" || what == "prev"))
            {
                try { mediaMgr = Await(GlobalSystemMediaTransportControlsSessionManager.RequestAsync()); } catch { return; }
            }
            if (mediaMgr == null) return;
            var s = PickSession();
            if (s == null) return;
            switch (what)
            {
                case "toggle": Await(s.TryTogglePlayPauseAsync()); break;
                case "play": Await(s.TryPlayAsync()); break;
                case "pause": Await(s.TryPauseAsync()); break;
                case "next": Await(s.TrySkipNextAsync()); break;
                case "prev": Await(s.TrySkipPreviousAsync()); break;
                case "seek": Await(s.TryChangePlaybackPositionAsync(ms * 10000)); break;
            }
            nextMedia = 0; // report the new state right away
        }

        // ---------------- HUD watchers (closed-island pop-ups) ----------------
        // Each one runs only while its pop-up is on ("hud <kind> 0|1") and emits
        // {"t":"hud","kind":...} when something changes. The first reading is only a baseline.
        static volatile bool hudCaps, hudLang, hudBattery, hudNet, hudBt, hudBright;
        static int lastCaps = -1, lastAc = -1, lastPct = -1;
        static long lastLang = -1; // whole keyboard layout (HKL): language AND layout, so FRA (US) -> FRA (FR) counts
        static long nextLang = 0, nextBattery = 0;
        static string lastNet = null;
        static System.Management.ManagementEventWatcher brightWatcher;
        static DeviceWatcher btWatcher;
        static readonly Dictionary<string, BtInfo> btDevices = new Dictionary<string, BtInfo>();
        static bool btReady;
        static bool netHooked;

        class BtInfo { public string Name; public bool Connected; public int Major = -1; }

        static void Hud(string kind, string fields) { Emit("{\"t\":\"hud\",\"kind\":\"" + kind + "\"" + (fields.Length > 0 ? "," + fields : "") + "}"); }

        static void SetHud(string kind, bool on)
        {
            switch (kind)
            {
                case "caps": hudCaps = on; lastCaps = -1; break;
                case "lang": hudLang = on; lastLang = -1; break;
                case "battery": hudBattery = on; lastAc = -1; lastPct = -1; break;
                case "net":
                    hudNet = on; lastNet = null;
                    if (on && !netHooked) { netHooked = true; Windows.Networking.Connectivity.NetworkInformation.NetworkStatusChanged += (s) => { if (hudNet) CheckNet(); }; }
                    if (on) CheckNet();
                    break;
                case "bright":
                    hudBright = on;
                    if (on && brightWatcher == null)
                    {
                        try
                        {
                            brightWatcher = new System.Management.ManagementEventWatcher(new System.Management.ManagementScope(@"root\WMI"),
                                new System.Management.EventQuery("SELECT * FROM WmiMonitorBrightnessEvent"));
                            brightWatcher.EventArrived += (s, e) =>
                            {
                                if (!hudBright) return;
                                try { Hud("bright", "\"value\":" + Convert.ToInt32(e.NewEvent["Brightness"])); } catch { }
                            };
                            brightWatcher.Start();
                        }
                        catch { brightWatcher = null; } // external monitors: no brightness through WMI
                    }
                    else if (!on && brightWatcher != null) { try { brightWatcher.Stop(); brightWatcher.Dispose(); } catch { } brightWatcher = null; }
                    break;
                case "bt":
                    hudBt = on;
                    if (on && btWatcher == null) StartBt();
                    else if (!on && btWatcher != null) { try { btWatcher.Stop(); } catch { } btWatcher = null; lock (btDevices) btDevices.Clear(); btReady = false; }
                    break;
            }
        }

        // called from the main loop
        static void CheckHuds(long now)
        {
            if (hudCaps)
            {
                int caps = (Native.GetKeyState(0x14) & 1) != 0 ? 1 : 0;
                if (lastCaps >= 0 && caps != lastCaps) Hud("caps", "\"on\":" + (caps == 1 ? "true" : "false"));
                lastCaps = caps;
            }
            if (hudLang && now >= nextLang)
            {
                nextLang = now + 300;
                uint pid;
                uint tid = Native.GetWindowThreadProcessId(Native.GetForegroundWindow(), out pid);
                long hkl = (long)((ulong)(long)Native.GetKeyboardLayout(tid) & 0xFFFFFFFFUL);
                if (hkl != 0 && lastLang >= 0 && hkl != lastLang)
                {
                    try
                    {
                        var ci = new CultureInfo((int)(hkl & 0xFFFF));
                        string klid = LayoutId((int)(hkl >> 16));
                        string layout = "", layoutName = "";
                        if (klid != null)
                        {
                            try { layout = new RegionInfo(Convert.ToInt32(klid.Substring(4), 16)).TwoLetterISORegionName.ToUpperInvariant(); } catch { }
                            layoutName = LayoutName(klid);
                        }
                        Hud("lang", "\"code\":" + Str(ci.TwoLetterISOLanguageName.ToUpperInvariant()) + ",\"name\":" + Str(ci.DisplayName)
                            + ",\"layout\":" + Str(layout) + ",\"layoutName\":" + Str(layoutName));
                    }
                    catch { }
                }
                if (hkl != 0) lastLang = hkl;
            }
            if (hudBattery && now >= nextBattery)
            {
                nextBattery = now + 2000;
                Native.SYSTEM_POWER_STATUS ps;
                if (Native.GetSystemPowerStatus(out ps) && ps.BatteryFlag != 128 && ps.BatteryLifePercent <= 100)
                {
                    int ac = ps.ACLineStatus == 1 ? 1 : 0, pct = ps.BatteryLifePercent;
                    string ev = null;
                    if (lastAc >= 0 && ac != lastAc) ev = ac == 1 ? "plug" : "unplug";
                    else if (lastPct >= 0 && ac == 0 && ((lastPct > 20 && pct <= 20) || (lastPct > 10 && pct <= 10))) ev = "low";
                    else if (lastPct >= 0 && ac == 1 && lastPct < 100 && pct == 100) ev = "full";
                    if (ev != null) Hud("battery", "\"event\":\"" + ev + "\",\"pct\":" + pct + ",\"charging\":" + (ac == 1 ? "true" : "false"));
                    lastAc = ac; lastPct = pct;
                }
            }
        }

        static readonly object netLock = new object();
        static void CheckNet()
        {
            try
            {
                var p = Windows.Networking.Connectivity.NetworkInformation.GetInternetConnectionProfile();
                string state, name = "";
                int bars = -1;
                if (p == null) state = "none";
                else if (p.IsWlanConnectionProfile)
                {
                    state = "wifi";
                    try { name = p.WlanConnectionProfileDetails.GetConnectedSsid(); } catch { name = p.ProfileName; }
                    var b = p.GetSignalBars();
                    if (b.HasValue) bars = b.Value;
                }
                else state = "ethernet";
                string key = state + "|" + name;
                lock (netLock)
                {
                    bool first = lastNet == null;
                    if (key == lastNet) return;
                    lastNet = key;
                    if (first) return;
                }
                Hud("net", "\"state\":\"" + state + "\",\"name\":" + Str(name) + ",\"bars\":" + bars);
            }
            catch { }
        }

        static void StartBt()
        {
            btReady = false;
            var props = new[] { "System.Devices.Aep.IsConnected", "System.Devices.Aep.Bluetooth.Cod.Major" };
            btWatcher = DeviceInformation.CreateWatcher(Windows.Devices.Bluetooth.BluetoothDevice.GetDeviceSelectorFromPairingState(true), props, DeviceInformationKind.AssociationEndpoint);
            btWatcher.Added += (w, d) => { lock (btDevices) btDevices[d.Id] = ReadBt(d.Name, d.Properties, null); };
            btWatcher.Updated += (w, u) =>
            {
                BtInfo before, after;
                lock (btDevices)
                {
                    if (!btDevices.TryGetValue(u.Id, out before)) return;
                    after = ReadBt(before.Name, u.Properties, before);
                    btDevices[u.Id] = after;
                }
                // headsets and speakers only (major class 4 = audio/video)
                if (btReady && hudBt && after.Connected != before.Connected && (after.Major == 4 || after.Major < 0))
                    Hud("bt", "\"name\":" + Str(after.Name) + ",\"connected\":" + (after.Connected ? "true" : "false"));
            };
            btWatcher.EnumerationCompleted += (w, o) => { btReady = true; };
            btWatcher.Start();
        }

        static BtInfo ReadBt(string name, IReadOnlyDictionary<string, object> props, BtInfo prev)
        {
            var b = new BtInfo { Name = name, Connected = prev != null && prev.Connected, Major = prev != null ? prev.Major : -1 };
            object v;
            if (props.TryGetValue("System.Devices.Aep.IsConnected", out v) && v != null) b.Connected = (bool)v;
            if (props.TryGetValue("System.Devices.Aep.Bluetooth.Cod.Major", out v) && v != null) b.Major = Convert.ToInt32(v);
            return b;
        }

        // any WinRT image reference -> data URL (artwork, app logos)
        static string ReadImage(IRandomAccessStreamReference reference)
        {
            if (reference == null) return null;
            var ras = Await(reference.OpenReadAsync());
            uint size = (uint)ras.Size;
            if (size < 8 || size > 8 * 1024 * 1024) return null;
            var reader = new DataReader(ras.GetInputStreamAt(0));
            Await(reader.LoadAsync(size));
            var bytes = new byte[size];
            reader.ReadBytes(bytes);
            string mime = bytes[0] == 0x89 && bytes[1] == 0x50 ? "image/png" : "image/jpeg";
            return "data:" + mime + ";base64," + Convert.ToBase64String(bytes);
        }

        // ---------------- app icons (Sound and Screen time pages) ----------------
        static void EmitIcon(string exe)
        {
            string data = "";
            try
            {
                using (var ico = System.Drawing.Icon.ExtractAssociatedIcon(exe))
                using (var bmp = ico.ToBitmap())
                using (var ms = new MemoryStream())
                {
                    bmp.Save(ms, System.Drawing.Imaging.ImageFormat.Png);
                    data = "data:image/png;base64," + Convert.ToBase64String(ms.ToArray());
                }
            }
            catch { } // protected or missing file: the page shows the app's first letter
            Emit("{\"t\":\"icon\",\"exe\":" + Str(exe) + ",\"data\":" + Str(data) + "}");
        }

        // ---------------- fullscreen app in front ----------------
        // {"t":"fullscreen","on":bool} whenever it changes (and once at start) so the island can hide.
        static volatile bool fsOn;
        static volatile string fsMonitor = "primary"; // "fsmonitor <primary|\\.\DISPLAYn>": the screen Lagon is on
        static int lastFs = -1;
        static long nextFs = 0;

        static void CheckFullscreen()
        {
            bool fs = false;
            IntPtr hwnd = Native.GetForegroundWindow();
            if (hwnd != IntPtr.Zero)
            {
                var cls = new StringBuilder(64);
                Native.GetClassName(hwnd, cls, cls.Capacity);
                string c = cls.ToString();
                // the desktop and the taskbar cover the screen too but are not "an app in fullscreen"
                if (c != "Progman" && c != "WorkerW" && c != "Shell_TrayWnd" && c != "Shell_SecondaryTrayWnd")
                {
                    Native.RECT r;
                    var mi = new Native.MONITORINFO { cbSize = Marshal.SizeOf(typeof(Native.MONITORINFO)) };
                    if (Native.GetWindowRect(hwnd, out r) && Native.GetMonitorInfo(Native.MonitorFromWindow(hwnd, 2), ref mi))
                    {
                        bool primary = fsMonitor == "primary" ? (mi.dwFlags & 1) != 0
                            : string.Equals(mi.szDevice, fsMonitor, StringComparison.OrdinalIgnoreCase);
                        bool covers = r.Left <= mi.rcMonitor.Left && r.Top <= mi.rcMonitor.Top && r.Right >= mi.rcMonitor.Right && r.Bottom >= mi.rcMonitor.Bottom;
                        // a maximised window with a title bar is not fullscreen (matters with an auto-hidden taskbar)
                        bool caption = (Native.GetWindowLong(hwnd, -16) & 0x00C00000) == 0x00C00000;
                        fs = primary && covers && !caption;
                    }
                }
            }
            int state;
            if (!fs && Native.SHQueryUserNotificationState(out state) == 0 && state == 3) fs = true; // exclusive fullscreen (Direct3D games)
            int v = fs ? 1 : 0;
            if (v != lastFs) { lastFs = v; Emit("{\"t\":\"fullscreen\",\"on\":" + (fs ? "true" : "false") + "}"); }
        }

        // ---------------- screen time ----------------
        // Reports the app in front and whether the user is actually there. Emitted only on change:
        // {"t":"fg","key":"discord.exe","name":"Discord","exe":"C:\\...","active":true}
        static volatile uint IdleLimitMs = 5 * 60 * 1000;  // screen time, changed with "idle <minutes>"
        static volatile uint FaceIdleMs = 120 * 1000;      // little face, changed with "faceidle <seconds>"
        static long nextForeground = 0;
        static string lastFg = null;

        static void CheckForeground()
        {
            IntPtr hwnd = Native.GetForegroundWindow();
            uint pid = 0;
            if (hwnd != IntPtr.Zero) Native.GetWindowThreadProcessId(hwnd, out pid);
            string[] info = pid != 0 ? ProcInfo(pid) : null;

            // Store apps live inside ApplicationFrameHost: use the child window's process instead
            if (info != null && info[0] == "applicationframehost.exe")
            {
                uint hostPid = pid, childPid = 0;
                Native.EnumChildWindows(hwnd, (h, l) => { uint p; Native.GetWindowThreadProcessId(h, out p); if (p != hostPid) { childPid = p; return false; } return true; }, IntPtr.Zero);
                if (childPid != 0) info = ProcInfo(childPid);
            }

            var lii = new Native.LASTINPUTINFO { cbSize = (uint)Marshal.SizeOf(typeof(Native.LASTINPUTINFO)) };
            Native.GetLastInputInfo(ref lii);
            uint idle = Native.GetTickCount() - lii.dwTime;

            bool locked = info == null || info[0] == "lockapp.exe" || info[0] == "logonui.exe";
            AppGroup g;
            bool playing = info != null && groups.TryGetValue(info[0], out g) && g.Active; // video, music…
            bool active = !locked && (idle < IdleLimitMs || playing);
            bool awake = !locked && (idle < FaceIdleMs || playing); // the face has its own, shorter delay

            string json = "{\"t\":\"fg\",\"key\":" + Str(info != null ? info[0] : "") + ",\"name\":" + Str(info != null ? info[2] : "") +
                          ",\"exe\":" + Str(info != null ? info[1] : "") + ",\"active\":" + (active ? "true" : "false") +
                          ",\"awake\":" + (awake ? "true" : "false") + "}";
            if (json != lastFg) { lastFg = json; Emit(json); }
            if (procCache.Count > 2000) procCache.Clear(); // process ids get reused over a long session
        }

        static string[] ProcInfo(uint pid)
        {
            string[] v;
            if (procCache.TryGetValue(pid, out v)) return v;
            v = ReadProc(pid);
            if (v != null) procCache[pid] = v;
            return v;
        }

        // [exe file name in lower case, full path, friendly name]; no cache, safe from any thread
        internal static string[] ReadProc(uint pid)
        {
            string[] v;
            IntPtr h = Native.OpenProcess(0x1000 /*QUERY_LIMITED_INFORMATION*/, false, pid);
            if (h == IntPtr.Zero) return null;
            try
            {
                var sb = new StringBuilder(1024); int size = sb.Capacity;
                if (!Native.QueryFullProcessImageName(h, 0, sb, ref size)) return null;
                string exe = sb.ToString();
                string name = Path.GetFileNameWithoutExtension(exe);
                try
                {
                    var desc = FileVersionInfo.GetVersionInfo(exe).FileDescription;
                    if (!string.IsNullOrWhiteSpace(desc) && desc.Length <= 32) name = desc.Trim();
                }
                catch { }
                v = new[] { Path.GetFileName(exe).ToLowerInvariant(), exe, name };
                return v;
            }
            finally { Native.CloseHandle(h); }
        }

        static bool Handle(string cmd)
        {
            var inv = CultureInfo.InvariantCulture;
            if (cmd == "mtoggle" || cmd == "mnext" || cmd == "mprev" || cmd == "mplay" || cmd == "mpause") { MediaCommand(cmd.Substring(1), 0); return false; }
            if (cmd == "fpscheck") { Emit("{\"t\":\"fpsaccess\",\"ok\":" + (Fps.Allowed() ? "true" : "false") + "}"); return false; }
            if (cmd == "fpsgrant") { Fps.AskGrant(); return false; }
            int sp = cmd.IndexOf(' ');
            if (sp < 0) return false;
            string verb = cmd.Substring(0, sp), rest = cmd.Substring(sp + 1);
            // "app <key> <value>": the key (exe name) may itself contain spaces
            int last = rest.LastIndexOf(' ');
            string key = last > 0 ? rest.Substring(0, last) : rest, val = last > 0 ? rest.Substring(last + 1) : "";
            try
            {
                AppGroup g;
                switch (verb)
                {
                    case "master": endpoint.SetMasterVolumeLevelScalar(Clamp(float.Parse(rest, inv)), ref Ctx); return false;
                    case "mute": endpoint.SetMute(rest == "1", ref Ctx); return false;
                    case "app":
                        if (groups.TryGetValue(key, out g)) foreach (var v in g.Volumes) v.SetMasterVolume(Clamp(float.Parse(val, inv)), ref Ctx);
                        return true;
                    case "appmute":
                        if (groups.TryGetValue(key, out g)) foreach (var v in g.Volumes) v.SetMute(val == "1", ref Ctx);
                        return true;
                    case "stats": statsOn = rest == "1"; return false;
                    case "fps": Fps.On = rest == "1"; return false;
                    case "voice": Voice.Set(rest == "1"); return false;
                    case "chime": Chime.Play(rest); return false;
                    case "vol":
                    {
                        // voice assistant: "monte le son" / "baisse le son". The device is opened on demand
                        // (the main loop lets it go again if the sound widget is off).
                        if (endpoint == null) OpenDevice();
                        float cur;
                        endpoint.GetMasterVolumeLevelScalar(out cur);
                        float next = Clamp((float)Math.Round(cur * 10 + (rest == "up" ? 1 : -1)) / 10f);
                        endpoint.SetMasterVolumeLevelScalar(next, ref Ctx);
                        if (rest == "up") endpoint.SetMute(false, ref Ctx);
                        return false;
                    }
                    case "audio": audioOn = rest == "1"; return audioOn;
                    case "fg": fgOn = rest == "1"; if (!fgOn) lastFg = null; return false;
                    case "media": mediaOn = rest == "1"; return false;
                    case "mprio": musicFirst = rest == "1"; nextMedia = 0; return false;
                    case "hud": SetHud(key, val == "1"); return false;
                    case "fullscreen": fsOn = rest == "1"; lastFs = -1; return false;
                    case "fsmonitor": fsMonitor = rest; lastFs = -1; return false;
                    case "icon": EmitIcon(rest); return false;
                    case "pause":
                        paused = rest == "1";
                        if (!paused) { nextDevice = 0; lastCaps = -1; lastLang = -1; lastAc = -1; lastPct = -1; } // fresh start, no pop-ups for what changed meanwhile
                        return false;
                    case "mseek": MediaCommand("seek", long.Parse(rest, inv)); return false;
                    case "pinghost": pingHost = rest; pingMs = -1; return false;
                    case "idle":
                    {
                        int min = int.Parse(rest, inv);
                        if (min >= 1 && min <= 60) IdleLimitMs = (uint)min * 60000;
                        return false;
                    }
                    case "faceidle":
                    {
                        int sec = int.Parse(rest, inv);
                        if (sec >= 5 && sec <= 3600) FaceIdleMs = (uint)sec * 1000;
                        return false;
                    }
                }
            }
            catch { }
            return false;
        }

        static float Clamp(float v) { return v < 0 ? 0 : v > 1 ? 1 : v; }

        static void EmitAudio(bool force)
        {
            if (endpoint == null) return;
            float master; bool muted;
            endpoint.GetMasterVolumeLevelScalar(out master);
            endpoint.GetMute(out muted);

            var sb = new StringBuilder();
            sb.Append("{\"t\":\"audio\",\"master\":").Append(Num(master)).Append(",\"muted\":").Append(muted ? "true" : "false").Append(",\"apps\":[");
            var list = new List<AppGroup>(groups.Values);
            list.Sort((a, b) => a.Active != b.Active ? (a.Active ? -1 : 1) : string.Compare(a.Name, b.Name, StringComparison.OrdinalIgnoreCase));
            bool first = true;
            foreach (var g in list)
            {
                float vol = 1; bool m = false;
                try { g.Volumes[0].GetMasterVolume(out vol); g.Volumes[0].GetMute(out m); } catch { continue; }
                if (!first) sb.Append(',');
                first = false;
                sb.Append("{\"key\":").Append(Str(g.Key)).Append(",\"name\":").Append(Str(g.Name)).Append(",\"exe\":").Append(Str(g.Exe))
                  .Append(",\"vol\":").Append(Num(vol)).Append(",\"muted\":").Append(m ? "true" : "false").Append(",\"active\":").Append(g.Active ? "true" : "false").Append('}');
            }
            sb.Append("]}");
            string json = sb.ToString();
            if (json != lastAudio || force) { lastAudio = json; Emit(json); }
        }

        // ---------------- stats ----------------
        static IntPtr pdhQuery, pdhCpu;
        static bool pdhReady, nvTried, nvOk;
        static IntPtr nvDev;

        static void EmitStats()
        {
            if (!pdhReady)
            {
                pdhReady = true;
                if (Native.PdhOpenQuery(null, IntPtr.Zero, out pdhQuery) == 0)
                {
                    if (Native.PdhAddEnglishCounter(pdhQuery, @"\Processor Information(_Total)\% Processor Utility", IntPtr.Zero, out pdhCpu) != 0)
                        Native.PdhAddEnglishCounter(pdhQuery, @"\Processor(_Total)\% Processor Time", IntPtr.Zero, out pdhCpu);
                    Native.PdhCollectQueryData(pdhQuery);
                }
            }
            double cpu = -1;
            Native.PDH_VALUE v;
            if (pdhQuery != IntPtr.Zero && Native.PdhCollectQueryData(pdhQuery) == 0 &&
                Native.PdhGetFormattedCounterValue(pdhCpu, 0x200 /*PDH_FMT_DOUBLE*/, IntPtr.Zero, out v) == 0)
                cpu = Math.Min(100, v.Value);

            var mem = new Native.MEMORYSTATUSEX { dwLength = (uint)Marshal.SizeOf(typeof(Native.MEMORYSTATUSEX)) };
            Native.GlobalMemoryStatusEx(ref mem);

            if (!nvTried)
            {
                nvTried = true;
                try { nvOk = Native.nvmlInit_v2() == 0 && Native.nvmlDeviceGetHandleByIndex_v2(0, out nvDev) == 0; } catch { nvOk = false; }
            }
            long gpu = -1, gpuTemp = -1; double vramUsed = -1, vramTotal = -1;
            if (nvOk)
            {
                try
                {
                    Native.NvUtil u; if (Native.nvmlDeviceGetUtilizationRates(nvDev, out u) == 0) gpu = u.Gpu;
                    uint t; if (Native.nvmlDeviceGetTemperature(nvDev, 0, out t) == 0) gpuTemp = t;
                    Native.NvMem m; if (Native.nvmlDeviceGetMemoryInfo(nvDev, out m) == 0) { vramUsed = m.Used / 1073741824.0; vramTotal = m.Total / 1073741824.0; }
                }
                catch { }
            }

            Emit("{\"t\":\"stats\",\"cpu\":" + Num(cpu) +
                 ",\"ramUsed\":" + Num((mem.ullTotalPhys - mem.ullAvailPhys) / 1073741824.0) +
                 ",\"ramTotal\":" + Num(mem.ullTotalPhys / 1073741824.0) +
                 ",\"gpu\":" + gpu + ",\"gpuTemp\":" + gpuTemp +
                 ",\"vramUsed\":" + Num(vramUsed) + ",\"vramTotal\":" + Num(vramTotal) +
                 ",\"ping\":" + pingMs + ",\"pingHost\":" + Str(pingHost) + "}");
        }

        static void PingLoop()
        {
            var ping = new Ping();
            while (true)
            {
                if (statsOn)
                {
                    try { var r = ping.Send(pingHost, 1000); pingMs = r.Status == IPStatus.Success ? (int)r.RoundtripTime : -1; }
                    catch { pingMs = -1; }
                }
                Thread.Sleep(statsOn ? 1500 : 300);
            }
        }

        // ---------------- output ----------------
        static readonly object outLock = new object();
        internal static void Emit(string json) { lock (outLock) { Console.Out.Write(json + "\n"); Console.Out.Flush(); } }
        static string Num(double d) { return Math.Round(d, 3).ToString(CultureInfo.InvariantCulture); }
        // Keyboard layout id ("00000409") from the high word of an HKL: a language id, or for
        // variants (0xFnnn) the "Layout Id" listed in the registry.
        static string LayoutId(int hi)
        {
            if ((hi & 0xF000) != 0xF000) return hi.ToString("X8");
            string want = (hi & 0x0FFF).ToString("X4");
            try
            {
                using (var root = Microsoft.Win32.Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Control\Keyboard Layouts"))
                    foreach (var k in root.GetSubKeyNames())
                        using (var sub = root.OpenSubKey(k))
                            if (string.Equals(sub.GetValue("Layout Id") as string, want, StringComparison.OrdinalIgnoreCase)) return k.ToUpperInvariant();
            }
            catch { }
            return null;
        }

        [DllImport("shlwapi.dll", CharSet = CharSet.Unicode)] static extern int SHLoadIndirectString(string src, StringBuilder buf, int size, IntPtr reserved);

        // The layout's name in the Windows language ("États-Unis", "Français"), from the registry.
        static string LayoutName(string klid)
        {
            try
            {
                using (var k = Microsoft.Win32.Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Control\Keyboard Layouts\" + klid))
                {
                    if (k == null) return "";
                    var shown = k.GetValue("Layout Display Name") as string;
                    if (!string.IsNullOrEmpty(shown))
                    {
                        var sb = new StringBuilder(256);
                        if (SHLoadIndirectString(shown, sb, sb.Capacity, IntPtr.Zero) == 0 && sb.Length > 0) return sb.ToString();
                    }
                    return (k.GetValue("Layout Text") as string) ?? "";
                }
            }
            catch { return ""; }
        }

        internal static string Str(string s)
        {
            if (s == null) return "null";
            var sb = new StringBuilder("\"");
            foreach (char c in s)
            {
                if (c == '"' || c == '\\') sb.Append('\\').Append(c);
                else if (c < 0x20) sb.Append("\\u").Append(((int)c).ToString("x4"));
                else sb.Append(c);
            }
            return sb.Append('"').ToString();
        }
    }
    // ---------------- FPS (ETW) ----------------
    // Counts the frames the app in front hands to Windows (DXGI "Present" events, the way PresentMon
    // does). Nothing touches the game: Windows' own event tracing reports them to a session of ours.
    // Needs an administrator or a member of "Performance Log Users" (S-1-5-32-559); fpsgrant adds this
    // account to that group once (UAC), it counts after the next Windows sign-in.
    static class Fps
    {
        public static volatile bool On = false;
        const string SessionName = "LagonFps";
        static Guid Dxgi = new Guid("CA11C036-0102-4A2D-A6AD-F03CFED5D3C9"); // Microsoft-Windows-DXGI
        const ushort PresentStart = 42;
        static readonly object gate = new object();
        static Dictionary<uint, Queue<long>> frames = new Dictionary<uint, Queue<long>>(); // pid -> QPC times
        static Dictionary<uint, int> lastSeen = new Dictionary<uint, int>();               // pid -> TickCount
        static ulong session, trace;
        static uint namePid; static string appName = ""; // the app in front, read once per app
        static Thread reader;
        static EventRecordCallback callback = OnEvent; // kept alive while Windows calls it

        [UnmanagedFunctionPointer(CallingConvention.Winapi)] delegate void EventRecordCallback(IntPtr record);
        [DllImport("advapi32.dll", CharSet = CharSet.Unicode)] static extern uint StartTraceW(out ulong handle, string name, IntPtr props);
        [DllImport("advapi32.dll", CharSet = CharSet.Unicode)] static extern uint ControlTraceW(ulong handle, string name, IntPtr props, uint code);
        [DllImport("advapi32.dll")] static extern uint EnableTraceEx2(ulong handle, ref Guid provider, uint control, byte level, ulong any, ulong all, uint timeout, IntPtr parameters);
        [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern ulong OpenTraceW(IntPtr logfile);
        [DllImport("advapi32.dll")] static extern uint ProcessTrace(ulong[] handles, uint count, IntPtr start, IntPtr end);
        [DllImport("advapi32.dll")] static extern uint CloseTrace(ulong handle);
        [DllImport("netapi32.dll", CharSet = CharSet.Unicode)] static extern uint NetLocalGroupAddMembers(string server, string group, uint level, ref IntPtr sidInfo, uint count);

        // EVENT_TRACE_PROPERTIES (120 bytes on x64) followed by room for the session name
        const int PropsSize = 120, PropsAlloc = 120 + 1024;
        static IntPtr NewProps()
        {
            IntPtr p = Marshal.AllocHGlobal(PropsAlloc);
            for (int i = 0; i < PropsAlloc; i++) Marshal.WriteByte(p, i, 0);
            Marshal.WriteInt32(p, 0, PropsAlloc);        // Wnode.BufferSize
            Marshal.WriteInt32(p, 40, 1);                // Wnode.ClientContext: QPC timestamps
            Marshal.WriteInt32(p, 44, 0x00020000);       // Wnode.Flags: WNODE_FLAG_TRACED_GUID
            Marshal.WriteInt32(p, 48, 16);               // BufferSize (KB): small buffers, fresh numbers
            Marshal.WriteInt32(p, 64, 0x00000100);       // LogFileMode: EVENT_TRACE_REAL_TIME_MODE
            Marshal.WriteInt32(p, 68, 1);                // FlushTimer: 1 s
            Marshal.WriteInt32(p, 116, PropsSize);       // LoggerNameOffset
            return p;
        }

        public static bool Allowed()
        {
            try
            {
                var me = new WindowsPrincipal(WindowsIdentity.GetCurrent());
                return me.IsInRole(new SecurityIdentifier("S-1-5-32-559")) || me.IsInRole(WindowsBuiltInRole.Administrator);
            }
            catch { return false; }
        }

        // 0 = running, otherwise a Windows error (5 = access denied)
        static uint StartSession()
        {
            IntPtr props = NewProps();
            try
            {
                uint err = StartTraceW(out session, SessionName, props);
                if (err == 183) // ERROR_ALREADY_EXISTS: left over by a crash, stop it and start again
                {
                    IntPtr p2 = NewProps();
                    try { ControlTraceW(0, SessionName, p2, 1 /*STOP*/); } finally { Marshal.FreeHGlobal(p2); }
                    err = StartTraceW(out session, SessionName, props);
                }
                if (err != 0) { session = 0; return err; }
                err = EnableTraceEx2(session, ref Dxgi, 1 /*ENABLE*/, 5 /*verbose*/, ulong.MaxValue, 0, 0, IntPtr.Zero);
                if (err != 0) { StopSession(); return err; }
            }
            finally { Marshal.FreeHGlobal(props); }

            // EVENT_TRACE_LOGFILEW (448 bytes on x64): real time, EVENT_RECORD callback, raw QPC times
            IntPtr log = Marshal.AllocHGlobal(448);
            IntPtr name = Marshal.StringToHGlobalUni(SessionName);
            for (int i = 0; i < 448; i++) Marshal.WriteByte(log, i, 0);
            Marshal.WriteIntPtr(log, 8, name);                                   // LoggerName
            Marshal.WriteInt32(log, 28, 0x00000100 | 0x10000000 | 0x00001000);  // REAL_TIME | EVENT_RECORD | RAW_TIMESTAMP
            Marshal.WriteIntPtr(log, 424, Marshal.GetFunctionPointerForDelegate(callback)); // EventRecordCallback
            ulong t = OpenTraceW(log);
            uint openErr = (uint)Marshal.GetLastWin32Error();
            if (t == ulong.MaxValue) { Marshal.FreeHGlobal(log); Marshal.FreeHGlobal(name); StopSession(); return openErr; }
            trace = t;
            // the logfile and its name stay allocated while Windows reads the session
            reader = new Thread(() =>
            {
                try { ProcessTrace(new[] { t }, 1, IntPtr.Zero, IntPtr.Zero); }
                catch { }
                finally { Marshal.FreeHGlobal(log); Marshal.FreeHGlobal(name); }
            }) { IsBackground = true };
            reader.Start();
            return 0;
        }

        static readonly object control = new object();
        public static void StopSession()
        {
            ulong t;
            bool had;
            lock (control) { had = session != 0 || trace != 0; t = trace; session = 0; trace = 0; }
            if (had) StopByName();
            if (t != 0) { try { CloseTrace(t); } catch { } }
            lock (gate) { frames.Clear(); lastSeen.Clear(); }
        }

        // also used at start: a session left behind by a helper that was killed
        static void StopByName()
        {
            IntPtr p = NewProps();
            try { ControlTraceW(0, SessionName, p, 1 /*STOP*/); } catch { } finally { Marshal.FreeHGlobal(p); }
        }

        static void OnEvent(IntPtr rec)
        {
            // EVENT_HEADER: ProcessId at 12, TimeStamp at 16, ProviderId at 24, EventDescriptor.Id at 40
            if ((ushort)Marshal.ReadInt16(rec, 40) != PresentStart) return;
            if (Marshal.ReadInt32(rec, 24) != unchecked((int)0xCA11C036)) return;
            uint pid = (uint)Marshal.ReadInt32(rec, 12);
            long ts = Marshal.ReadInt64(rec, 16);
            lock (gate)
            {
                Queue<long> q;
                if (!frames.TryGetValue(pid, out q)) { q = new Queue<long>(); frames[pid] = q; }
                q.Enqueue(ts);
                long keep = ts - Stopwatch.Frequency * 2;
                while (q.Count > 0 && q.Peek() < keep) q.Dequeue();
                lastSeen[pid] = Environment.TickCount;
            }
        }

        // frames in the last second of what Windows reported for this process (-1: it draws nothing)
        static double Rate(uint pid)
        {
            lock (gate)
            {
                Queue<long> q; int seen;
                if (!frames.TryGetValue(pid, out q) || q.Count < 2 || !lastSeen.TryGetValue(pid, out seen)) return -1;
                if (Environment.TickCount - seen > 3000) return -1;
                long newest = 0; foreach (long t in q) newest = t;
                long from = newest - Stopwatch.Frequency;
                int n = 0; foreach (long t in q) if (t > from) n++;
                return n;
            }
        }

        static void Forget()
        {
            lock (gate)
            {
                var old = new List<uint>();
                foreach (var kv in lastSeen) if (Environment.TickCount - kv.Value > 10000) old.Add(kv.Key);
                foreach (uint pid in old) { lastSeen.Remove(pid); frames.Remove(pid); }
            }
        }

        public static void Loop()
        {
            bool running = false;
            var clock = Stopwatch.StartNew();
            long retryAt = 0;
            string last = "";
            StopByName(); // left over by a helper that was killed
            while (true)
            {
                bool want = On && !Program.paused;
                if (want && !running && clock.ElapsedMilliseconds >= retryAt)
                {
                    uint err = StartSession();
                    if (err == 0) running = true;
                    else
                    {
                        retryAt = clock.ElapsedMilliseconds + 30000;
                        Program.Emit("{\"t\":\"fps\",\"state\":" + (err == 5 ? "\"denied\"" : "\"error\",\"code\":" + err) + "}");
                        last = "";
                    }
                }
                else if (!want && running) { StopSession(); running = false; last = ""; }
                else if (!want) retryAt = 0; // asked again later: try right away

                if (running)
                {
                    IntPtr hwnd = Native.GetForegroundWindow();
                    uint pid = 0;
                    if (hwnd != IntPtr.Zero) Native.GetWindowThreadProcessId(hwnd, out pid);
                    double fps = pid != 0 ? Rate(pid) : -1;
                    if (pid != namePid) { namePid = pid; string[] info = pid != 0 ? Program.ReadProc(pid) : null; appName = info != null ? info[2] : ""; }
                    string json = "{\"t\":\"fps\",\"state\":\"ok\",\"fps\":" + (int)fps + ",\"app\":" + Program.Str(fps >= 0 ? appName : "") + "}";
                    if (json != last) { last = json; Program.Emit(json); }
                    Forget();
                }
                Thread.Sleep(running ? 1000 : 500);
            }
        }

        // Not elevated: start ourselves elevated (Windows asks "Oui / Non") with this account's SID,
        // so a standard account elevated by an admin still adds *this* account.
        public static void AskGrant()
        {
            new Thread(() =>
            {
                string result;
                try
                {
                    string sid = WindowsIdentity.GetCurrent().User.Value;
                    var psi = new ProcessStartInfo(Process.GetCurrentProcess().MainModule.FileName, "grantfps " + sid)
                    { UseShellExecute = true, Verb = "runas", WindowStyle = ProcessWindowStyle.Hidden };
                    using (var p = Process.Start(psi))
                    {
                        p.WaitForExit();
                        result = p.ExitCode == 0 ? "ok" : p.ExitCode == 2 ? "already" : "error";
                    }
                }
                catch (System.ComponentModel.Win32Exception e) { result = e.NativeErrorCode == 1223 ? "cancelled" : "error"; }
                catch { result = "error"; }
                Program.Emit("{\"t\":\"fpsgrant\",\"result\":\"" + result + "\"}");
            }) { IsBackground = true }.Start();
        }

        // Elevated: add the account to the group. 0 = added, 2 = already in it, 1 = failed.
        public static int Grant(string sidText)
        {
            try
            {
                var sid = new SecurityIdentifier(sidText);
                string group = new SecurityIdentifier("S-1-5-32-559").Translate(typeof(NTAccount)).Value;
                int slash = group.IndexOf('\\');
                if (slash >= 0) group = group.Substring(slash + 1); // "BUILTIN\Utilisateurs du journal de performances"
                var bytes = new byte[sid.BinaryLength];
                sid.GetBinaryForm(bytes, 0);
                var pin = GCHandle.Alloc(bytes, GCHandleType.Pinned);
                try
                {
                    IntPtr info = pin.AddrOfPinnedObject(); // LOCALGROUP_MEMBERS_INFO_0 = { PSID }
                    uint err = NetLocalGroupAddMembers(null, group, 0, ref info, 1);
                    return err == 0 ? 0 : err == 1378 /*ERROR_MEMBER_IN_ALIAS*/ ? 2 : 1;
                }
                finally { pin.Free(); }
            }
            catch { return 1; }
        }
    }

    // ---- "Lagoune clip moi ca": offline voice command (Windows' own speech recognizer, System.Speech) ----
    // Only a tiny grammar of phrases + a wildcard "garbage" grammar that soaks up every other sentence,
    // so ordinary talk is not forced into the command. Nothing leaves the PC. Keeps listening while
    // Lagon is paused (that's when it's needed: in game). Lagon decides on the confidence and what to do.
    //   voice <0|1>  -> {"t":"voice","state":"on"|"off"|"norecognizer"|"nomic"|"error","lang"}
    //                   {"t":"voice","cmd":"clip","conf":0.0-1.0}
    static class Voice
    {
        static System.Speech.Recognition.SpeechRecognitionEngine eng;
        static bool failed; // no mic / recognizer: Check() tries again every 15 s
        static readonly object gate = new object();
        // 0.19.1: the recognizer used to go deaf for good when Windows took the mic away from it (default
        // mic changed, headset asleep / plugged again, device lost): it stopped without a word. Now the
        // main loop calls Check() every 3 s: recognition ended, or another default mic -> started again.
        static bool wanted;
        static volatile bool ended;
        static string micId;
        static long nextCheck, nextRetry;

        // The commands and their phrases (\u escapes: this file has no BOM). Measured with Windows' French
        // voice (0.19.0): every phrase 0.86-0.93; look-alikes ("il met la musique fort" 0.53, "baisse la tete"
        // 0.54, "monte le A" 0.62) stay under the app's 0.70. "He Lagoune" was dropped as a wake phrase:
        // "eh la gonzesse" gave 0.89 and "Lagoune" alone 0.82.
        static readonly string[][] FrCommands = {
            new[] { "clip", "clip moi \u00e7a", "clippe moi \u00e7a", "clip moi sa" },
            new[] { "play", "mets la musique", "remets la musique", "lance la musique" },
            new[] { "pause", "coupe la musique", "arr\u00eate la musique", "mets en pause" },
            new[] { "next", "musique suivante", "chanson suivante", "suivant" },
            new[] { "prev", "musique pr\u00e9c\u00e9dente", "chanson pr\u00e9c\u00e9dente" },
            new[] { "up", "monte le son" },
            new[] { "down", "baisse le son" },
            new[] { "cancel", "laisse tomber", "c'est bon", "merci" },
        };

        /// (grammar name, phrases): "wake", "c:<cmd>" = the command alone (the app takes it only while
        /// listening), "d:<cmd>" = "Lagoune <command>" (any time). "Lagoune clip moi ca" (0.18.1, the
        /// user's choice) is d:clip: 0.92, look-alike sentences 0.59 at most, "regarde-moi ca" is garbage.
        static List<KeyValuePair<string, string[]>> Grammars(string lang)
        {
            var g = new List<KeyValuePair<string, string[]>>();
            if (!lang.StartsWith("fr"))
            {
                g.Add(new KeyValuePair<string, string[]>("d:clip", new[] { "Lagoon clip me that", "Lagoon clip moi sa" }));
                return g;
            }
            // "Lagoune t'es la ?" (0.19.0, the user's choice): 0.92; "la gourde est la" 0.80 (the app wants 0.82)
            g.Add(new KeyValuePair<string, string[]>("wake", new[] { "Lagoune t'es l\u00e0", "Lagoune tu es l\u00e0", "Lagon t'es l\u00e0" }));
            foreach (var c in FrCommands)
            {
                var alone = new string[c.Length - 1];
                Array.Copy(c, 1, alone, 0, alone.Length);
                g.Add(new KeyValuePair<string, string[]>("c:" + c[0], alone));
                if (c[0] == "cancel") continue; // "Lagoune merci" means nothing on its own
                var direct = new List<string>();
                foreach (var a in alone) { direct.Add("Lagoune " + a); direct.Add("Lagon " + a); }
                g.Add(new KeyValuePair<string, string[]>("d:" + c[0], direct.ToArray()));
            }
            return g;
        }

        public static void Set(bool on)
        {
            lock (gate)
            {
                wanted = on;
                if (on && (eng != null || failed)) return; // already listening (or failed): the settings are sent again often
                if (!on) failed = false;
                if (!on && eng == null) return;
                Stop();
                if (!on) { Program.Emit("{\"t\":\"voice\",\"state\":\"off\"}"); return; }
                Start();
            }
        }

        /// The main loop, every 3 s while wanted (paused too): starts the recognizer again if it ended,
        /// if Windows' default mic is another one, or (every 15 s) if it could not start.
        public static void Check(long now)
        {
            if (!wanted || now < nextCheck) return;
            nextCheck = now + 3000;
            lock (gate)
            {
                if (!wanted) return;
                string why = null;
                if (eng != null && ended) why = "ended";
                else if (eng != null && DefaultMic() != micId) why = "mic";
                else if (eng == null && failed && now >= nextRetry) { nextRetry = now + 15000; why = "retry"; }
                if (why == null) return;
                Stop();
                failed = false;
                Program.Emit("{\"t\":\"voice\",\"restart\":" + Program.Str(why) + "}");
                Start();
            }
        }

        /// Id of Windows' default recording device (what SetInputToDefaultAudioDevice opens), null if none.
        static string DefaultMic()
        {
            try
            {
                var en = (IMMDeviceEnumerator)new MMDeviceEnumeratorCo();
                IMMDevice dev;
                en.GetDefaultAudioEndpoint(1 /*capture*/, 0 /*console*/, out dev);
                string id;
                dev.GetId(out id);
                return id;
            }
            catch { return null; }
        }

        static void Start()
        {
            {
                ended = false;
                micId = DefaultMic();
                System.Speech.Recognition.RecognizerInfo ri = null;
                try
                {
                    var all = System.Speech.Recognition.SpeechRecognitionEngine.InstalledRecognizers();
                    string ui = CultureInfo.CurrentUICulture.Name;
                    foreach (var r in all) if (r.Culture.Name == ui) { ri = r; break; }
                    if (ri == null) foreach (var r in all) if (r.Culture.Name.StartsWith("fr")) { ri = r; break; }
                    if (ri == null) foreach (var r in all) if (r.Culture.Name.StartsWith("en")) { ri = r; break; }
                    if (ri == null && all.Count > 0) ri = all[0];
                }
                catch { }
                if (ri == null) { failed = true; Program.Emit("{\"t\":\"voice\",\"state\":\"norecognizer\"}"); return; }
                string lang = ri.Culture.Name;
                try
                {
                    var e = new System.Speech.Recognition.SpeechRecognitionEngine(ri);
                    foreach (var kv in Grammars(lang))
                    {
                        var gb = new System.Speech.Recognition.GrammarBuilder { Culture = ri.Culture };
                        gb.Append(new System.Speech.Recognition.Choices(kv.Value));
                        e.LoadGrammar(new System.Speech.Recognition.Grammar(gb) { Name = kv.Key });
                    }
                    var wb = new System.Speech.Recognition.GrammarBuilder { Culture = ri.Culture };
                    wb.AppendWildcard();
                    e.LoadGrammar(new System.Speech.Recognition.Grammar(wb) { Name = "garbage" });
                    try { e.SetInputToDefaultAudioDevice(); }
                    catch { e.Dispose(); failed = true; Program.Emit("{\"t\":\"voice\",\"state\":\"nomic\",\"lang\":" + Program.Str(lang) + "}"); return; }
                    e.SpeechRecognized += (s, a) =>
                    {
                        if (a.Result == null || a.Result.Grammar == null) return;
                        string name = a.Result.Grammar.Name ?? "";
                        string cmd; bool direct;
                        if (name == "wake") { cmd = "wake"; direct = false; }
                        else if (name.StartsWith("d:")) { cmd = name.Substring(2); direct = true; }
                        else if (name.StartsWith("c:")) { cmd = name.Substring(2); direct = false; }
                        else return; // garbage
                        Program.Emit("{\"t\":\"voice\",\"cmd\":" + Program.Str(cmd) + ",\"direct\":" + (direct ? "true" : "false")
                            + ",\"conf\":" + a.Result.Confidence.ToString("0.00", CultureInfo.InvariantCulture) + "}");
                    };
                    // the engine stops by itself when its audio goes away: Check() starts a new one
                    e.RecognizeCompleted += (s, a) => { if (ReferenceEquals(s, eng)) ended = true; };
                    e.RecognizeAsync(System.Speech.Recognition.RecognizeMode.Multiple);
                    eng = e;
                    Program.Emit("{\"t\":\"voice\",\"state\":\"on\",\"lang\":" + Program.Str(lang) + "}");
                }
                catch (Exception ex)
                {
                    Stop();
                    failed = true;
                    Program.Emit("{\"t\":\"voice\",\"state\":\"error\",\"m\":" + Program.Str(ex.Message) + "}");
                }
            }
        }

        static void Stop()
        {
            if (eng == null) return;
            try { eng.RecognizeAsyncCancel(); } catch { }
            try { eng.Dispose(); } catch { }
            eng = null;
        }
    }
    // ---- the voice assistant's little sounds: made here (soft sine "bubbles"), played by winmm ----
    //   chime wake  rising "pi-ding": Lagon listens      chime ok   two quick bright dings: done
    //   chime bye   falling, softer: stopped listening   chime no   two low blips: not allowed
    // Each sound is built once (a few KB of 16-bit mono WAV) and kept in unmanaged memory: PlaySound
    // with SND_ASYNC reads it after the call returns, so it must never move.
    static class Chime
    {
        [DllImport("winmm.dll")] static extern bool PlaySound(IntPtr sound, IntPtr module, uint flags);
        const uint SND_ASYNC = 0x1, SND_NODEFAULT = 0x2, SND_MEMORY = 0x4;
        static readonly Dictionary<string, IntPtr> made = new Dictionary<string, IntPtr>();

        // (start Hz, end Hz, start ms, length ms, loudness 0..1)
        static double[][] Notes(string kind)
        {
            switch (kind)
            {
                case "wake": return new[] { new double[] { 620, 1040, 0, 110, 0.55 }, new double[] { 1568, 1600, 95, 330, 0.5 } };
                case "ok": return new[] { new double[] { 1318, 1330, 0, 130, 0.45 }, new double[] { 1760, 1780, 80, 260, 0.45 } };
                case "bye": return new[] { new double[] { 1175, 1150, 0, 150, 0.35 }, new double[] { 784, 760, 110, 300, 0.32 } };
                case "no": return new[] { new double[] { 392, 380, 0, 110, 0.45 }, new double[] { 370, 360, 150, 170, 0.45 } };
            }
            return null;
        }

        static IntPtr Make(double[][] notes)
        {
            const int rate = 22050;
            double endMs = 0;
            foreach (var n in notes) endMs = Math.Max(endMs, n[2] + n[3]);
            int count = (int)(rate * (endMs + 20) / 1000);
            var mix = new double[count];
            foreach (var n in notes)
            {
                int start = (int)(rate * n[2] / 1000), len = (int)(rate * n[3] / 1000);
                double phase = 0;
                for (int i = 0; i < len && start + i < count; i++)
                {
                    double t = (double)i / len;
                    double f = n[0] + (n[1] - n[0]) * Math.Min(1, t * 2.5); // quick glide, then held
                    phase += 2 * Math.PI * f / rate;
                    double env = Math.Min(1, i / (rate * 0.006)) * Math.Exp(-4.2 * t) * Math.Min(1, (len - i) / (rate * 0.008));
                    mix[start + i] += n[4] * env * (Math.Sin(phase) + 0.18 * Math.Sin(2 * phase)); // a touch of bell
                }
            }
            var ms = new MemoryStream();
            var w = new BinaryWriter(ms);
            int data = count * 2;
            w.Write(Encoding.ASCII.GetBytes("RIFF")); w.Write(36 + data); w.Write(Encoding.ASCII.GetBytes("WAVEfmt "));
            w.Write(16); w.Write((short)1); w.Write((short)1); w.Write(rate); w.Write(rate * 2); w.Write((short)2); w.Write((short)16);
            w.Write(Encoding.ASCII.GetBytes("data")); w.Write(data);
            for (int i = 0; i < count; i++) w.Write((short)Math.Max(-32767, Math.Min(32767, mix[i] * 0.42 * 32767)));
            w.Flush();
            byte[] bytes = ms.ToArray();
            IntPtr p = Marshal.AllocHGlobal(bytes.Length);
            Marshal.Copy(bytes, 0, p, bytes.Length);
            return p;
        }

        public static void Play(string kind)
        {
            try
            {
                IntPtr p;
                if (!made.TryGetValue(kind, out p))
                {
                    var notes = Notes(kind);
                    if (notes == null) return;
                    p = Make(notes);
                    made[kind] = p;
                }
                PlaySound(p, IntPtr.Zero, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
            }
            catch { }
        }
    }
}
