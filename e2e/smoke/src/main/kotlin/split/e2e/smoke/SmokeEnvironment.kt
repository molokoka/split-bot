package split.e2e.smoke

import java.time.Instant

// Workload names shared by the kind manifests and the Compose file.
const val BOT_SERVICE = "split-telegram-bot"
const val FAKE_SERVICE = "fake-telegram"

interface SmokeEnvironment {
    val control: ControlClient

    fun telegramChat(chatId: Long): TelegramChat = TelegramChat(control, chatId)

    fun telegramDm(persona: Persona): TelegramChat = TelegramChat.dm(control, persona)

    fun botDatabase(): BotDatabase

    suspend fun restartBot()

    fun printLogs(since: Instant? = null)

    // Fails fast when the runtime's link to the fake has dropped, e.g. kind's port-forward.
    fun checkAlive()
}
