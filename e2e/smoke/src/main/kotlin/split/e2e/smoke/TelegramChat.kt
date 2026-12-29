package split.e2e.smoke

data class Persona(
    val id: Long,
    val username: String,
    val firstName: String,
) {
    val user: TgUser get() = TgUser(id, firstName, username)
}

val ALICE = Persona(1, "alice", "Alice")
val BOBBY = Persona(2, "bobby", "Bob")

private val PAYER = Regex("""@(\w+) paid """)
private const val EXPENSE_HEADER = "Expense"
private const val NO_EXPENSES = "No expenses yet"
private val EXPENSE_ID_LINE = Regex("""^([0-9a-f]{8}) · """)

private fun expenseTableOf(state: MessageState): RichTable? =
    state.richMessage
        ?.blocks
        ?.filterIsInstance<RichTable>()
        ?.firstOrNull { table -> isExpenseHeader(table.cells.firstOrNull()) }

private fun isExpenseHeader(row: List<RichTableCell>?): Boolean = row?.firstOrNull()?.text == EXPENSE_HEADER

private fun headingOf(state: MessageState?): String {
    val html = state?.richMessage?.html ?: return ""
    return readableHtml(html).firstOrNull().orEmpty()
}

private fun isEmptyExpenseList(state: MessageState): Boolean =
    state.richMessage
        ?.blocks
        .orEmpty()
        .any { it is RichParagraph && it.text.startsWith(NO_EXPENSES) }

@Suppress("TooManyFunctions")
class TelegramChat(
    private val control: ControlClient,
    private val chatId: Long,
    chatType: String = "group",
) {
    private val chat = TgChat(chatId, chatType)
    private val personas = mutableMapOf<String, Persona>()

    fun cast(vararg personas: Persona) {
        personas.forEach { this.personas[it.username] = it }
    }

    // The scenario's setup, not its steps: each persona DMs the bot /start, so the bot knows their @username.
    suspend fun givenCast(vararg personas: Persona) {
        cast(*personas)
        personas.forEach { persona ->
            post(PostMessage(TgChat(persona.id, "private"), persona.user, "/start"))
        }
    }

    suspend fun say(
        actor: String,
        text: String,
    ) {
        post(message(actor, text))
    }

    suspend fun botAddedBy(actor: String) {
        post(PostMyChatMember(chat, personaOf(actor).user, oldStatus = "left", newStatus = "member"))
    }

    suspend fun sayAll(messages: List<Pair<String, String>>) {
        val posted = messages.map { (actor, text) -> control.postUpdate(message(actor, text)) }
        posted.maxOfOrNull { it.updateId }?.let { await(it) }
    }

    suspend fun tap(
        actor: String,
        label: String,
        onMessage: Long? = null,
    ) {
        val events = control.chat(chatId)
        val matches = visibleButtons(events, label)
        val (messageId, callbackData) =
            when {
                onMessage != null ->
                    matches.firstOrNull { it.first == onMessage }
                        ?: fail("No button labelled \"$label\" on message #$onMessage.", events)
                matches.isEmpty() -> fail("No button labelled \"$label\" in the chat.", events)
                matches.size > 1 -> {
                    val messages = matches.map { "#${it.first}" }
                    fail("\"$label\" appears on messages $messages, pass onMessage to say which one.", events)
                }
                else -> matches.single()
            }
        post(PostCallbackQuery(chat, personaOf(actor).user, messageId, callbackData))
    }

    suspend fun tap(
        actor: String,
        label: String,
        onMessageShowing: String,
    ) {
        val events = control.chat(chatId)
        val messages = foldMessageStates(events)
        val matches =
            visibleButtons(events, label)
                .map { it.first }
                .filter { onMessageShowing in headingOf(messages[it]) }
        val messageId =
            matches.singleOrNull()
                ?: fail("Expected one message headed \"$onMessageShowing\" with \"$label\", found $matches.", events)
        tap(actor, label, onMessage = messageId)
    }

    suspend fun replyToPrompt(
        actor: String,
        text: String,
    ) {
        val events = control.chat(chatId)
        val promptId =
            foldMessageStates(events).filterValues { it.isForceReply }.keys.maxOrNull()
                ?: fail("There is no prompt to reply to.", events)
        post(PostMessage(chat, personaOf(actor).user, text, replyToMessageId = promptId))
    }

    suspend fun messagesShowing(label: String): List<Long> =
        visibleButtons(control.chat(chatId), label).map { it.first }.distinct().sorted()

    suspend fun payerOn(messageId: Long): String {
        val events = control.chat(chatId)
        val text = foldMessageStates(events)[messageId]?.text ?: fail("Message #$messageId shows no text.", events)
        return PAYER.find(text)?.groupValues?.get(1) ?: fail("Message #$messageId names no payer.", events)
    }

    suspend fun lastBotMessage(): String {
        val events = control.chat(chatId)
        val newest = foldMessageStates(events).values.lastOrNull() ?: fail("The bot has sent nothing.", events)
        return newest.text ?: fail("The bot's newest message has no text.", events)
    }

    suspend fun expenseIdOf(description: String): String {
        val events = control.chat(chatId)
        val newestList =
            foldMessageStates(events).values.lastOrNull { expenseTableOf(it) != null || isEmptyExpenseList(it) }
        val table = newestList?.let { expenseTableOf(it) }
        val ids =
            table
                ?.cells
                ?.drop(1)
                ?.map { row -> row.first().text.lines() }
                ?.filter { it.first() == description }
                ?.mapNotNull { lines -> lines.firstNotNullOfOrNull { EXPENSE_ID_LINE.find(it)?.groupValues?.get(1) } }
                .orEmpty()
        return when (ids.size) {
            1 -> ids.single()
            0 -> fail("No expense \"$description\" in the newest /expenses.", events)
            else -> fail("${ids.size} expenses \"$description\" in the newest /expenses.", events)
        }
    }

    suspend fun rendered(): String = maskVolatile(renderChat(control.chat(chatId)))

    suspend fun readable(): String = maskVolatile(renderChat(control.chat(chatId), ::readableHtml))

    private suspend fun post(update: PostUpdate) {
        await(control.postUpdate(update).updateId)
    }

    private suspend fun await(updateId: Long) {
        try {
            control.await(updateId)
        } catch (e: AwaitFailed) {
            fail(e.message ?: "Awaiting update $updateId failed.", control.chat(chatId))
        }
    }

    private fun message(
        actor: String,
        text: String,
    ) = PostMessage(chat, personaOf(actor).user, text)

    private fun personaOf(actor: String): Persona =
        personas[actor] ?: error("\"$actor\" is not in the cast ${personas.keys}; add them with givenCast.")

    private fun visibleButtons(
        events: List<ChatEvent>,
        label: String,
    ): List<Pair<Long, String>> =
        foldMessageStates(events).flatMap { (messageId, state) ->
            state.keyboard
                ?.flatten()
                ?.filter { it.text == label }
                ?.mapNotNull { button -> button.callbackData?.let { messageId to it } }
                ?: emptyList()
        }

    private fun fail(
        message: String,
        events: List<ChatEvent>,
    ): Nothing = throw AssertionError("$message Chat:\n${renderChat(events)}")

    companion object {
        fun dm(
            control: ControlClient,
            persona: Persona,
        ): TelegramChat = TelegramChat(control, persona.id, "private").apply { cast(persona) }
    }
}
