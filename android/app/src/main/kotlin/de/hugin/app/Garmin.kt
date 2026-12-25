package de.hugin.app

import android.content.Context
import androidx.core.content.edit
import de.hugin.bridge.BridgeException
import de.hugin.bridge.GarminClient
import de.hugin.bridge.GarminToken
import de.hugin.bridge.Hugin
import de.hugin.bridge.SyncTrigger
import java.time.LocalDate
import java.time.LocalDateTime
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

private const val KEY = "garmin.key"
private const val EXPIRES_ON = "garmin.expires_on"
private const val TOKEN = "garmin.token"
private const val IS_IN_CONNECT = "is_in_connect"

data class GarminState(
    /** Null without a key. */
    val expiresOn: LocalDate?,
    val isSyncing: Boolean = false,
    /** Why the last sync failed, if not for a reason the core notes. */
    val syncError: BridgeException? = null,
    /** Whether the phone could not decrypt what is stored. The next sync tries again. */
    val isKeyUnreadable: Boolean = false,
    val newKey: NewKey? = null,
)

/**
 * Keeps the Garmin key and token on this phone and hands them to the core for each request. Lives
 * as long as the app, so that a sync goes on when its screen is left.
 */
class Garmin(private val context: Context, private val core: Core) {
    private val scope = MainScope()
    private val secrets = Secrets(context)
    private val stored by lazy { context.getSharedPreferences("garmin", Context.MODE_PRIVATE) }

    private val _state = MutableStateFlow<GarminState?>(null)
    /** Null until it is read. */
    val state: StateFlow<GarminState?> = _state

    /** Held by what asks Garmin, for only one may, and by [load] before the first of them. */
    private val asking = Mutex()
    private var syncing: Job? = null
    private var checking: Job? = null

    /**
     * What asked for a sync while one runs, which may not be due or may have lost its network. It
     * follows that one.
     */
    private var waiting: SyncTrigger? = null
    private var isAppVisible = false

    init {
        scope.launch { asking.withLock { load() } }
        // The interval changes in the settings and with an import.
        scope.launch { core.changes.collect { schedule() } }
    }

    private suspend fun load() {
        var isUnreadable = false
        val expiresOn =
            try {
                secrets.read(EXPIRES_ON)?.let(LocalDate::parse)
            } catch (_: SecretUnreadable) {
                isUnreadable = true
                null
            }
        // Read again it keeps the rest, such as why a new key was refused.
        val before = _state.value ?: GarminState(expiresOn = null)
        _state.value = before.copy(expiresOn = expiresOn, isKeyUnreadable = isUnreadable)
        schedule()
    }

    fun onAppShown() {
        isAppVisible = true
        // At once, so that nothing gets between the reading and the removing.
        val isBack = stored.getBoolean(IS_IN_CONNECT, false)
        if (isBack) stored.edit { remove(IS_IN_CONNECT) }
        sync(if (isBack) SyncTrigger.BACK_FROM_CONNECT else SyncTrigger.APP_OPENED)
    }

    /** Stored, for Android may end the app while the user is in Garmin Connect. */
    fun onConnectOpened() = stored.edit { putBoolean(IS_IN_CONNECT, true) }

    fun onAppHidden() {
        isAppVisible = false
    }

    /** Android ends the time in the background. What the user may be watching goes on. */
    fun stopInBackground() {
        if (!isAppVisible) syncing?.cancel()
    }

    /** Syncs unless the core finds it too early, then goes on with the import of the history. */
    fun sync(trigger: SyncTrigger): Job {
        syncing
            ?.takeIf { it.isActive }
            ?.let {
                // The one that asks more often wins.
                if (trigger != SyncTrigger.BACKGROUND) {
                    waiting = minOf(trigger, waiting ?: trigger)
                }
                return it
            }
        waiting = null
        return scope.launch { asking.withLock { syncAll(trigger) } }.also { syncing = it }
    }

    private suspend fun syncAll(trigger: SyncTrigger) {
        if (_state.value?.isKeyUnreadable == true) load()
        if (_state.value?.expiresOn == null) return
        change { it.copy(isSyncing = true, syncError = null) }
        try {
            var next: SyncTrigger? = trigger
            while (next != null) {
                syncAndImport(next)
                next = waiting
                waiting = null
            }
        } finally {
            change { it.copy(isSyncing = false) }
        }
    }

