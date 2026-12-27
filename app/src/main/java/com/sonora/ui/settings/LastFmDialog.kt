package com.sonora.ui.settings

import android.content.Intent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import com.sonora.data.lastfm.LastFm
import com.sonora.ui.components.FloatingDialog
import com.sonora.ui.components.SheetButton
import com.sonora.ui.theme.Text
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch

/**
 * Connects Last.fm using browser approval (`auth.getToken` + `auth.getSession`),
 * matching the desktop app. Sonora never asks for or stores a Last.fm password.
 */
@Composable
fun LastFmDialog(onDismiss: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var pending by remember { mutableStateOf<LastFm.AuthChallenge?>(null) }
    var busy by remember { mutableStateOf(false) }
    var checking by remember { mutableStateOf(false) }
    var status by remember { mutableStateOf<String?>(null) }
    var error by remember { mutableStateOf<String?>(null) }

    fun openBrowser(url: String) {
        val opened = runCatching {
            context.startActivity(Intent(Intent.ACTION_VIEW, url.toUri()))
        }.isSuccess
        if (!opened) {
            error = "Couldn't open your browser. Open Last.fm manually to approve access."
        }
    }

    LaunchedEffect(pending?.token) {
        val active = pending ?: return@LaunchedEffect
        repeat(48) {
            delay(2500)
            val result = LastFm.finishAuth(active.token)
            ensureActive()
            if (result.isSuccess) {
                pending = null
                onDismiss()
                return@LaunchedEffect
            }
            val msg = result.exceptionOrNull()?.message
            if (!LastFm.isWaitingForApproval(msg)) {
                pending = null
                status = null
                error = msg ?: "Couldn't connect Last.fm"
                return@LaunchedEffect
            }
        }
        status = "Approval timed out. Tap Open browser again or I allowed access."
    }

    FloatingDialog(
        onDismissRequest = onDismiss,
        title = { Text("Connect Last.fm") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    when {
                        !LastFm.canSignIn ->
                            "Last.fm sign-in isn't available in this build yet. Existing connected accounts can keep scrobbling."
                        pending != null ->
                            "Approve Sonora in your browser on Last.fm, then return here. This dialog connects automatically."
                        else ->
                            "Sign in through Last.fm in your browser to scrobble your music. Sonora never asks for your password."
                    },
                    style = MaterialTheme.typography.bodyMedium,
                )
                status?.let {
                    Text(it, style = MaterialTheme.typography.bodySmall)
                }
                pending?.let { active ->
                    SheetButton("Open browser again", onClick = { openBrowser(active.authUrl) })
                }
                error?.let {
                    Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
                }
            }
        },
        confirmButton = {
            val active = pending
            if (active == null) {
                SheetButton(
                    text = "Continue with Last.fm",
                    loading = busy,
                    enabled = !busy && LastFm.canSignIn,
                    onClick = {
                        busy = true
                        error = null
                        status = null
                        scope.launch {
                            LastFm.startAuth()
                                .onSuccess { challenge ->
                                    pending = challenge
                                    status = "Waiting for approval in your browser..."
                                    openBrowser(challenge.authUrl)
                                }
                                .onFailure { error = it.message ?: "Couldn't start Last.fm sign-in" }
                            busy = false
                        }
                    },
                )
            } else {
                SheetButton(
                    text = "I allowed access",
                    loading = checking,
                    enabled = !checking,
                    onClick = {
                        checking = true
                        error = null
                        scope.launch {
                            LastFm.finishAuth(active.token)
                                .onSuccess {
                                    pending = null
                                    onDismiss()
                                }
                                .onFailure { err ->
                                    if (LastFm.isWaitingForApproval(err.message)) {
                                        status = LastFm.WAITING_APPROVAL_MSG
                                    } else {
                                        pending = null
                                        status = null
                                        error = err.message ?: "Couldn't connect Last.fm"
                                    }
                                }
                            checking = false
                        }
                    },
                )
            }
        },
        dismissButton = { SheetButton("Cancel", onClick = onDismiss, closes = true) },
    )
}
