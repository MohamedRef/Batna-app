package app.batna

// adapted from kabar-app: android/src/main/kotlin/app/kabar/KabarFront.kt (PR #776)

import android.app.Activity
import android.app.ActivityManager
import android.content.Intent

/**
 * Brings the running Batna to the front from one of its invisible helper
 * activities ("Back to Batna" after Google sign-in, Share to Batna, a tap on
 * the update notice).
 *
 * Starting the launcher intent is not enough. When the running Batna was
 * opened by the package installer (its "Open" button after a manual
 * install), its task does not match the launcher intent, so Android put a
 * second Batna screen on top of the first in the same process. Rust and its
 * WebView run once per process, so that second screen crashes the app
 * (seen in Kabar v2026.11.25 on 2026-11-29, signing in from Welcome right
 * after a fresh install; Batna has the same helpers). The task that already
 * holds Batna's screen moves to the front instead; the launcher intent is
 * only the fallback when there is none.
 * MainActivity is also `singleTop` (crates/app/AndroidManifest.xml).
 */
object BatnaFront {
    /** dx's activity that hosts the Rust app and its WebView. */
    const val MAIN = "dev.dioxus.main.MainActivity"

    @JvmStatic
    fun bring(activity: Activity) = bring(activity, SystemTasks(activity))

    internal fun bring(activity: Activity, tasks: BatnaTasks) {
        if (tasks.moveMainToFront()) return
        val launch = activity.packageManager.getLaunchIntentForPackage(activity.packageName) ?: return
        launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED)
        activity.startActivity(launch)
    }
}

/** This app's tasks, injectable for the JVM harness (android/renderer-tests). */
internal fun interface BatnaTasks {
    /** Moves the task holding [BatnaFront.MAIN] to the front; false when there is none. */
    fun moveMainToFront(): Boolean
}

private class SystemTasks(private val activity: Activity) : BatnaTasks {
    override fun moveMainToFront(): Boolean {
        val am = activity.getSystemService(ActivityManager::class.java) ?: return false
        return try {
            val task = am.appTasks.firstOrNull { t ->
                val info = t.taskInfo
                info.baseActivity?.className == BatnaFront.MAIN || info.topActivity?.className == BatnaFront.MAIN
            } ?: return false
            task.moveToFront()
            true
        } catch (e: Exception) {
            // A task that just ended: start Batna the usual way.
            false
        }
    }
}
