package app.batna

import android.app.Activity
import android.app.ActivityManager
import android.content.ComponentName
import android.content.Intent
import org.junit.jupiter.api.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * "Back to Batna" after Google sign-in must never start a second Batna
 * screen: one in the same process crashed Kabar (v2026.11.25, Welcome
 * sign-in right after the package installer opened Batna).
 */
class BatnaFrontTest {
    private fun task(base: String?, top: String? = base, gone: Boolean = false) = ActivityManager.AppTask(
        ActivityManager.RecentTaskInfo(base?.let { ComponentName("app.batna", it) }, top?.let { ComponentName("app.batna", it) }),
        gone,
    )

    private fun helper(vararg tasks: ActivityManager.AppTask): Activity {
        val activity = Activity()
        activity.setService(ActivityManager::class.java, ActivityManager().apply { appTasks = tasks.toList() })
        return activity
    }

    @Test
    fun the_running_batna_comes_to_the_front_without_a_second_screen() {
        val own = task("app.batna.SignInReturnActivity")
        val batna = task(BatnaFront.MAIN)
        val activity = helper(own, batna)

        BatnaFront.bring(activity)

        assertTrue(batna.movedToFront)
        assertEquals(false, own.movedToFront)
        assertEquals(emptyList(), activity.startedActivities, "no launcher intent: it can add a second MainActivity")
    }

    @Test
    fun a_batna_screen_under_a_picker_is_still_found() {
        val batna = task(base = "app.batna.ImagePickActivity", top = BatnaFront.MAIN)
        val activity = helper(batna)

        BatnaFront.bring(activity)

        assertTrue(batna.movedToFront)
        assertEquals(emptyList(), activity.startedActivities)
    }

    @Test
    fun with_batna_not_running_it_starts_the_way_the_launcher_does() {
        val activity = helper(task("app.batna.SignInReturnActivity"))

        BatnaFront.bring(activity)

        val started = activity.startedActivities.single()
        assertEquals(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED, started.flags)
    }

    @Test
    fun a_task_that_just_ended_falls_back_to_starting_batna() {
        val activity = helper(task(BatnaFront.MAIN, gone = true))

        BatnaFront.bring(activity)

        assertEquals(1, activity.startedActivities.size)
    }

    @Test
    fun without_the_task_service_it_still_starts_batna() {
        val activity = Activity()

        BatnaFront.bring(activity) { false }

        assertEquals(1, activity.startedActivities.size)
    }
}