    private suspend fun syncAndImport(trigger: SyncTrigger) {
        try {
            val key = secrets.read(KEY) ?: return
            ask(key) { hugin, client -> hugin.syncGarmin(client, trigger, LocalDateTime.now()) }
            while (ask(key) { hugin, client -> hugin.importGarmin(client, LocalDateTime.now()) }) {
                // Each step is shown before the next one.
            }
        } catch (e: BridgeException.Store) {
            currentCoroutineContext().ensureActive()
            change { it.copy(syncError = e) }
        } catch (_: BridgeException) {
            // The core has noted it for its status.
        } catch (_: SecretUnreadable) {
            change { it.copy(isKeyUnreadable = true) }
        }
    }

    private suspend fun <T> ask(key: String, call: (Hugin, GarminClient) -> T): T {
        val client = GarminClient(key, readToken())
        return client.use {
            try {
                core.writeOverNetwork { hugin -> call(hugin, client) }
            } finally {
                withContext(NonCancellable) {
                    secrets.write(mapOf(TOKEN to client.token()?.asText()))
                }
            }
        }
    }

    /** Has Garmin check a new key and stores it if it is accepted. The one before stays if not. */
    fun save(key: String, expiresOn: LocalDate, now: LocalDateTime) {
        change { it.copy(newKey = NewKey.Checking) }
        syncing?.cancel()
        checking = scope.launch {
            // Without a new key it goes on with what the check interrupted.
            var next = SyncTrigger.APP_OPENED
            try {
                asking.withLock {
                    val token = core.writeOverNetwork { it.checkGarminKey(key, now) }
                    if (keep(key, expiresOn, token)) next = SyncTrigger.BUTTON
                }
            } catch (e: BridgeException) {
                ensureActive()
                change { it.copy(newKey = NewKey.Refused(e)) }
            } finally {
                sync(next)
            }
        }
    }

    private suspend fun keep(key: String, expiresOn: LocalDate, token: GarminToken) =
        withContext(NonCancellable) {
            val values =
                mapOf(
                    KEY to key,
                    EXPIRES_ON to expiresOn.toString(),
                    TOKEN to token.asText(),
                )
            secrets.write(values).also { stored ->
                if (stored) {
                    change {
                        it.copy(
                            expiresOn = expiresOn,
                            isKeyUnreadable = false,
                            newKey = NewKey.Saved,
                        )
                    }
                    schedule()
                    try {
                        core.write { it.garminKeyStored() }
                    } catch (_: BridgeException) {
                        // The key is stored all the same, and the sync that follows notes it too.
                    }
                } else {
                    change { it.copy(newKey = NewKey.Refused(null)) }
                }
            }
        }

    /** Puts right until when the stored key is valid. */
    fun setExpiry(expiresOn: LocalDate) {
        if (_state.value?.expiresOn == null) return
        change { it.copy(expiresOn = expiresOn) }
        scope.launch {
            // What is stored shows again if this fails.
            if (!secrets.write(mapOf(EXPIRES_ON to expiresOn.toString()))) load()
        }
    }

    /** Forgets how the last check of a key ended, and gives up one that still runs. */
    fun clearNewKey() {
        checking?.cancel()
        change { it.copy(newKey = null) }
    }

    /** Deletes the key and the token. The data stays. */
    fun removeKey() {
        syncing?.cancel()
        checking?.cancel()
        scope.launch {
            forget()
            // Again after a sync or check that ran, which stores what it got when it ends.
            asking.withLock { forget() }
        }
    }

    private suspend fun schedule() {
        val hours =
            try {
                core.read { it.syncInterval() }.toInt()
            } catch (e: BridgeException) {
                core.fail(e)
                return
            }
        // Only now, for the key can have gone meanwhile.
        val state = _state.value ?: return
        // The job stays: a later one may be able to read the key.
        if (state.isKeyUnreadable) return
        GarminJob.schedule(context, if (state.expiresOn == null) 0 else hours)
    }

    private fun change(new: (GarminState) -> GarminState) = _state.update { it?.let(new) }

    private suspend fun forget() {
        change { it.copy(expiresOn = null, syncError = null, isKeyUnreadable = false) }
        schedule()
        secrets.write(mapOf(KEY to null, EXPIRES_ON to null, TOKEN to null))
    }

    private suspend fun readToken(): GarminToken? {
        val (expiresAt, jwt) = secrets.read(TOKEN)?.split(' ', limit = 2) ?: return null
        return GarminToken(jwt, expiresAt.toLong())
    }

    private fun GarminToken.asText() = "$expiresAt $jwt"
}
