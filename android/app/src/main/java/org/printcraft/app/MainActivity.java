package org.printcraft.app;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.res.Configuration;
import android.database.Cursor;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.ParcelFileDescriptor;
import android.print.PageRange;
import android.print.PrintAttributes;
import android.print.PrintDocumentAdapter;
import android.print.PrintDocumentInfo;
import android.print.PrintManager;
import android.provider.OpenableColumns;
import android.util.Base64;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.webkit.JavascriptInterface;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import android.widget.Toast;

import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * PrintCraft's browser version, packed inside the app, in a window of its
 * own. This class serves it its files and does what a web page can't: saving
 * where the person chooses, printing, opening files from other apps, and the
 * Back button. The page's side of it is in web/index.html (PrintCraftApp).
 */
public class MainActivity extends Activity {
    /** An address of the app's own; nothing is asked of the internet for it. */
    private static final String HOST = "appassets.androidplatform.net";
    private static final String HOME = "https://" + HOST + "/index.html";
    private static final int CHOOSE = 1, SAVE = 2;

    private FrameLayout frame;
    private WebView web;
    private ValueCallback<Uri[]> choosing;
    /** The file chosen last, if it can be saved over. */
    private volatile String chosen = "";
    /** What's being handed over by the page, and what waits for a place. */
    private File incoming, saving;
    private OutputStream writing;
    /** Files from other apps, until the page has fetched them. */
    private final Map<String, Uri> inbox = new HashMap<>();
    private int received;
    private boolean ready;
    private final List<String> waiting = new ArrayList<>();

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        frame = new FrameLayout(this);
        setContentView(frame);
        // Keep clear of the status bar, camera cutouts and the keyboard.
        frame.setOnApplyWindowInsetsListener((v, all) -> {
            if (Build.VERSION.SDK_INT >= 30) {
                Insets in = all.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                v.setPadding(in.left, in.top, in.right, in.bottom);
                return WindowInsets.CONSUMED;
            }
            v.setPadding(all.getSystemWindowInsetLeft(), all.getSystemWindowInsetTop(), all.getSystemWindowInsetRight(), all.getSystemWindowInsetBottom());
            return all.consumeSystemWindowInsets();
        });
        colors();
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(0, this::back);
        }
        start();
        if (state == null) take(getIntent());
    }

    private void start() {
        ready = false;
        web = new WebView(this);
        web.setBackgroundColor(getColor(R.color.back));
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setTextZoom(100);
        web.addJavascriptInterface(new Bridge(), "PrintCraftApp");
        web.setWebViewClient(new Pages());
        web.setWebChromeClient(new Chooser());
        frame.addView(web, new FrameLayout.LayoutParams(-1, -1));
        // Android opens the keyboard only for the view that has its focus.
        web.requestFocus();
        web.loadUrl(HOME);
    }

    /** The bars around the app match its background, light or dark. */
    private void colors() {
        boolean dark = (getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
        int back = getColor(R.color.back);
        frame.setBackgroundColor(back);
        getWindow().setStatusBarColor(back);
        getWindow().setNavigationBarColor(back);
        if (Build.VERSION.SDK_INT >= 30) {
            int light = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
            getWindow().getInsetsController().setSystemBarsAppearance(dark ? 0 : light, light);
        } else {
            frame.setSystemUiVisibility(dark ? 0 : View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);
        }
    }

    @Override
    public void onConfigurationChanged(Configuration c) {
        super.onConfigurationChanged(c);
        colors();
    }

    @Override
    protected void onPause() {
        super.onPause();
        // The page writes its safety copies when it's told it's hidden.
        web.onPause();
    }

    @Override
    protected void onResume() {
        super.onResume();
        web.onResume();
        web.requestFocus();
    }

    /** Back closes what's open in PrintCraft; with nothing open, it leaves
     * the app running behind the others. */
    private void back() {
        web.evaluateJavascript("!!(window.pcBack && window.pcBack())", closed -> {
            if (!"true".equals(closed)) moveTaskToBack(true);
        });
    }

    @Override
    public void onBackPressed() {
        back();
    }

    // Files from other apps

    @Override
    protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        take(i);
    }

    private void take(Intent i) {
        if (i == null || i.getAction() == null) return;
        List<Uri> files = new ArrayList<>();
        if (Intent.ACTION_VIEW.equals(i.getAction()) && i.getData() != null) {
            files.add(i.getData());
        } else if (Intent.ACTION_SEND.equals(i.getAction())) {
            Uri u = i.getParcelableExtra(Intent.EXTRA_STREAM);
            if (u != null) files.add(u);
        } else if (Intent.ACTION_SEND_MULTIPLE.equals(i.getAction())) {
            ArrayList<Uri> all = i.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
            if (all != null) files.addAll(all);
        }
        for (Uri u : files) {
            // only what another app hands over, never this app's own files
            if (u == null || !"content".equals(u.getScheme())) continue;
            String key = String.valueOf(++received);
            inbox.put(key, u);
            String js = "pcArrived('/inbox/" + key + "'," + quote(nameOf(u)) + "," + quote(keep(u) ? u.toString() : "") + ")";
            if (ready) web.evaluateJavascript(js, null); else waiting.add(js);
        }
    }

    private static String quote(String s) {
        return org.json.JSONObject.quote(s);
    }

    /** Ask to keep using a file later, too. Can it be saved over? */
    private boolean keep(Uri u) {
        int both = Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION;
        try {
            getContentResolver().takePersistableUriPermission(u, both);
        } catch (SecurityException e) {
            // only until the app closes, then
        }
        return checkUriPermission(u, android.os.Process.myPid(), android.os.Process.myUid(), Intent.FLAG_GRANT_WRITE_URI_PERMISSION) == android.content.pm.PackageManager.PERMISSION_GRANTED;
    }

    private String nameOf(Uri u) {
        String name = null;
        try (Cursor c = getContentResolver().query(u, new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst()) name = c.getString(0);
        } catch (RuntimeException e) {
            // some apps don't say
        }
        return name == null ? "Shared picture" : name;
    }

    /** Serves the page its files, and sends other addresses to the browser. */
    private class Pages extends WebViewClient {
        @Override
        public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r) {
            Uri u = r.getUrl();
            if (!HOST.equals(u.getHost())) return null;
            String path = u.getPath() == null ? "" : u.getPath();
            try {
                if (path.startsWith("/inbox/")) {
                    Uri from = inbox.get(path.substring(7));
                    if (from != null) return found("application/octet-stream", getContentResolver().openInputStream(from));
                } else {
                    return found(type(path), getAssets().open("www" + path));
                }
            } catch (IOException | RuntimeException e) {
                // not there
            }
            return new WebResourceResponse("text/plain", null, 404, "Not Found", new HashMap<>(), new ByteArrayInputStream(new byte[0]));
        }

        private WebResourceResponse found(String type, InputStream in) {
            Map<String, String> h = new HashMap<>();
            h.put("Cache-Control", "no-store");
            return new WebResourceResponse(type, type.startsWith("text/") ? "utf-8" : null, 200, "OK", h, in);
        }

        private String type(String path) {
            if (path.endsWith(".html")) return "text/html";
            if (path.endsWith(".js")) return "text/javascript";
            if (path.endsWith(".wasm")) return "application/wasm";
            if (path.endsWith(".png")) return "image/png";
            if (path.endsWith(".webmanifest")) return "application/manifest+json";
            return "application/octet-stream";
        }

        @Override
        public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) {
            if (HOST.equals(r.getUrl().getHost())) return false;
            browse(r.getUrl());
            return true;
        }

        /** The page's process ended (low memory, usually): start it again.
         * Its safety copies are offered back. */
        @Override
        public boolean onRenderProcessGone(WebView v, RenderProcessGoneDetail d) {
            frame.removeView(v);
            v.destroy();
            start();
            return true;
        }
    }

    private void browse(Uri u) {
        if (!"https".equals(u.getScheme())) return;
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, u).addCategory(Intent.CATEGORY_BROWSABLE));
        } catch (ActivityNotFoundException e) {
            say("There's no web browser to open this.");
        }
    }

    private void say(String words) {
        Toast.makeText(this, words, Toast.LENGTH_LONG).show();
    }

    /** Choosing a file to open. */
    private class Chooser extends WebChromeClient {
        @Override
        public boolean onShowFileChooser(WebView v, ValueCallback<Uri[]> done, FileChooserParams p) {
            if (choosing != null) choosing.onReceiveValue(null);
            choosing = done;
            boolean pictures = false;
            for (String t : p.getAcceptTypes()) pictures |= t.contains("png") || t.startsWith("image/");
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType(pictures ? "image/*" : "*/*");
            try {
                startActivityForResult(i, CHOOSE);
            } catch (ActivityNotFoundException e) {
                choosing = null;
                return false;
            }
            return true;
        }
    }

    @Override
    protected void onActivityResult(int what, int result, Intent data) {
        Uri u = result == RESULT_OK && data != null ? data.getData() : null;
        if (what == CHOOSE && choosing != null) {
            chosen = u != null && keep(u) ? u.toString() : "";
            choosing.onReceiveValue(u == null ? null : new Uri[]{u});
            choosing = null;
        } else if (what == SAVE && saving != null) {
            File from = saving;
            saving = null;
            if (u == null) {
                from.delete();
                saved("canceled", null);
                return;
            }
            keep(u);
            write(from, u);
        }
    }

    private void write(File from, Uri to) {
        new Thread(() -> {
            boolean ok = false;
            try (InputStream in = new FileInputStream(from); OutputStream out = getContentResolver().openOutputStream(to, "wt")) {
                copy(in, out);
                ok = true;
            } catch (IOException | RuntimeException e) {
                // said below
            }
            from.delete();
            String how = ok ? "saved" : "failed";
            runOnUiThread(() -> saved(how, to));
        }).start();
    }

    /** Tell the page how saving went, and where. */
    private void saved(String how, Uri where) {
        String at = where == null ? "" : where.toString(), name = where == null ? "" : nameOf(where);
        web.evaluateJavascript("window.pcSaved && pcSaved('" + how + "'," + quote(at) + "," + quote(name) + ")", null);
    }

    private static void copy(InputStream in, OutputStream out) throws IOException {
        byte[] b = new byte[65536];
        for (int n; (n = in.read(b)) > 0; ) out.write(b, 0, n);
    }

    /** What the page can ask for (window.PrintCraftApp). */
    private class Bridge {
        /** The page is up: hand over files that came before it was. */
        @JavascriptInterface
        public void ready() {
            runOnUiThread(() -> {
                ready = true;
                for (String js : waiting) web.evaluateJavascript(js, null);
                waiting.clear();
            });
        }

        // A file comes over in pieces: begin, add..., then save or print.
        @JavascriptInterface
        public synchronized boolean begin() {
            try {
                if (writing != null) writing.close();
                incoming = File.createTempFile("out", null, getCacheDir());
                writing = new FileOutputStream(incoming);
                return true;
            } catch (IOException e) {
                return false;
            }
        }

        @JavascriptInterface
        public synchronized boolean add(String piece) {
            try {
                writing.write(Base64.decode(piece, Base64.DEFAULT));
                return true;
            } catch (IOException | RuntimeException e) {
                return false;
            }
        }

        private File finish() {
            try {
                writing.close();
            } catch (IOException | RuntimeException e) {
                return null;
            }
            writing = null;
            return incoming;
        }

        @JavascriptInterface
        public synchronized void save(String name, String type) {
            File f = finish();
            if (f == null) return;
            runOnUiThread(() -> {
                if (saving != null) saving.delete();
                saving = f;
                Intent i = new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType(type).putExtra(Intent.EXTRA_TITLE, name);
                try {
                    startActivityForResult(i, SAVE);
                } catch (ActivityNotFoundException e) {
                    saving = null;
                    saved("failed", null);
                }
            });
        }

        /** Save over a file chosen before. */
        @JavascriptInterface
        public synchronized void saveTo(String where) {
            File f = finish();
            if (f != null) write(f, Uri.parse(where));
        }

        @JavascriptInterface
        public String chosen() {
            return chosen;
        }

        @JavascriptInterface
        public synchronized void print(String name, boolean wide) {
            File f = finish();
            if (f == null) return;
            runOnUiThread(() -> {
                PrintAttributes.MediaSize paper = PrintAttributes.MediaSize.NA_LETTER;
                PrintAttributes a = new PrintAttributes.Builder().setMediaSize(wide ? paper.asLandscape() : paper).build();
                getSystemService(PrintManager.class).print(name, new Pdf(name, f), a);
            });
        }

        @JavascriptInterface
        public void cantRead() {
            runOnUiThread(() -> say("PrintCraft couldn't read that file. Try saving it on this device first."));
        }

        @JavascriptInterface
        public void open(String url) {
            runOnUiThread(() -> browse(Uri.parse(url)));
        }
    }

    /** Hands a finished PDF to Android's print window. */
    private static class Pdf extends PrintDocumentAdapter {
        private final String name;
        private final File file;

        Pdf(String name, File file) {
            this.name = name;
            this.file = file;
        }

        @Override
        public void onLayout(PrintAttributes was, PrintAttributes now, CancellationSignal stop, LayoutResultCallback done, Bundle extra) {
            if (stop.isCanceled()) done.onLayoutCancelled();
            else done.onLayoutFinished(new PrintDocumentInfo.Builder(name).setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).build(), !now.equals(was));
        }

        @Override
        public void onWrite(PageRange[] pages, ParcelFileDescriptor to, CancellationSignal stop, WriteResultCallback done) {
            try (InputStream in = new FileInputStream(file); OutputStream out = new FileOutputStream(to.getFileDescriptor())) {
                copy(in, out);
                done.onWriteFinished(new PageRange[]{PageRange.ALL_PAGES});
            } catch (IOException e) {
                done.onWriteFailed(null);
            }
        }

        @Override
        public void onFinish() {
            file.delete();
        }
    }
}
