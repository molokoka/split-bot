package split.e2e.smoke

import java.time.Instant

// Service names and the fake's port in e2e/compose/compose.yaml.
const val BOT_SERVICE = "split-telegram-bot"
const val FAKE_SERVICE = "fake-telegram"
const val FAKE_PORT = 8081

private const val BYSTANDER_GROUP_ID = -999L

interface SmokeEnvironment {
    val control: ControlClient

    fun telegramChat(chatId: Long): TelegramChat = TelegramChat(control, chatId)

    fun telegramDm(persona: Persona): TelegramChat = TelegramChat.dm(control, persona)

    // Due jobs run after each poll, and any update ends the bot's 30-second poll at once.
    suspend fun letTheDailyJobsRun() {
        telegramChat(BYSTANDER_GROUP_ID).apply { cast(ALICE) }.say("alice", "ending the bot's poll")
    }

    fun botDatabase(): BotDatabase

    suspend fun restartBot()

    fun printLogs(since: Instant? = null)
}
