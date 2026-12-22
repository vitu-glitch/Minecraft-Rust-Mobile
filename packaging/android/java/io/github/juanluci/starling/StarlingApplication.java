package io.github.juanluci.starling;

import android.app.ActivityManager;
import android.app.Application;
import android.os.Build;
import android.os.Process;

import net.kdt.pojavlaunch.PojavApplication;

import java.util.List;

/**
 * Keeps Pojav's Java-launcher initialization out of Starling's own processes.
 *
 * The Java engine is initialized only when one of its own launcher/game
 * processes starts. The Starling home screen and Rust game therefore do not
 * unpack Java components, initialize Java preferences, or allocate Pojav
 * launcher services during normal startup.
 */
public final class StarlingApplication extends PojavApplication {
    @Override
    public void onCreate() {
        if (isStarlingProcess()) {
            return;
        }
        super.onCreate();
    }

    private boolean isStarlingProcess() {
        String processName = null;
        if (Build.VERSION.SDK_INT >= 28) {
            processName = Application.getProcessName();
        } else {
            ActivityManager manager =
                    (ActivityManager) getSystemService(ACTIVITY_SERVICE);
            if (manager != null) {
                List<ActivityManager.RunningAppProcessInfo> processes =
                        manager.getRunningAppProcesses();
                if (processes != null) {
                    for (ActivityManager.RunningAppProcessInfo process : processes) {
                        if (process.pid == Process.myPid()) {
                            processName = process.processName;
                            break;
                        }
                    }
                }
            }
        }
        return processName != null
                && processName.startsWith(getPackageName() + ":starling");
    }
}
