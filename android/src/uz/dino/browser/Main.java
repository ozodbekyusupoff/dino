package uz.dino.browser;

import android.Manifest;
import android.annotation.SuppressLint;
import android.app.*;
import android.content.*;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.graphics.*;
import android.net.Uri;
import android.net.http.SslError;
import android.os.*;
import android.print.PrintManager;
import android.view.*;
import android.view.inputmethod.InputMethodManager;
import android.webkit.*;
import android.widget.*;
import androidx.webkit.*;
import java.io.*;
import java.util.*;

/** The views. Which tab is open, what the bar says and what an AI may do is decided in the shared Rust core. */
@SuppressLint({"SetJavaScriptEnabled", "AddJavascriptInterface"})
public class Main extends Activity {
    static { System.loadLibrary("dino"); }
    static native void start(Main m, String dir, String url);
    static native void run();
    static native void post(String kind, int tab, String a, String b);
    static native void shotDone(long id, byte[] jpg);
    static native Object[] asset(String path);
    static native boolean blocks(String url, String page);

    static final String HOME = "http://dino.localhost/";
    final Handler ui = new Handler(Looper.getMainLooper());
    final Map<Integer, WebView> tabs = new HashMap<>();
    final Map<String, Long> files = new java.util.concurrent.ConcurrentHashMap<>();
    final Map<String, Uri> saved = new java.util.concurrent.ConcurrentHashMap<>();
    final Map<String, Message> popups = new HashMap<>();
    FrameLayout root, stage;
    View corner; // The menu hangs here, whatever height the bar has.
    WebView bar;
    int shown, popup, barHeight = 56;
    View full;
    WebChromeClient.CustomViewCallback fullDone;
    ValueCallback<Uri[]> choosing;
    final Map<Integer, Runnable[]> asks = new HashMap<>();

    int dp(int n) { return Math.round(n * getResources().getDisplayMetrics().density); }

