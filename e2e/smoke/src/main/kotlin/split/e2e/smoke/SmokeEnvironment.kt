package split.e2e.smoke

import java.time.Instant

// Service names and the fake's port in e2e/compose/compose.yaml.
const val BOT_SERVICE = "split-telegram-bot"
const val FAKE_SERVICE = "fake-telegram"
const val FAKE_PORT = 8081

interface SmokeEnvironment {
    val control: ControlClient

    fun telegramChat(chatId: Long): TelegramChat = TelegramChat(control, chatId)

    fun telegramDm(persona: Persona): TelegramChat = TelegramChat.dm(control, persona)

    fun botDatabase(): BotDatabase

    suspend fun restartBot()

    fun printLogs(since: Instant? = null)
}
