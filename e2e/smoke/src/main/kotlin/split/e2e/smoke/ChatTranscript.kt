package split.e2e.smoke

// A copy of telegram's test ChatTranscript format over the fake's timeline, so transcripts read like SplitFlowSpec.

private const val CONTINUATION_INDENT = "     "

fun renderChat(
    events: List<ChatEvent>,
    showHtml: (String) -> List<String> = String::lines,
): String {
    val latest = foldMessageStates(events)
    return events
        .mapNotNull { event ->
            when (event) {
                is BotSent -> latest[event.messageId]?.let { renderBotMessage(event.messageId, it, showHtml) }
                is UserSent -> renderUserSent(event)
                is UserTapped -> "[${event.actor}] taps [${event.label}] on #${event.messageId}"
                is BotAlerted -> renderAlert(event)
                is BotMembershipChanged -> renderMembershipChange(event)
                is BotEdited, is BotDeleted -> null
            }
        }.joinToString("\n")
}

private val DATE = Regex("""\b\d{4}-\d{2}-\d{2}\b""")
private val EXPENSE_ID = Regex("""\b[0-9a-f]{8}\b""")
private val ABSENT = setOf("left", "kicked")
private val PRESENT = setOf("member", "administrator")

fun maskVolatile(text: String): String = text.replace(DATE, "<date>").replace(EXPENSE_ID, "<id>")

internal class MessageState(
    var text: String?,
    var richMessage: RichMessage?,
    var keyboard: List<List<Button>>?,
    val isForceReply: Boolean,
)

internal fun foldMessageStates(events: List<ChatEvent>): Map<Long, MessageState> {
    val states = sortedMapOf<Long, MessageState>()
    events.forEach { event ->
        when (event) {
            is BotSent -> {
                val state = MessageState(event.text, event.richMessage, event.keyboard, event.isForceReply)
                states[event.messageId] = state
            }
            is BotEdited ->
                states[event.messageId]?.apply {
                    text = event.text
                    richMessage = event.richMessage
                    keyboard = event.keyboard
                }
            is BotDeleted -> states.remove(event.messageId)
            is UserSent, is UserTapped, is BotAlerted, is BotMembershipChanged -> {}
        }
    }
    return states
}

private fun renderMembershipChange(event: BotMembershipChanged): String {
    val (old, new) = event.oldStatus to event.newStatus
    val change =
        when {
            old in ABSENT && new in PRESENT -> "adds the bot"
            old in PRESENT && new in ABSENT -> "removes the bot"
            else -> "changes the bot from $old to $new"
        }
    return "[${event.actor}] $change"
}

private fun renderUserSent(event: UserSent): String {
    val prefix = event.replyToMessageId?.let { "↳#$it " } ?: ""
    return "[${event.actor}] $prefix${event.text}"
}

private fun renderAlert(event: BotAlerted): String =
    if (event.actor == null) "(alert: \"${event.text}\")" else "(alert to ${event.actor}: \"${event.text}\")"

private fun renderBotMessage(
    messageId: Long,
    state: MessageState,
    showHtml: (String) -> List<String>,
): String {
    val header = if (state.isForceReply) "#$messageId bot (force reply):" else "#$messageId bot:"
    val bodyLines = state.richMessage?.let { renderRichMessage(it, showHtml) } ?: state.text?.lines() ?: emptyList()
    val lines =
        when {
            state.richMessage != null -> listOf(header) + bodyLines.map(::indented)
            bodyLines.isEmpty() -> listOf(header)
            else -> listOf("$header ${bodyLines.first()}") + bodyLines.drop(1).map(::indented)
        }
    val keyboardLines =
        state.keyboard?.map { row -> CONTINUATION_INDENT + row.joinToString(" ") { "[${it.text}]" } } ?: emptyList()
    return (lines + keyboardLines).joinToString("\n")
}

private fun indented(line: String): String = if (line.isBlank()) "" else CONTINUATION_INDENT + line

private fun renderRichMessage(
    richMessage: RichMessage,
    showHtml: (String) -> List<String>,
): List<String> =
    richMessage.html?.let(showHtml) ?: richMessage.blocks.flatMap { block ->
        when (block) {
            is RichParagraph -> block.text.lines()
            is RichTable -> renderTable(block)
        }
    }

internal fun renderTable(table: RichTable): List<String> {
    val rows = table.cells.map { row -> row.map { it.text.lines() } }
    val columnCount = rows.maxOfOrNull { it.size } ?: 0
    val widths =
        (0 until columnCount).map { column ->
            rows.maxOf { row -> row.getOrNull(column)?.maxOf { it.length } ?: 0 }
        }
    return rows.flatMap { row ->
        val height = row.maxOfOrNull { it.size } ?: 0
        (0 until height).map { line ->
            (0 until columnCount).joinToString(" | ", prefix = "| ", postfix = " |") { column ->
                (row.getOrNull(column)?.getOrNull(line) ?: "").padEnd(widths[column])
            }
        }
    }
}