    @Override protected void onCreate(Bundle b) {
        super.onCreate(null);
        if ((getApplicationInfo().flags & android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE) != 0) WebView.setWebContentsDebuggingEnabled(true);
        if (fresh) tidy(getDir("webview", 0).listFiles((d, n) -> n.startsWith("Profile ")));
        fresh = false;
        root = new FrameLayout(this);
        stage = new FrameLayout(this);
        root.setOnApplyWindowInsetsListener((v, i) -> {
            if (full != null) { root.setPadding(0, 0, 0, 0); return i; }
            if (Build.VERSION.SDK_INT >= 30) { Insets s = i.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime()); root.setPadding(s.left, s.top, s.right, s.bottom); return WindowInsets.CONSUMED; }
            root.setPadding(i.getSystemWindowInsetLeft(), i.getSystemWindowInsetTop(), i.getSystemWindowInsetRight(), i.getSystemWindowInsetBottom());
            return i.consumeSystemWindowInsets();
        });
        if (Build.VERSION.SDK_INT >= 30) getWindow().setDecorFitsSystemWindows(false);
        FrameLayout.LayoutParams p = new FrameLayout.LayoutParams(-1, -1);
        p.topMargin = dp(56);
        root.addView(stage, p);
        bar = make(0);
        root.addView(bar, new FrameLayout.LayoutParams(-1, dp(56)));
        corner = new View(this);
        root.addView(corner, new FrameLayout.LayoutParams(1, dp(56), Gravity.TOP | Gravity.END));
        setContentView(root);
        // The screen's fastest mode at this size: 90, 120 or 144 pictures a second where it can.
        Display.Mode now = getWindowManager().getDefaultDisplay().getMode(), best = now;
        for (Display.Mode m : getWindowManager().getDefaultDisplay().getSupportedModes()) if (m.getPhysicalWidth() == now.getPhysicalWidth() && m.getPhysicalHeight() == now.getPhysicalHeight() && m.getRefreshRate() > best.getRefreshRate()) best = m;
        WindowManager.LayoutParams a = getWindow().getAttributes(); a.preferredDisplayModeId = best.getModeId(); getWindow().setAttributes(a);
        theme("");
        bar.loadUrl(HOME + "bar");
        IntentFilter f = new IntentFilter(DownloadManager.ACTION_DOWNLOAD_COMPLETE);
        if (Build.VERSION.SDK_INT >= 33) registerReceiver(downloaded, f, RECEIVER_EXPORTED); else registerReceiver(downloaded, f);
        if (APART) for (String n : ProfileStore.getInstance().getAllProfileNames()) if (n.startsWith("private-")) try { ProfileStore.getInstance().deleteProfile(n); } catch (RuntimeException ignored) { } // Still in use after recreate().
        start(this, getFilesDir().getPath(), address(getIntent()));
    }
    static String address(Intent i) { return i != null && Intent.ACTION_VIEW.equals(i.getAction()) && i.getData() != null && i.getData().getScheme() != null && i.getData().getScheme().startsWith("http") ? i.getDataString() : ""; }
    @Override protected void onNewIntent(Intent i) { super.onNewIntent(i); String u = address(i); if (!u.isEmpty()) post("external", 0, u, ""); }
    final Runnable tick = new Runnable() { public void run() { post("tick", 0, "", ""); ui.postDelayed(this, 15000); } };
    @Override protected void onResume() { super.onResume(); ui.postDelayed(tick, 15000); }
    @Override protected void onPause() { super.onPause(); ui.removeCallbacks(tick); post("save", 0, "", ""); CookieManager.getInstance().flush(); }
    @Override protected void onDestroy() { unregisterReceiver(downloaded); tabs.forEach((n, v) -> { wipe(v, n); v.destroy(); }); bar.destroy(); super.onDestroy(); }
    @SuppressWarnings("deprecation")
    @Override public void onBackPressed() {
        WebView v = tabs.get(shown);
        if (full != null) unfull();
        else if (barHeight > 200) bar.evaluateJavascript("many(false)", null);
        else if (v != null && v.canGoBack()) v.goBack();
        else moveTaskToBack(true);
    }

    // ---------- one web view ----------
    class Ipc {
        final int tab; volatile String url = "";
        Ipc(int tab) { this.tab = tab; }
        // Every frame can reach this, so the address is the page's own, never a frame's word.
        @JavascriptInterface public void postMessage(String s) { if (tab == 0) post("bar", 0, s, ""); else if (!made(tab, url, s)) post("page", tab, s, url); }
    }
    String look = "";
    /** "light", "dark" or "" for the phone's own. */
    void theme(String name) {
        look = name;
        boolean dark = name.isEmpty() ? (getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES : name.equals("dark");
        int back = dark ? 0xff18221c : 0xfffbfdfb, l = Build.VERSION.SDK_INT < 30 ? 0 : WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
        root.setBackgroundColor(back); getWindow().setStatusBarColor(back); getWindow().setNavigationBarColor(back);
        if (l != 0) getWindow().getInsetsController().setSystemBarsAppearance(dark ? 0 : l, l);
        else getWindow().getDecorView().setSystemUiVisibility(dark ? 0 : View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);
    }
    @Override public void onConfigurationChanged(Configuration c) { super.onConfigurationChanged(c); if (full == null) theme(look); }
    final Set<Integer> secret = new HashSet<>();
    static final boolean APART = WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE);
    /** A new name each time, so nothing left of an earlier private tab can be met again. */
    final String apart = "private-" + System.currentTimeMillis() + "-";
    /** A private tab keeps its cookies apart, also after its page process was lost. */
    void own(WebView v, int tab) { if (secret.contains(tab) && APART) WebViewCompat.setProfile(v, apart + tab); }
    static boolean fresh = true;
    /** Folders of private tabs. If the app was killed, Android may not know them any more and would give one to a new private tab. Only before the first page. */
    static void tidy(File[] list) { if (list != null) for (File f : list) { tidy(f.listFiles()); f.delete(); } }
    /** Android deletes a profile only when it was not used since the start, so it is emptied now and deleted at the next start. */
    void wipe(WebView v, int tab) {
        if (!secret.remove(tab) || !APART) return;
        androidx.webkit.Profile p = WebViewCompat.getProfile(v);
        v.clearCache(true); p.getWebStorage().deleteAllData(); p.getCookieManager().removeAllCookies(null); p.getCookieManager().flush();
    }
    WebView make(int tab) {
        WebView v = new WebView(this);
        WebSettings s = v.getSettings();
        s.setJavaScriptEnabled(true); s.setDomStorageEnabled(true); s.setAllowFileAccess(false); s.setAllowContentAccess(false);
        s.setUseWideViewPort(true); s.setLoadWithOverviewMode(true); s.setBuiltInZoomControls(true); s.setDisplayZoomControls(false);
        s.setSupportMultipleWindows(true); s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        s.setUserAgentString(s.getUserAgentString().replace("; wv", "").replaceFirst("Version/\\d+\\.\\d+ ", ""));
        CookieManager.getInstance().setAcceptThirdPartyCookies(v, tab != 0);
        Ipc ipc = new Ipc(tab);
        // The newer channel says which frame speaks; the old one only knows the page.
        if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) WebViewCompat.addWebMessageListener(v, "ipc", Collections.singleton("*"), (w, m, origin, top, reply) -> {
            if (tab == 0) post("bar", 0, m.getData(), ""); else if (!made(tab, origin.toString(), m.getData())) post("page", tab, m.getData(), top ? origin + "/" : "");
        });
        else v.addJavascriptInterface(ipc, "ipc");
        v.setWebViewClient(new Client(tab, ipc));
        v.setWebChromeClient(new Chrome(tab));
        if (tab == 0) { v.setBackgroundColor(0); s.setSupportMultipleWindows(false); s.setBuiltInZoomControls(false); return v; }
        v.setDownloadListener((url, ua, disposition, mime, size) -> {
            if (url.startsWith("blob:") || url.startsWith("data:")) { // Only the page can read it: ui/save.js takes over from a link.
                v.evaluateJavascript("(a=>{a.href=" + org.json.JSONObject.quote(url) + ";a.download='';a.click()})(document.createElement('a'))", null); return;
            }
            File to = free(URLUtil.guessFileName(url, disposition, mime));
            post("download", tab, url, to.getPath());
            String c = (WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE) ? WebViewCompat.getProfile(v).getCookieManager() : CookieManager.getInstance()).getCookie(url);
            storage(() -> { try {
                DownloadManager.Request r = new DownloadManager.Request(Uri.parse(url)).setMimeType(mime).addRequestHeader("User-Agent", ua)
                    .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED).setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, to.getName());
                if (c != null) r.addRequestHeader("Cookie", c);
                files.put(to.getPath(), getSystemService(DownloadManager.class).enqueue(r));
            } catch (Exception e) { post("downloaded", 0, url, to.getPath()); } }, () -> post("downloaded", 0, url, to.getPath()));
        });
        return v;
    }
    File free(String name) {
        File dir = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), to = new File(dir, name);
        for (int i = 1; to.exists() || files.containsKey(to.getPath()) || saved.containsKey(to.getPath()); i++) { int d = name.lastIndexOf('.'); to = new File(dir, d > 0 ? name.substring(0, d) + " (" + i + ")" + name.substring(d) : name + " (" + i + ")"); }
        return to;
    }
    /** Android 9 and older ask before anything is written to Downloads. */
    void storage(Runnable yes, Runnable no) {
        if (Build.VERSION.SDK_INT > 28 || checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED) { yes.run(); return; }
        int code = 100 + asks.size(); asks.put(code, new Runnable[]{yes, no}); requestPermissions(new String[]{Manifest.permission.WRITE_EXTERNAL_STORAGE}, code);
    }
    /** A file the page made itself, sent by ui/save.js: "file", name, type, data address. */
    boolean made(int tab, String from, String s) {
        if (s == null || !s.startsWith("file\n")) return false;
        String[] p = s.split("\n", 4);
        int comma = p.length < 4 ? -1 : p[3].indexOf(',');
        String mime = p.length < 4 || p[2].isEmpty() ? "application/octet-stream" : p[2].split(";")[0], name = p[1].replaceAll("[/\\\\:*?\"<>|\\p{Cntrl}]", "_").replaceFirst("^\\.+", "");
        runOnUiThread(() -> {
            File to = free(name.isEmpty() ? URLUtil.guessFileName("download", null, mime) : name.length() > 120 ? name.substring(name.length() - 120) : name);
            Runnable bad = () -> post("downloaded", 0, "", to.getPath());
            post("download", tab, from, to.getPath());
            storage(() -> new Thread(() -> { try {
                byte[] b = comma < 0 ? new byte[0] : android.util.Base64.decode(p[3].substring(comma + 1), 0);
                if (Build.VERSION.SDK_INT > 28) {
                    ContentValues c = new ContentValues(); c.put("_display_name", to.getName()); c.put("mime_type", mime);
                    Uri u = getContentResolver().insert(android.provider.MediaStore.Downloads.EXTERNAL_CONTENT_URI, c);
                    try (OutputStream o = getContentResolver().openOutputStream(u)) { o.write(b); }
                    saved.put(to.getPath(), u);
                } else {
                    try (OutputStream o = new FileOutputStream(to)) { o.write(b); }
                    files.put(to.getPath(), getSystemService(DownloadManager.class).addCompletedDownload(to.getName(), to.getName(), true, mime, to.getPath(), b.length, true));
                }
                runOnUiThread(() -> post("downloaded", 1, "", to.getPath()));
            } catch (Exception e) { runOnUiThread(bad); } }).start(), bad);
        });
        return true;
    }
    final BroadcastReceiver downloaded = new BroadcastReceiver() {
        @Override public void onReceive(Context c, Intent i) {
            long id = i.getLongExtra(DownloadManager.EXTRA_DOWNLOAD_ID, -1);
            for (Map.Entry<String, Long> f : files.entrySet()) if (f.getValue() == id) {
                try (android.database.Cursor q = getSystemService(DownloadManager.class).query(new DownloadManager.Query().setFilterById(id))) {
                    boolean ok = q.moveToFirst() && q.getInt(q.getColumnIndexOrThrow(DownloadManager.COLUMN_STATUS)) == DownloadManager.STATUS_SUCCESSFUL;
                    post("downloaded", ok ? 1 : 0, "", f.getKey());
                }
            }
        }
    };

    final Set<Integer> shielded = Collections.newSetFromMap(new java.util.concurrent.ConcurrentHashMap<>());
    void shield(int tab, String on) { if (on.isEmpty()) shielded.remove(tab); else shielded.add(tab); }
    /** The phone's state for the start page. Android tells no program how busy the processor is. */
    String sys() {
        try {
            ActivityManager.MemoryInfo m = new ActivityManager.MemoryInfo(); getSystemService(ActivityManager.class).getMemoryInfo(m);
            StatFs d = new StatFs(getFilesDir().getPath()); BatteryManager b = getSystemService(BatteryManager.class);
            return new org.json.JSONObject().put("os", "Android " + Build.VERSION.RELEASE).put("chip", Build.MANUFACTURER + " " + Build.MODEL).put("cores", Runtime.getRuntime().availableProcessors())
                .put("memory", new org.json.JSONArray().put(m.totalMem - m.availMem).put(m.totalMem)).put("disk", new org.json.JSONArray().put(d.getAvailableBytes()).put(d.getTotalBytes()))
                .put("battery", b.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY)).put("charging", b.isCharging()).toString();
        } catch (Exception e) { return "{}"; }
    }

    class Client extends WebViewClient {
        final int tab; final Ipc ipc; String agent, want, next; boolean dead;
        void flush(WebView v) { dead = false; String n = next; next = null; if (n != null) { want = null; v.loadUrl(n); } }
        String[] bad; // Told only after the web view has drawn its own error page, or that one would cover ours.
        Client(int tab, Ipc ipc) { this.tab = tab; this.ipc = ipc; }
        @Override public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r) {
            Uri u = r.getUrl();
            if (!"dino.localhost".equals(u.getHost())) return tab != 0 && !r.isForMainFrame() && shielded.contains(tab) && blocks(u.toString(), ipc.url) ? new WebResourceResponse("text/plain", "utf-8", 403, "Blocked", null, new ByteArrayInputStream(new byte[0])) : null;
            Object[] a = asset(u.getPath());
            Map<String, String> h = new HashMap<>();
            h.put("Content-Security-Policy", (String) a[1]);
            return new WebResourceResponse(((String) a[0]).split(";")[0], "utf-8", 200, "OK", h, new ByteArrayInputStream((byte[]) a[2]));
        }
        @Override public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) {
            String s = String.valueOf(r.getUrl().getScheme()).toLowerCase(Locale.ROOT);
            if (tab == 0) return !r.getUrl().toString().startsWith(HOME);
            if (Arrays.asList("http", "https", "about", "data", "blob", "javascript").contains(s)) return false;
            if (r.isForMainFrame()) post("outside", tab, r.getUrl().toString(), "");
            return true;
        }
        @Override public void onPageStarted(WebView v, String url, Bitmap i) { ipc.url = url; if (url.equals(want)) want = null; if (tab == 0) return; if (agent != null) v.evaluateJavascript(agent, null); post("started", tab, url, ""); }
        @Override public void onPageFinished(WebView v, String url) { if (tab == 0) return; if (bad != null) { post("failed", tab, bad[0], bad[1]); bad = null; } else { post("finished", tab, "", ""); if (url.startsWith(DEAD)) flush(v); } }
        @Override public void doUpdateVisitedHistory(WebView v, String url, boolean again) { ipc.url = url; }
        @Override public void onReceivedError(WebView v, WebResourceRequest r, WebResourceError e) { if (tab != 0 && r.isForMainFrame()) { dead = true; bad = new String[]{r.getUrl().toString(), e.getDescription().toString()}; } }
        @Override public void onReceivedSslError(WebView v, SslErrorHandler h, SslError e) { h.cancel(); if (tab != 0 && e.getUrl().equals(v.getUrl())) post("failed", tab, e.getUrl(), "The site's certificate is not valid, so the connection is not safe"); }
        @Override public boolean onRenderProcessGone(WebView v, RenderProcessGoneDetail d) {
            if (tab == 0) { recreate(); return true; }
            String u = v.getUrl(); // The page used too much memory; the rest of Dino goes on.
            ((ViewGroup) v.getParent()).removeView(v); v.destroy(); tabs.remove(tab);
            WebView n = make(tab); own(n, tab); if (agent != null) ((Client) n.getWebViewClient()).agent = agent; else if (scripts.get(tab) != null) script(n, scripts.get(tab));
            tabs.put(tab, n); stage.addView(n, new FrameLayout.LayoutParams(-1, -1)); front(shown, ",");
            post("failed", tab, u == null ? "about:blank" : u, "The page stopped working");
            return true;
        }
    }
    class Chrome extends WebChromeClient {
        final int tab;
        Chrome(int tab) { this.tab = tab; }
        @Override public void onReceivedTitle(WebView v, String t) { if (tab != 0) post("title", tab, t, ""); }
        @Override public boolean onCreateWindow(WebView v, boolean dialog, boolean gesture, Message m) {
            if (!gesture) return false;
            // The new tab gets this very window, so a sign-in popup can still talk to its page.
            String key = "about:blank#popup-" + ++popup;
            popups.put(key, m); post("newtab", tab, key, "");
            return true;
        }
        @Override public void onCloseWindow(WebView v) { post("bar", 0, "{\"cmd\":\"close\",\"tab\":" + tab + "}", ""); }
        @Override public boolean onShowFileChooser(WebView v, ValueCallback<Uri[]> done, FileChooserParams p) {
            if (choosing != null) choosing.onReceiveValue(null);
            choosing = done;
            try { Intent i = p.createIntent(); if (p.getMode() == FileChooserParams.MODE_OPEN_MULTIPLE) i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true); startActivityForResult(i, 1); return true; } catch (ActivityNotFoundException e) { choosing = null; return false; }
        }
        @Override public void onPermissionRequest(PermissionRequest r) {
            List<String> need = new ArrayList<>();
            for (String x : r.getResources()) { if (x.equals(PermissionRequest.RESOURCE_VIDEO_CAPTURE)) need.add(Manifest.permission.CAMERA); else if (x.equals(PermissionRequest.RESOURCE_AUDIO_CAPTURE)) need.add(Manifest.permission.RECORD_AUDIO); else if (!x.equals(PermissionRequest.RESOURCE_PROTECTED_MEDIA_ID)) { r.deny(); return; } }
            if (need.isEmpty()) { r.grant(r.getResources()); return; }
            ask(r.getOrigin().getHost(), need.contains(Manifest.permission.CAMERA) ? "📷" : "🎤", need, () -> r.grant(r.getResources()), r::deny);
        }
        @Override public void onGeolocationPermissionsShowPrompt(String origin, GeolocationPermissions.Callback c) { ask(Uri.parse(origin).getHost(), "📍", Arrays.asList(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION), () -> c.invoke(origin, true, false), () -> c.invoke(origin, false, false)); }
        @Override public void onShowCustomView(View v, CustomViewCallback c) {
            full = v; fullDone = c; root.setPadding(0, 0, 0, 0); v.setBackgroundColor(Color.BLACK);
            root.addView(v, new FrameLayout.LayoutParams(-1, -1));
            getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
        }
        @Override public void onHideCustomView() { unfull(); }
    }
    void unfull() { if (full == null) return; root.removeView(full); full = null; if (fullDone != null) fullDone.onCustomViewHidden(); getWindow().getDecorView().setSystemUiVisibility(0); theme(look); root.requestApplyInsets(); }
    /** First the site asks, then Android does if it has not yet. */
    void ask(String host, String what, List<String> need, Runnable yes, Runnable no) {
        new AlertDialog.Builder(this).setTitle(host).setMessage(what).setOnCancelListener(d -> no.run()).setNegativeButton(android.R.string.cancel, (d, w) -> no.run()).setPositiveButton(android.R.string.ok, (d, w) -> {
            boolean have = true;
            for (String p : need) have &= checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED;
            if (have) { yes.run(); return; }
            int code = 100 + asks.size(); asks.put(code, new Runnable[]{yes, no}); requestPermissions(need.toArray(new String[0]), code);
        }).show();
    }
    @Override public void onRequestPermissionsResult(int code, String[] p, int[] r) { Runnable[] a = asks.remove(code); if (a == null) return; boolean ok = false; for (int x : r) ok |= x == PackageManager.PERMISSION_GRANTED; a[ok ? 0 : 1].run(); }
    @Override protected void onActivityResult(int code, int result, Intent d) {
        if (code != 1 || choosing == null) return;
        Uri[] r = WebChromeClient.FileChooserParams.parseResult(result, d);
        if (result == RESULT_OK && d != null && d.getClipData() != null) { ClipData c = d.getClipData(); r = new Uri[c.getItemCount()]; for (int i = 0; i < r.length; i++) r[i] = c.getItemAt(i).getUri(); }
        choosing.onReceiveValue(r); choosing = null;
    }

    // ---------- called by the core, always on the UI thread except wake ----------
    final Map<Integer, String> scripts = new HashMap<>();
    void script(WebView v, String agent) {
        if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) WebViewCompat.addDocumentStartJavaScript(v, agent, Collections.singleton("*"));
        else ((Client) v.getWebViewClient()).agent = agent; // Old web view: a little later than the page's first script.
    }
    void wake() { ui.post(Main::run); }
    void open(int tab, String url, String agent) {
        int id = Math.abs(tab);
        if (tab < 0) secret.add(id);
        WebView v = make(id);
        own(v, id);
        scripts.put(id, agent); script(v, agent);
        tabs.put(id, v); v.setVisibility(View.GONE);
        stage.addView(v, new FrameLayout.LayoutParams(-1, -1));
        Message m = popups.remove(url);
        if (m != null) { ((WebView.WebViewTransport) m.obj).setWebView(v); m.sendToTarget(); } else v.loadUrl(url);
    }
    void close(int tab) {
        WebView v = tabs.remove(tab);
        scripts.remove(tab);
        if (v == null) return;
        wipe(v, tab);
        stage.removeView(v); v.destroy();
    }
    void front(int tab, String awake) {
        shown = tab;
        for (Map.Entry<Integer, WebView> e : tabs.entrySet()) {
            boolean f = e.getKey() == tab, a = awake.contains("," + e.getKey() + ",");
            // A page an AI works in is only moved aside: a hidden one would be slowed down.
            e.getValue().setTranslationX(f ? 0 : 20000); e.getValue().setVisibility(f || a ? View.VISIBLE : View.GONE);
            if (f || a) e.getValue().onResume(); else e.getValue().onPause();
        }
    }
    static final String DEAD = "http://dino.localhost/error?";
    /** From a failed page until our error page stands, the web view drops new loads without a word: a site waits, the local error page is asked for again. */
    void load(int tab, String url) {
        WebView v = tabs.get(tab); if (v == null) return;
        Client c = (Client) v.getWebViewClient(); boolean ours = url.startsWith(DEAD);
        if (c.dead && !ours) { c.next = url; v.postDelayed(() -> { if (tabs.get(tab) == v) c.flush(v); }, 1000); return; }
        c.want = ours ? url : null; v.loadUrl(url);
        if (ours) for (int ms : new int[]{60, 250}) v.postDelayed(() -> { if (url.equals(c.want) && tabs.get(tab) == v) v.loadUrl(url); }, ms);
    }
    void nav(int tab, String n) { WebView v = tabs.get(tab); if (v == null) return; switch (n) { case "back": v.goBack(); break; case "forward": v.goForward(); break; case "reload": v.reload(); break; default: v.stopLoading(); } }
    int can(int tab) { WebView v = tabs.get(tab); return v == null ? 0 : (v.canGoBack() ? 1 : 0) | (v.canGoForward() ? 2 : 0); }
    String url(int tab) { WebView v = tabs.get(tab); return v == null ? null : v.getUrl(); }
    void js(int tab, String code) { WebView v = tabs.get(tab); if (v != null) v.evaluateJavascript(code, null); }
    void bar(String code) { bar.evaluateJavascript(code, null); }
    void grow(int h) { barHeight = h; ViewGroup.LayoutParams p = bar.getLayoutParams(); p.height = h > 2000 ? -1 : dp(Math.max(56, h)); bar.setLayoutParams(p); }
    void focus(int onBar) {
        if (onBar == 1) { bar.requestFocus(); ui.postDelayed(() -> getSystemService(InputMethodManager.class).showSoftInput(bar, 0), 150); }
        else { getSystemService(InputMethodManager.class).hideSoftInputFromWindow(bar.getWindowToken(), 0); WebView v = tabs.get(shown); if (v != null) v.requestFocus(); }
    }
    void zoom(int tab, String percent) { WebView v = tabs.get(tab); if (v != null) v.getSettings().setTextZoom(Integer.parseInt(percent)); }
    void print(int tab) { WebView v = tabs.get(tab); if (v != null) getSystemService(PrintManager.class).print("Dino", v.createPrintDocumentAdapter(String.valueOf(v.getTitle())), null); }
    void shot(int tab, String id) {
        WebView v = tabs.get(tab);
        if (v == null || v.getWidth() == 0) { shotDone(Long.parseLong(id), null); return; }
        ui.postDelayed(() -> {
            float k = Math.min(1f, 800f / v.getWidth());
            Bitmap b = Bitmap.createBitmap(Math.round(v.getWidth() * k), Math.round(v.getHeight() * k), Bitmap.Config.ARGB_8888);
            Canvas c = new Canvas(b); c.drawColor(Color.WHITE); c.scale(k, k); c.translate(-v.getScrollX(), -v.getScrollY()); v.draw(c);
            ByteArrayOutputStream o = new ByteArrayOutputStream(); b.compress(Bitmap.CompressFormat.JPEG, 80, o);
            shotDone(Long.parseLong(id), o.toByteArray());
        }, 100);
    }
    void menu(String items) {
        PopupMenu m = new PopupMenu(this, corner, Gravity.END);
        String[] l = items.split("\n");
        for (int i = 0; i < l.length; i++) { String[] x = l[i].split("\t"); if (x[0].equals("private") && !WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) continue; m.getMenu().add(0, i, i, x[1]); }
        m.setOnMenuItemClickListener(i -> { post("command", 0, l[i.getItemId()].split("\t")[0], ""); return true; });
        m.show();
    }
    void clear() { CookieManager.getInstance().removeAllCookies(null); WebStorage.getInstance().deleteAllData(); bar.clearCache(true); GeolocationPermissions.getInstance().clearAll(); }
    void system(int reveal, String what) {
        try {
            Intent i;
            if (what.startsWith("/")) {
                Long id = files.get(what);
                Uri u = id == null ? saved.get(what) : getSystemService(DownloadManager.class).getUriForDownloadedFile(id);
                i = reveal == 1 || u == null ? new Intent(DownloadManager.ACTION_VIEW_DOWNLOADS) : new Intent(Intent.ACTION_VIEW).setDataAndType(u, getContentResolver().getType(u)).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            } else {
                // A site may only open what an app offers to browsers.
                i = Intent.parseUri(what, what.startsWith("intent:") ? Intent.URI_INTENT_SCHEME : 0);
                i.addCategory(Intent.CATEGORY_BROWSABLE); i.setComponent(null); i.setSelector(null);
                i.setFlags(0); if (what.startsWith("intent:") == false) i.setAction(Intent.ACTION_VIEW);
            }
            startActivity(i);
        } catch (Exception e) { Toast.makeText(this, what, Toast.LENGTH_SHORT).show(); }
    }
}
