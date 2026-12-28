package pawko.nshprobe;

import android.app.Instrumentation;
import android.content.Intent;
import android.os.Bundle;
import com.longbridge.nsh.NshPackage;
import com.longbridge.nsh.NshTrust;
import com.longbridge.nsh.NshView;
import java.io.File;
import java.io.FileOutputStream;
import java.nio.file.Files;
import java.util.concurrent.atomic.AtomicReference;

public final class Probe extends Instrumentation {
    private static void describe(android.view.View view, StringBuilder text) {
        if (view instanceof android.widget.TextView) text.append('[').append(((android.widget.TextView) view).getText()).append(']');
        if (view instanceof android.view.ViewGroup) {
            android.view.ViewGroup group = (android.view.ViewGroup) view;
            for (int i = 0; i < group.getChildCount(); i++) describe(group.getChildAt(i), text);
        }
    }
    private static void accessibility(android.view.accessibility.AccessibilityNodeInfo node, StringBuilder out) {
        if (node == null) return;
        if (node.getText() != null) out.append('[').append(node.getText()).append(']');
        if (node.getContentDescription() != null) out.append('{').append(node.getContentDescription()).append('}');
        for (int i = 0; i < node.getChildCount(); i++) accessibility(node.getChild(i), out);
    }
    private static android.view.accessibility.AccessibilityNodeInfo findText(android.view.accessibility.AccessibilityNodeInfo node, String value) {
        if (node == null) return null;
        if (value.contentEquals(node.getText() == null ? "" : node.getText())) return node;
        for (int i = 0; i < node.getChildCount(); i++) {
            android.view.accessibility.AccessibilityNodeInfo found = findText(node.getChild(i), value);
            if (found != null) return found;
        }
        return null;
    }
    @Override public void onCreate(Bundle args) {
        super.onCreate(args);
        start();
    }
    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            pawko.BridgeProbe.run();
            result.putString("rust_jni", "default-deny stale-revision revoke identity-switch close guarded-adapter PASS");
            runOnMainSync(() -> {
                NshView view = new NshView(getTargetContext());
                try {
                    if (view.setGrantedCapabilities("not json")) throw new AssertionError("invalid permissions accepted");
                    if (!view.setGrantedCapabilities("{}")) throw new AssertionError("empty permissions rejected");
                    view.setLimits(16, 512, 1000, 100, 1000);
                } finally { view.destroy(); }
            });
            File file = new File(getTargetContext().getCacheDir(), "invalid.nshpkg");
            try (FileOutputStream out = new FileOutputStream(file)) { out.write(new byte[] {1, 2, 3}); }
            try (NshTrust trust = new NshTrust(new File(getTargetContext().getFilesDir(), "trust"))) {
                if (trust.addRoot("invalid")) throw new AssertionError("invalid root accepted");
                try (NshPackage ignored = trust.openPackage(file)) { throw new AssertionError("invalid package accepted"); }
                catch (NshPackage.RefusedException expected) { result.putString("refusal", expected.getMessage()); }
            } finally { file.delete(); }
            File valid = new File(getTargetContext().getCacheDir(), "valid.nshpkg");
            try (java.io.InputStream in = getTargetContext().getAssets().open("sample.nshpkg")) {
                Files.copy(in, valid.toPath(), java.nio.file.StandardCopyOption.REPLACE_EXISTING);
            }
            String root;
            try (java.io.InputStream in = getTargetContext().getAssets().open("root.pub")) {
                root = new String(in.readAllBytes(), java.nio.charset.StandardCharsets.UTF_8);
            }
            AtomicReference<String> error = new AtomicReference<>();
            try (NshTrust trust = new NshTrust(new File(getTargetContext().getFilesDir(), "valid-trust"))) {
                if (!trust.addRoot(root)) throw new AssertionError("test root rejected");
                byte[] altered = Files.readAllBytes(valid.toPath());
                altered[altered.length - 1] ^= 1;
                File tampered = new File(getTargetContext().getCacheDir(), "tampered.nshpkg");
                Files.write(tampered.toPath(), altered);
                try {
                    try (NshPackage ignored = trust.openPackage(tampered)) { throw new AssertionError("tampered package accepted"); }
                    catch (NshPackage.RefusedException expected) { result.putString("tamper_refusal", expected.getMessage()); }
                } finally { tampered.delete(); }
                NshPackage pkg = trust.openPackage(valid);
                if (!"com.example.pawkotest".equals(pkg.appId)) throw new AssertionError("wrong package");
                ProbeActivity activity = (ProbeActivity) startActivitySync(new Intent(getTargetContext(), ProbeActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                AtomicReference<NshView> loaded = new AtomicReference<>();
                runOnMainSync(() -> {
                    NshView view = new NshView(activity);
                    loaded.set(view);
                    view.setErrorListener(error::set);
                    if (!view.setGrantedCapabilities("{}")) throw new AssertionError("empty permissions rejected");
                    view.setLimits(16, 512, 1000, 100, 1000);
                    activity.setContentView(view);
                    view.runPackage(pkg);
                });
                Thread.sleep(1500);
                waitForIdleSync();
                android.view.accessibility.AccessibilityNodeInfo tap = null;
                for (int i = 0; i < 40 && tap == null; i++) {
                    tap = findText(getUiAutomation().getRootInActiveWindow(), "Tap");
                    if (tap == null) Thread.sleep(250);
                }
                if (tap == null) throw new AssertionError("no first frame with Tap");
                StringBuilder before = new StringBuilder();
                accessibility(getUiAutomation().getRootInActiveWindow(), before);
                if (!before.toString().contains("[0]")) throw new AssertionError("counter did not start at zero: " + before);
                android.graphics.Rect bounds = new android.graphics.Rect();
                tap.getBoundsInScreen(bounds);
                long now = android.os.SystemClock.uptimeMillis();
                sendPointerSync(android.view.MotionEvent.obtain(now, now, android.view.MotionEvent.ACTION_DOWN, bounds.centerX(), bounds.centerY(), 0));
                sendPointerSync(android.view.MotionEvent.obtain(now, now + 50, android.view.MotionEvent.ACTION_UP, bounds.centerX(), bounds.centerY(), 0));
                StringBuilder after = new StringBuilder();
                for (int i = 0; i < 20; i++) {
                    after.setLength(0);
                    accessibility(getUiAutomation().getRootInActiveWindow(), after);
                    if (after.toString().contains("[1]")) break;
                    Thread.sleep(250);
                }
                result.putString("accessibility_before", before.toString());
                result.putString("accessibility_after", after.toString());
                if (!after.toString().contains("[1]")) throw new AssertionError("counter did not increment");
                runOnMainSync(() -> {
                    result.putInt("view_children", loaded.get().getChildCount());
                    StringBuilder tree = new StringBuilder();
                    describe(loaded.get(), tree);
                    result.putString("view_text", tree.toString());
                    loaded.get().destroy();
                    if (loaded.get().send("probe", null)) throw new AssertionError("destroyed view accepted send");
                    result.putString("destroyed_view_send", "rejected");
                    activity.finish();
                });
                if (error.get() != null) throw new AssertionError("load error: " + error.get());
            } finally { valid.delete(); }
            ProbeActivity albumActivity = (ProbeActivity) startActivitySync(new Intent(getTargetContext(), ProbeActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            AtomicReference<NshView> albumView = new AtomicReference<>();
            AtomicReference<String> albumError = new AtomicReference<>();
            runOnMainSync(() -> {
                NshView view = new NshView(albumActivity);
                albumView.set(view);
                view.setErrorListener(albumError::set);
                if (!view.setGrantedCapabilities("{}")) throw new AssertionError("album permissions rejected");
                view.setLimits(16, 512, 1000, 100, 1000);
                view.handle("album.snapshot", (data, reply) -> reply.resolve(null));
                albumActivity.setContentView(view);
                if (!view.loadAssetBundle("album")) throw new AssertionError("album bundle load failed");
            });
            android.view.accessibility.AccessibilityNodeInfo albumTitle = null;
            for (int i = 0; i < 40 && albumTitle == null; i++) {
                albumTitle = findText(getUiAutomation().getRootInActiveWindow(), "旅行相册");
                if (albumTitle == null) Thread.sleep(250);
            }
            if (albumTitle == null) throw new AssertionError("shared album page has no first frame: " + albumError.get());
            result.putString("shared_album", "first frame PASS; test snapshot null; no executor");
            runOnMainSync(() -> { albumView.get().destroy(); albumActivity.finish(); });
            if (albumError.get() != null) throw new AssertionError("shared album error: " + albumError.get());
            result.putString("result", "NSH_PROBE_PASS");
        } catch (Throwable error) {
            result.putString("result", "NSH_PROBE_FAIL " + error);
        }
        finish(0, result);
    }
}
