package split.e2e.smoke

import io.kotest.assertions.throwables.shouldThrow
import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.shouldBe
import io.kotest.property.Arb
import io.kotest.property.arbitrary.filter
import io.kotest.property.arbitrary.string
import io.kotest.property.checkAll

private val membershipCases =
    listOf(
        Triple("left", "member", "[alice] adds the bot"),
        Triple("kicked", "administrator", "[alice] adds the bot"),
        Triple("member", "left", "[alice] removes the bot"),
        Triple("administrator", "kicked", "[alice] removes the bot"),
        Triple("member", "administrator", "[alice] changes the bot from member to administrator"),
        Triple("left", "kicked", "[alice] changes the bot from left to kicked"),
    )

private val maskingCases =
    listOf(
        "2026-12-15 · paid" to "<date> · paid",
        "2026-12-1" to "2026-12-1",
        "12/15/2026" to "12/15/2026",
        "3f2a9c1b · 2026-12-15" to "<id> · <date>",
        "[alice] /delete 3f2a9c1b" to "[alice] /delete <id>",
        "3f2a9c1" to "3f2a9c1",
        "3f2a9c1b9" to "3f2a9c1b9",
        "3F2A9C1B" to "3F2A9C1B",
        "90.00" to "90.00",
        "@bobby" to "@bobby",
    )

private val readableCases =
    listOf(
        "<h3>lock file — kept</h3>\n<p>Pins <b>exact</b> versions.</p>" to
            listOf("# lock file — kept", "Pins exact versions."),
        "<p><i>npm ci<br>pnpm install</i></p>" to listOf("npm ci", "pnpm install"),
        "<p><tg-spoiler>type: alias<br>interface: shape</tg-spoiler></p>" to
            listOf("(hidden: type: alias", "interface: shape)"),
        "<p>&lt;b&gt; &amp;amp; &amp;lt;</p>" to listOf("<b> &amp; &lt;"),
        "<h3>zod</h3>\n<table bordered striped><tr><th>Term</th><th>Usage</th></tr>\n" +
            "<tr><td>a &lt; b</td><td align=\"right\">12</td></tr></table>\n<p>After.</p>" to
            listOf("# zod", "| Term  | Usage |", "| a < b | 12    |", "After."),
    )

private val DATE_TOKEN = Regex("""\b\d{4}-\d{2}-\d{2}\b""")
private val ID_TOKEN = Regex("""\b[0-9a-f]{8}\b""")

class ChatTranscriptSpec :
    StringSpec({
        membershipCases.forEach { (old, new, rendered) ->
            "a membership change renders as who added, removed or changed the bot: $old to $new" {
                renderChat(listOf(BotMembershipChanged("alice", old, new))) shouldBe rendered
            }
        }

        maskingCases.forEach { (text, masked) ->
            "masking hides dates and expense ids and nothing else: $text" {
                maskVolatile(text) shouldBe masked
            }
        }

        "an html message from the fake renders as its source, as last edited" {
            val timeline =
                """
                [{"type":"bot_sent","messageId":1,"richMessage":{"html":"<p>lock file</p>"},
                  "keyboard":[[{"text":"Keep","callback_data":"keep"}]]},
                 {"type":"bot_edited","messageId":1,"richMessage":{"html":"<p>lock file</p>\n<p>kept</p>"}}]
                """
            val events = controlJson.decodeFromString<List<ChatEvent>>(timeline)

            renderChat(events.take(1)) shouldBe "#1 bot:\n     <p>lock file</p>\n     [Keep]"
            renderChat(events) shouldBe "#1 bot:\n     <p>lock file</p>\n     <p>kept</p>"
        }

        readableCases.forEach { (html, shown) ->
            "the readable view shows html the way the chat does: ${shown.first()}" {
                readableHtml(html) shouldBe shown
            }
        }

        "the readable view refuses a tag it does not know" {
            shouldThrow<IllegalArgumentException> { readableHtml("<p><u>lock file</u></p>") }
        }

        "masking leaves text without dates or ids unchanged" {
            val plain = Arb.string(0..60).filter { !DATE_TOKEN.containsMatchIn(it) && !ID_TOKEN.containsMatchIn(it) }
            checkAll(plain) { text ->
                maskVolatile(text) shouldBe text
            }
        }
    })
