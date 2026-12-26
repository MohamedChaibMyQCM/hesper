import android.content.ClipData;
import android.content.ClipDescription;
import android.os.IBinder;
import android.os.PersistableBundle;
import android.util.Base64;

import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

/**
 * Reads or sets the clipboard of a phone from adb, for tests. See README.md.
 *
 * get | set <base64 of UTF-8> | secret <base64 of UTF-8>
 */
public class PhoneClipboard {
    private static Object clipboard;

    public static void main(String[] args) throws Exception {
        IBinder binder = (IBinder) Class.forName("android.os.ServiceManager")
                .getMethod("getService", String.class).invoke(null, "clipboard");
        clipboard = Class.forName("android.content.IClipboard$Stub")
                .getMethod("asInterface", IBinder.class).invoke(null, binder);
        if (args[0].equals("get")) {
            ClipData clip = (ClipData) call("getPrimaryClip", null);
            String text = clip == null ? "" : String.valueOf(clip.getItemAt(0).getText());
            System.out.println(Base64.encodeToString(text.getBytes("UTF-8"), Base64.NO_WRAP));
            return;
        }
        ClipData clip = ClipData.newPlainText("test", new String(Base64.decode(args[1], 0), "UTF-8"));
        if (args[0].equals("secret")) {
            PersistableBundle extras = new PersistableBundle();
            extras.putBoolean("android.content.extra.IS_SENSITIVE", true);
            ClipDescription description = clip.getDescription();
            description.setExtras(extras);
        }
        call("setPrimaryClip", clip);
    }

    /** The arguments differ between Android versions: package, attribution, user, device. */
    private static Object call(String name, ClipData clip) throws Exception {
        for (Method method : clipboard.getClass().getMethods()) {
            if (!method.getName().equals(name)) {
                continue;
            }
            Class<?>[] types = method.getParameterTypes();
            Object[] values = new Object[types.length];
            boolean named = false;
            for (int i = 0; i < types.length; i++) {
                if (types[i] == ClipData.class) {
                    values[i] = clip;
                } else if (types[i] == String.class) {
                    values[i] = named ? null : "com.android.shell";
                    named = true;
                } else {
                    values[i] = 0;
                }
            }
            try {
                return method.invoke(clipboard, values);
            } catch (InvocationTargetException e) {
                throw new RuntimeException(e.getCause());
            }
        }
        throw new NoSuchMethodException(name);
    }
}
