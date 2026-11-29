package app.batna

import android.app.Activity
import android.os.Bundle

/**
 * "ارجع لباطنة" on the Google sign-in page in Chrome (app.batna://signed-in).
 * Invisible: it brings the running Batna to the front and finishes. Android
 * keeps a backgrounded app off the network, so the sign-in Google just
 * approved finishes once Batna is back in front (crates/app/src/cloud/engine.rs).
 * The link carries nothing: the code already reached the app's loopback listener.
 */
class SignInReturnActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Never a second Batna screen: see BatnaFront.
        BatnaFront.bring(this)
        finish()
    }
}
